//! Рассылка уведомлений о выходе русской озвучки (веха M3, за флагом `DUB_SUBSCRIPTIONS_ENABLED`).
//!
//! Два шага за прогон, оба идемпотентны и безопасны при нескольких воркерах:
//! 1. [`enqueue`] — для каждой вышедшей серии (`schedule_events.kind = dub_ru`, не старше трёх суток и позже подписки) и каждого подписчика
//!    пишется одна строка журнала `diary.dub_notifications` (первичный ключ «подписка × серия»: повторный прогон второй строки не создаёт).
//!    Сразу решается судьба: `skipped` (бот заблокирован или пользователь не писал боту, уведомления выключены) или `pending` со временем
//!    отправки: в тихие часы пользователя (в его часовом поясе) оно переносится на конец тихих часов, а не теряется.
//! 2. [`emit_due`] — созревшие `pending` пакетом: событие `diary.dub_released` пишется в outbox и строка помечается `sent` в одной транзакции
//!    (событие ровно одно); перед отправкой статус бота и настройки проверяются ещё раз. Размер пакета сглаживает нагрузку на лимиты Telegram:
//!    сообщения шлёт бот, у него свой ограничитель скорости.
//!
//! Потоковых ссылок и торрентов в событии нет: только тайтл, номер серии, время выхода и чат.

use anyhow::Result;
use serde_json::json;
use sqlx::PgPool;

use crate::services::{
    diary::dub,
    events::{self, topic},
    providers::ProvidersConfig,
};

/// Серии старше этого срока не рассылаются (например, после включения функции или долгой остановки воркера).
const MAX_AGE: &str = "3 days";

/// Записывает в журнал уведомления по вышедшим сериям. Возвращает число новых строк.
pub async fn enqueue(db: &PgPool, batch: i64) -> Result<usize> {
    let sql = format!(
        "insert into diary.dub_notifications (subscription_id, schedule_event_id, state, skip_reason, deliver_after)
         select c.sub_id, c.event_id, case when c.reason is null then 'pending' else 'skipped' end, c.reason, c.deliver_after
         from (
             select s.id as sub_id, e.id as event_id,
                    case when ub.chat_id is null or ub.status <> 'active' then 'bot_unavailable'
                         when not coalesce(us.notifications_enabled, true) then 'notifications_disabled' end as reason,
                    case
                        when us.quiet_from is null or us.quiet_to is null then now()
                        when (case when us.quiet_from <= us.quiet_to then l.lt >= us.quiet_from and l.lt < us.quiet_to
                                   else l.lt >= us.quiet_from or l.lt < us.quiet_to end)
                            then ((case when us.quiet_from <= us.quiet_to or l.lt < us.quiet_to then l.ln::date else l.ln::date + 1 end)
                                  + us.quiet_to) at time zone u.timezone
                        else now()
                    end as deliver_after
             from catalog.schedule_events e
             join diary.dub_subscriptions s on s.title_id = e.title_id
             join hub.users u on u.id = s.user_id and u.status = 'active'
             left join hub.user_settings us on us.user_id = s.user_id
             left join hub.user_bots ub on ub.user_id = s.user_id and ub.bot_code = 'diary'
             cross join lateral (select (now() at time zone u.timezone) as ln, (now() at time zone u.timezone)::time as lt) l
             where e.kind = 'dub_ru' and e.at <= now() and e.at > now() - interval '{MAX_AGE}' and e.at > s.created_at
               and not exists (select 1 from diary.dub_notifications n where n.subscription_id = s.id and n.schedule_event_id = e.id)
             order by e.at, s.id limit $1
         ) c
         on conflict do nothing"
    );
    let res = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(batch)
        .execute(db)
        .await?;
    Ok(res.rows_affected() as usize)
}

#[derive(sqlx::FromRow)]
struct Due {
    subscription_id: i64,
    schedule_event_id: i64,
    user_id: i64,
    title_id: i64,
    episode: f64,
    at: chrono::DateTime<chrono::Utc>,
    chat_id: Option<i64>,
    bot_status: Option<String>,
    notifications_enabled: bool,
    name: String,
    language: String,
}

/// Отправляет созревшие уведомления (событие в outbox). Возвращает число обработанных строк (отправлено и пропущено).
pub async fn emit_due(db: &PgPool, batch: i64) -> Result<usize> {
    let mut tx = db.begin().await?;
    let due: Vec<Due> = sqlx::query_as(
        "select n.subscription_id, n.schedule_event_id, s.user_id, s.title_id, e.episode::float8 as episode, e.at,
                ub.chat_id, ub.status as bot_status, coalesce(us.notifications_enabled, true) as notifications_enabled,
                coalesce(t.name_ru, t.name_orig) as name, u.language
         from diary.dub_notifications n
         join diary.dub_subscriptions s on s.id = n.subscription_id
         join catalog.schedule_events e on e.id = n.schedule_event_id
         join catalog.titles t on t.id = s.title_id
         join hub.users u on u.id = s.user_id
         left join hub.user_settings us on us.user_id = s.user_id
         left join hub.user_bots ub on ub.user_id = s.user_id and ub.bot_code = 'diary'
         where n.state = 'pending' and n.deliver_after <= now()
         order by n.deliver_after, n.subscription_id limit $1
         for update of n skip locked",
    )
    .bind(batch)
    .fetch_all(&mut *tx)
    .await?;
    for d in &due {
        let reason = if d.chat_id.is_none() || d.bot_status.as_deref() != Some("active") {
            Some("bot_unavailable")
        } else if !d.notifications_enabled {
            Some("notifications_disabled")
        } else {
            None
        };
        match reason {
            Some(reason) => {
                sqlx::query("update diary.dub_notifications set state = 'skipped', skip_reason = $3 where subscription_id = $1 and schedule_event_id = $2")
                    .bind(d.subscription_id)
                    .bind(d.schedule_event_id)
                    .bind(reason)
                    .execute(&mut *tx)
                    .await?;
            }
            None => {
                events::emit(
                    &mut tx,
                    topic::DIARY_DUB_RELEASED,
                    Some(d.user_id),
                    json!({
                        "title_id": d.title_id, "name": d.name, "episode": d.episode, "at": d.at,
                        "kind": "dub_ru", "provider": "anilibria", "chat_id": d.chat_id, "lang": d.language,
                    }),
                )
                .await?;
                sqlx::query("update diary.dub_notifications set state = 'sent', sent_at = now() where subscription_id = $1 and schedule_event_id = $2")
                    .bind(d.subscription_id)
                    .bind(d.schedule_event_id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(due.len())
}

/// Один прогон задачи: при выключенной функции (или недопущенном AniLiberty) ничего не делает.
pub async fn run(db: &PgPool, cfg: &ProvidersConfig, batch: i64) -> Result<usize> {
    if !dub::is_enabled(cfg) {
        return Ok(0);
    }
    let queued = enqueue(db, batch).await?;
    let sent = emit_due(db, batch).await?;
    Ok(queued + sent)
}
