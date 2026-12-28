//! Уведомления о выходе серий (воркер): сбор расписания, самовосстановление данных, постановка в очередь, отправка, жизненный цикл подписки, напоминание.
//!
//! Шаги (все идемпотентны и безопасны при нескольких воркерах):
//! 1. [`sync_daily`] — раз в сутки обновляет у источников с расписанием (`schedule_jp` + пакетный запрос: Shikimori) тайтлы с активными подписками и записями «Смотрю»,
//!    пакетами по 50 (предел GraphQL Shikimori), и пишет события выхода в `catalog.schedule_events` (дедуп — уникальный ключ события).
//! 2. [`refresh_stale`] — каждый прогон: тайтлы новых подписок без проверки и тайтлы, у которых серия выходит в ближайшие 75 минут, а данным больше 45 минут
//!    (расписание сдвигают). Один пакет за прогон: на источник идёт запрос на тайтл, а не на подписчика.
//! 3. [`enqueue`] — ставит уведомления в `notify.deliveries` (одна строка на «подписка × серия», даже если серию принесли два источника).
//! 4. [`emit_due`] — отправляет созревшие: событие в outbox + `sent` в одной транзакции. Момент отправки считается от времени события в этот момент,
//!    поэтому сдвиг расписания не ломает уведомление; тихие часы не применяются (человек сам выбрал время).
//! 5. [`lifecycle`] — завершённый тайтл снимается с суточной выборки (`active` → `finishing`/`done`), а не отреагировавшему на последнее уведомление через сутки
//!    приходит напоминание.
//!
//! Реакция на уведомление: человек нажал «Перейти в дневник» (`acked_at`) или отметил в дневнике серию не меньше этой (проверяется в момент решения,
//! без привязки к записи дневника). Бот ничего не решает: он только показывает события и вызывает API.

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::PgPool;
use std::time::Duration;

use super::catalog::ingest_page;
use crate::services::{
    catalog::ingest,
    diary::dub,
    entitlements,
    events::{self, topic},
    excluded, in_quiet_hours, local_clock,
    notify::{self, FEATURE_SUBSCRIPTIONS},
    providers::{self, Call, MediaType, ProvidersConfig, Registry},
    tracked_titles,
};

/// Предел пакета запроса по id (GraphQL Shikimori отдаёт не больше 50).
const BATCH: usize = 50;
/// Через сколько после последнего уведомления напоминать, если реакции не было.
const REMIND_AFTER: &str = "24 hours";

fn warn_stop(provider: &str, err: &providers::ProviderError) {
    if !matches!(err, providers::ProviderError::Unsupported(_)) {
        tracing::warn!(provider, error = %err, "notify refresh stopped: provider is not available now");
    }
}

/// Обновить тайтлы из источников с расписанием. Возвращает, сколько тайтлов обновлено. Отказ источника — не ошибка воркера.
pub async fn refresh_titles(db: &PgPool, reg: &Registry, title_ids: &[i64]) -> Result<usize> {
    if title_ids.is_empty() {
        return Ok(0);
    }
    let mut left: Vec<i64> = title_ids.to_vec();
    let mut done = 0;
    for p in reg.with(|c| c.schedule_jp && c.batch_get) {
        if left.is_empty() {
            break;
        }
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "select title_id, external_id from catalog.title_external_ids
             where provider = $1 and media_type = 'anime' and title_id = any($2) order by title_id",
        )
        .bind(p.code())
        .bind(&left)
        .fetch_all(db)
        .await?;
        for chunk in rows.chunks(BATCH) {
            let ids: Vec<String> = chunk.iter().map(|r| r.1.clone()).collect();
            match p.get_many(Call::worker(), &ids).await {
                Ok(page) => {
                    ingest_page(db, reg, MediaType::Anime, p.code(), &page).await?;
                    ingest::ingest_events(db, &providers::air_events(p.code(), &page.items))
                        .await?;
                    let checked: Vec<i64> = chunk.iter().map(|r| r.0).collect();
                    mark_checked(db, &checked).await?;
                    done += chunk.len();
                }
                Err(err) => {
                    warn_stop(p.code(), &err);
                    return Ok(done);
                }
            }
        }
        left.retain(|id| !rows.iter().any(|r| r.0 == *id));
    }
    // тайтлы, которых не знает ни один источник с расписанием, отмечаем проверенными, чтобы не возвращаться к ним каждый прогон
    mark_checked(db, &left).await?;
    Ok(done)
}

async fn mark_checked(db: &PgPool, ids: &[i64]) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "insert into notify.title_checks (title_id) select unnest($1::bigint[])
         on conflict (title_id) do update set checked_at = now()",
    )
    .bind(ids)
    .execute(db)
    .await?;
    Ok(())
}

/// Суточный сбор: обновляет все отслеживаемые тайтлы — активные подписки и записи «Смотрю» (онгоинги и анонсы; 18+ и скрытые не запрашиваются). Запускается не чаще раза в `period`
/// (время последнего прогона хранится в БД, перезапуск воркера лишних запросов не вызывает).
pub async fn sync_daily(db: &PgPool, reg: &Registry, period: Duration) -> Result<usize> {
    let last: Option<DateTime<Utc>> = sqlx::query_scalar(
        "select (value ->> 'at')::timestamptz from catalog.sync_state where key = 'notify:sync'",
    )
    .fetch_optional(db)
    .await?
    .flatten();
    if last.is_some_and(|t| (Utc::now() - t).to_std().is_ok_and(|age| age < period)) {
        return Ok(0);
    }
    let ids: Vec<i64> = sqlx::query_scalar(concat!(
        "with ",
        tracked_titles!(),
        "
         select t.id from tracked k join catalog.titles t on t.id = k.title_id
         where t.release_status in ('anons', 'ongoing') and not ",
        excluded!("t"),
        " order by t.id"
    ))
    .fetch_all(db)
    .await?;
    let n = refresh_titles(db, reg, &ids).await?;
    sqlx::query(
        "insert into catalog.sync_state (key, value) values ('notify:sync', jsonb_build_object('at', now()))
         on conflict (key) do update set value = excluded.value, updated_at = now()",
    )
    .execute(db)
    .await?;
    Ok(n)
}

/// Самовосстановление между суточными сборами: новые подписки (тайтл ещё не проверялся) и ближайшие выходы с устаревшими данными.
pub async fn refresh_stale(db: &PgPool, reg: &Registry) -> Result<usize> {
    let ids: Vec<i64> = sqlx::query_scalar(concat!(
        "with ",
        tracked_titles!(),
        "
         select t.id from tracked k
         join catalog.titles t on t.id = k.title_id and t.release_status in ('anons', 'ongoing') and not ",
        excluded!("t"),
        "
         left join notify.title_checks c on c.title_id = t.id
         where c.title_id is null
            or (c.checked_at < now() - interval '45 minutes' and exists (
                   select 1 from catalog.schedule_events e
                   where e.title_id = t.id and e.kind = 'air_jp'
                     and e.at between now() - interval '10 minutes' and now() + interval '75 minutes'))
         order by t.id limit 50"
    ))
    .fetch_all(db)
    .await?;
    refresh_titles(db, reg, &ids).await
}

#[derive(sqlx::FromRow)]
struct Candidate {
    sub_id: i64,
    user_id: i64,
    event_id: i64,
    at: DateTime<Utc>,
}

/// Ставит уведомления в очередь: серии, до выхода которых осталось не больше времени уведомления пользователя (Free — 15 минут, Pro — по выбору).
/// Время фиксируется в строке на момент постановки. Серия, вышедшая до подписки, не уведомляет. Возвращает число новых строк.
pub async fn enqueue(db: &PgPool, batch: i64) -> Result<usize> {
    let rows: Vec<Candidate> = sqlx::query_as(concat!(
        "select distinct on (s.id, e.episode) s.id as sub_id, s.user_id, e.id as event_id, e.at
         from notify.subscriptions s
         join catalog.titles t on t.id = s.title_id
         join catalog.schedule_events e on e.title_id = s.title_id and e.kind in ('air_jp', 'chapter_en')
         where s.state = 'active' and s.kind = 'release' and ",
        visible_any!("t"),
        "
           and e.at >= s.created_at and e.at <= now() + interval '181 minutes'
           and e.at > now() - case e.kind when 'chapter_en' then interval '2 days' else interval '3 hours' end
           and (t.episodes_total is null or e.episode <= t.episodes_total)
           and not exists (select 1 from notify.deliveries d where d.subscription_id = s.id and d.episode = e.episode)
         order by s.id, e.episode, case e.provider when 'shikimori' then 0 when 'annict' then 1 else 2 end, e.at
         limit $1"
    ))
    .bind(batch)
    .fetch_all(db)
    .await?;
    let mut leads: std::collections::HashMap<i64, i32> = std::collections::HashMap::new();
    let mut queued = 0;
    for c in rows {
        let lead = match leads.get(&c.user_id) {
            Some(l) => *l,
            None => {
                let l = notify::effective_lead(db, c.user_id)
                    .await
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                leads.insert(c.user_id, l);
                l
            }
        };
        if c.at - chrono::Duration::minutes(i64::from(lead)) > Utc::now() {
            continue; // рано: поставим, когда подойдёт время
        }
        queued += sqlx::query(
            "insert into notify.deliveries (subscription_id, schedule_event_id, episode, lead_minutes)
             select $1, e.id, e.episode, $3 from catalog.schedule_events e where e.id = $2
             on conflict (subscription_id, episode) do nothing",
        )
        .bind(c.sub_id)
        .bind(c.event_id)
        .bind(lead)
        .execute(db)
        .await?
        .rows_affected() as usize;
    }
    Ok(queued)
}

#[derive(sqlx::FromRow)]
struct Due {
    id: i64,
    user_id: i64,
    title_id: i64,
    sub_state: String,
    with_dub: bool,
    episode: f64,
    lead_minutes: i32,
    at: DateTime<Utc>,
    chat_id: Option<i64>,
    bot_status: Option<String>,
    notifications_enabled: bool,
    name: String,
    language: String,
    /// Часовой пояс пользователя: бот по нему показывает время (например, озвучки).
    timezone: String,
    is_final: bool,
    dub_at: Option<DateTime<Utc>>,
    /// Глава манги: она уже вышла, поэтому ждёт конца тихих часов и не устаревает за три часа.
    chapter: bool,
}

/// «До выхода» — пока серия не вышла; иначе «уже вышла» (так бывает у Pro с «в момент выхода» и при задержке воркера).
fn is_before(d: &Due, now: DateTime<Utc>) -> bool {
    (d.at - now).num_seconds() > 30
}

/// Уведомления одного человека о серии одного тайтла в одной фазе уходят одним сообщением: когда вышли сразу две серии (или больше),
/// три сообщения подряд про один тайтл — это спам.
fn same_message(first: &Due, d: &Due, now: DateTime<Utc>) -> bool {
    first.user_id == d.user_id
        && first.title_id == d.title_id
        && is_before(first, now) == is_before(d, now)
}

/// Содержимое события `diary.notify_release` для группы серий одного тайтла: `episode` и `delivery_id` — у самой поздней серии (на неё
/// ссылаются кнопки и жизненный цикл подписки), `episodes` — все номера по возрастанию, время — самой ранней (по нему считается «через N минут»).
fn release_payload(group: &[&Due], cfg: &ProvidersConfig, now: DateTime<Utc>) -> serde_json::Value {
    let mut sorted: Vec<&Due> = group.to_vec();
    sorted.sort_by(|a, b| a.episode.total_cmp(&b.episode));
    let last = sorted[sorted.len() - 1];
    let at = sorted.iter().map(|d| d.at).min().unwrap_or(last.at);
    let before = is_before(last, now);
    let secs = (at - now).num_seconds();
    let dub = last
        .with_dub
        .then_some(last.dub_at)
        .flatten()
        .filter(|_| dub::is_enabled(cfg));
    json!({
        "delivery_id": last.id, "delivery_ids": sorted.iter().map(|d| d.id).collect::<Vec<_>>(),
        "title_id": last.title_id, "name": last.name, "episode": last.episode,
        "episodes": sorted.iter().map(|d| d.episode).collect::<Vec<_>>(), "at": at,
        "phase": if before { "before" } else { "released" },
        "minutes_before": if before { (secs.max(0) + 59) / 60 } else { 0 },
        "lead_minutes": last.lead_minutes, "is_final": last.is_final,
        "dub": dub.map(|at| json!({ "at": at })),
        "chat_id": last.chat_id, "lang": last.language, "tz": last.timezone,
        "media": if last.chapter { "manga" } else { "anime" },
    })
}

/// Отправляет созревшие уведомления (событие `diary.notify_release` в outbox). Возвращает число обработанных строк (отправлено и пропущено).
pub async fn emit_due(db: &PgPool, cfg: &ProvidersConfig, batch: i64) -> Result<usize> {
    let mut tx = db.begin().await?;
    let due: Vec<Due> = sqlx::query_as(concat!(
        "select d.id, s.user_id, s.title_id, s.state as sub_state, s.with_dub, d.episode::float8 as episode, d.lead_minutes, e.at,
                ub.chat_id, ub.status as bot_status, coalesce(us.notifications_enabled, true) as notifications_enabled,
                ",
        title_name!("t", "u.language"),
        " as name, u.language, u.timezone,
                (t.episodes_total is not null and d.episode >= t.episodes_total) as is_final,
                case when ",
        ru_dubs!("u"),
        " then (select min(x.at) from catalog.schedule_events x where x.title_id = s.title_id and x.kind = 'dub_ru' and x.episode = d.episode) end as dub_at,
                e.kind = 'chapter_en' as chapter
         from notify.deliveries d
         join notify.subscriptions s on s.id = d.subscription_id
         join catalog.schedule_events e on e.id = d.schedule_event_id
         join catalog.titles t on t.id = s.title_id
         join hub.users u on u.id = s.user_id
         left join hub.user_settings us on us.user_id = s.user_id
         left join hub.user_bots ub on ub.user_id = s.user_id and ub.bot_code = 'diary'
         cross join lateral ",
        local_clock!("u"),
        " l
         where d.state = 'pending' and e.at - make_interval(mins => d.lead_minutes) <= now()
           and not (e.kind = 'chapter_en' and ",
        in_quiet_hours!("us", "l"),
        ")
         order by e.at, d.id limit $1
         for update of d skip locked"
    ))
    .bind(batch)
    .fetch_all(&mut *tx)
    .await?;
    let now = Utc::now();
    let max_age = |d: &Due| chrono::Duration::hours(if d.chapter { 48 } else { 3 });
    let mut ready: Vec<Vec<&Due>> = Vec::new();
    for d in &due {
        let reason = if d.sub_state != "active" {
            Some("unsubscribed")
        } else if now - d.at > max_age(d) {
            Some("stale")
        } else if d.chat_id.is_none() || d.bot_status.as_deref() != Some("active") {
            Some("bot_unavailable")
        } else if !d.notifications_enabled {
            Some("notifications_disabled")
        } else {
            None
        };
        match reason {
            Some(reason) => {
                sqlx::query("update notify.deliveries set state = 'skipped', skip_reason = $2 where id = $1")
                    .bind(d.id)
                    .bind(reason)
                    .execute(&mut *tx)
                    .await?;
            }
            None => match ready.iter_mut().find(|g| same_message(g[0], d, now)) {
                Some(group) => group.push(d),
                None => ready.push(vec![d]),
            },
        }
    }
    for group in &ready {
        events::emit(
            &mut tx,
            topic::DIARY_NOTIFY_RELEASE,
            Some(group[0].user_id),
            release_payload(group, cfg, now),
        )
        .await?;
        let ids: Vec<i64> = group.iter().map(|d| d.id).collect();
        sqlx::query(
            "update notify.deliveries set state = 'sent', sent_at = now() where id = any($1)",
        )
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(due.len())
}

/// Отреагировал ли человек на уведомление: нажал кнопку или в дневнике серия отмечена просмотренной (прогресс не меньше номера серии или статус «просмотрено»).
async fn reacted(
    tx: &mut sqlx::PgConnection,
    user_id: i64,
    title_id: i64,
    delivery_id: i64,
) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "select exists (select 1 from notify.deliveries where id = $1 and acked_at is not null)
             or exists (select 1 from diary.entries en, notify.deliveries d
                        where d.id = $1 and en.user_id = $2 and en.title_id = $3 and (en.progress >= d.episode or en.status = 'completed'))",
    )
    .bind(delivery_id)
    .bind(user_id)
    .bind(title_id)
    .fetch_one(tx)
    .await?)
}

/// Последнее отправленное уведомление подписки: (id, номер серии).
async fn last_sent(tx: &mut sqlx::PgConnection, sub_id: i64) -> Result<Option<(i64, f64)>> {
    Ok(sqlx::query_as(
        "select id, episode::float8 from notify.deliveries where subscription_id = $1 and state = 'sent' order by episode desc limit 1",
    )
    .bind(sub_id)
    .fetch_optional(tx)
    .await?)
}

/// Куда слать напоминание: чат бота «Дневник», его статус, включены ли уведомления, язык и название тайтла.
#[derive(sqlx::FromRow)]
struct ReminderTarget {
    chat_id: Option<i64>,
    status: Option<String>,
    notifications_enabled: bool,
    lang: String,
    name: String,
    media: String,
}

/// Жизненный цикл подписок на завершённые тайтлы и напоминания. Возвращает число подписок, сменивших состояние.
pub async fn lifecycle(db: &PgPool) -> Result<usize> {
    let mut changed = 0;

    // 1. завершённый тайтл: последнее уведомление ушло, больше выходов не будет → снимаем с суточной выборки
    let ids: Vec<(i64, i64, i64)> = sqlx::query_as(
        "select s.id, s.user_id, s.title_id from notify.subscriptions s join catalog.titles t on t.id = s.title_id
         where s.state = 'active' and s.kind = 'release' and t.release_status = 'released'
           and not exists (select 1 from notify.deliveries d where d.subscription_id = s.id and d.state = 'pending')
           and not exists (select 1 from catalog.schedule_events e
                           where e.title_id = s.title_id and e.kind in ('air_jp', 'chapter_en') and e.at > now() - interval '30 minutes'
                             and (t.episodes_total is null or e.episode <= t.episodes_total)
                             and not exists (select 1 from notify.deliveries d where d.subscription_id = s.id and d.episode = e.episode))
         limit 200",
    )
    .fetch_all(db)
    .await?;
    for (sub_id, user_id, title_id) in ids {
        let mut tx = db.begin().await?;
        let locked: Option<String> = sqlx::query_scalar(
            "select state from notify.subscriptions where id = $1 for update skip locked",
        )
        .bind(sub_id)
        .fetch_optional(&mut *tx)
        .await?;
        if locked.as_deref() != Some("active") {
            continue;
        }
        let pending_reminder = match last_sent(&mut tx, sub_id).await? {
            Some((delivery, _)) => !reacted(&mut tx, user_id, title_id, delivery).await?,
            None => false,
        };
        if pending_reminder {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "update notify.subscriptions set state = 'finishing', updated_at = now(),
                        remind_at = greatest(now(), (select sent_at from notify.deliveries where subscription_id = $1 and state = 'sent' order by episode desc limit 1) + interval '{REMIND_AFTER}')
                 where id = $1"
            )))
            .bind(sub_id)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query("update notify.subscriptions set state = 'done', finished_at = now(), updated_at = now() where id = $1")
                .bind(sub_id)
                .execute(&mut *tx)
                .await?;
        }
        // место в лимите возвращается: в суточной выборке и в счёте подписок завершённый тайтл не участвует
        entitlements::release_conn(&mut tx, user_id, FEATURE_SUBSCRIPTIONS, 1)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        tx.commit().await?;
        changed += 1;
    }

    // 2. напоминание: сутки прошли, реакции нет
    let due: Vec<(i64, i64, i64)> = sqlx::query_as(
        "select id, user_id, title_id from notify.subscriptions where state = 'finishing' and remind_at <= now() order by remind_at limit 200",
    )
    .fetch_all(db)
    .await?;
    for (sub_id, user_id, title_id) in due {
        let mut tx = db.begin().await?;
        let locked: Option<String> = sqlx::query_scalar(
            "select state from notify.subscriptions where id = $1 for update skip locked",
        )
        .bind(sub_id)
        .fetch_optional(&mut *tx)
        .await?;
        if locked.as_deref() != Some("finishing") {
            continue;
        }
        if let Some((delivery, episode)) = last_sent(&mut tx, sub_id).await?
            && !reacted(&mut tx, user_id, title_id, delivery).await?
        {
            let target: Option<ReminderTarget> = sqlx::query_as(concat!(
                "select ub.chat_id, ub.status, coalesce(us.notifications_enabled, true) as notifications_enabled, u.language as lang, ",
                title_name!("t", "u.language"),
                " as name, t.media_type as media
                 from hub.users u join catalog.titles t on t.id = $2
                 left join hub.user_settings us on us.user_id = u.id
                 left join hub.user_bots ub on ub.user_id = u.id and ub.bot_code = 'diary'
                 where u.id = $1"
            ))
            .bind(user_id)
            .bind(title_id)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(ReminderTarget {
                chat_id: Some(chat_id),
                status: Some(status),
                notifications_enabled: true,
                lang,
                name,
                media,
            }) = target
                && status == "active"
            {
                events::emit(
                    &mut tx,
                    topic::DIARY_NOTIFY_REMINDER,
                    Some(user_id),
                    json!({
                        "delivery_id": delivery, "title_id": title_id, "name": name, "episode": episode,
                        "chat_id": chat_id, "lang": lang, "media": media,
                    }),
                )
                .await?;
                sqlx::query("update notify.deliveries set reminded_at = now() where id = $1")
                    .bind(delivery)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        sqlx::query("update notify.subscriptions set state = 'done', finished_at = now(), updated_at = now() where id = $1")
            .bind(sub_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        changed += 1;
    }
    Ok(changed)
}

/// Один прогон (каждые несколько десятков секунд): данные → очередь → отправка → жизненный цикл.
/// `sync_enabled = false` выключает обращения к источникам (оффлайн-стенд, тесты); очередь и отправка работают всегда.
pub async fn run(
    db: &PgPool,
    reg: &Registry,
    sync_enabled: bool,
    batch: i64,
    daily_period: Duration,
) -> Result<usize> {
    let mut n = 0;
    if sync_enabled {
        n += sync_daily(db, reg, daily_period).await?;
        n += refresh_stale(db, reg).await?;
    }
    n += enqueue(db, batch).await?;
    n += emit_due(db, reg.config(), batch).await?;
    n += lifecycle(db).await?;
    Ok(n)
}
