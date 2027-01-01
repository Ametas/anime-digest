//! Слияние двух аккаунтов одного человека: вошёл через Google, а потом привязал Telegram, у которого уже есть свой дневник (`docs/logins.md`).
//!
//! Остаётся аккаунт с Telegram: его знают боты и к нему привязаны платежи. Второй переносится в него одной транзакцией и удаляется.
//! Каждая ссылка на `hub.users` должна быть разобрана здесь: новую таблицу без правила найдёт тест `every_reference_to_a_user_has_a_merge_rule`.

use serde::Serialize;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use utoipa::ToSchema;

use super::{
    diary::entries_feature,
    entitlements, events,
    friends::sever,
    logins::{self, TELEGRAM},
    providers::MediaType,
};
use crate::error::ApiError;

/// Строки второго аккаунта, которые просто меняют владельца: таблица, столбец владельца и остаток ключа. Если у остающегося аккаунта
/// есть строка с тем же ключом, верна она, а чужая уходит вместе со вторым аккаунтом. Пустой ключ — одна строка на человека.
const MOVED: &[(&str, &str, &[&str])] = &[
    ("hub.user_settings", "user_id", &[]),
    ("hub.site_visits", "user_id", &["id"]),
    (
        "billing.user_feature_overrides",
        "user_id",
        &["feature_key"],
    ),
    ("billing.subscriptions", "user_id", &["id"]),
    ("billing.payments", "user_id", &["id"]),
    ("diary.settings", "user_id", &[]),
    ("diary.import_jobs", "user_id", &["id"]),
    ("diary.watch_links", "user_id", &["title_id"]),
    ("diary.dub_subscriptions", "user_id", &["title_id"]),
    ("diary.title_source_prefs", "user_id", &["title_id"]),
    ("diary.recommendation_dismissals", "user_id", &["title_id"]),
    ("diary.manga_invites_declined", "user_id", &["title_id"]),
    ("diary.mascot_picks", "user_id", &["title_id", "mascot"]),
    (
        "diary.achievement_overrides",
        "user_id",
        &["period_year", "code"],
    ),
    (
        "diary.achievement_unlocks",
        "user_id",
        &["period_year", "code"],
    ),
    ("notify.settings", "user_id", &[]),
    ("notify.subscriptions", "user_id", &["title_id", "kind"]),
    ("arena.battles", "owner_id", &["id"]),
    ("friends.settings", "user_id", &[]),
    ("friends.profile_settings", "user_id", &[]),
    ("friends.invites", "owner_id", &["id"]),
    ("friends.invite_uses", "user_id", &["invite_id"]),
    ("friends.notices", "user_id", &["kind", "ref_id"]),
    ("friends.blocks", "blocker_id", &["blocked_id"]),
    ("friends.blocks", "blocked_id", &["blocker_id"]),
    ("friends.grants", "owner_id", &["friend_id"]),
    ("friends.grants", "friend_id", &["owner_id"]),
    ("friends.shares", "sender_id", &["id"]),
    ("friends.shares", "recipient_id", &["id"]),
    // `unique (user_id, provider)` не нарушится: одинаковые сервисы отклоняет `plan`
    ("hub.identities", "user_id", &["id"]),
];

/// Ссылки на человека, у которых правило своё: оно в коде ниже или указано здесь.
const SPECIAL: &[(&str, &str)] = &[
    ("hub.users", "referred_by"),
    ("diary.entries", "user_id"),
    ("diary.events", "user_id"),
    ("billing.usage_counters", "user_id"),
    ("friends.links", "user_a"),
    ("friends.links", "user_b"),
    // боты и поддержка в Telegram: у второго аккаунта Telegram нет, переносить нечего
    ("hub.user_bots", "user_id"),
    ("hub.support_threads", "user_id"),
    // кто из администраторов менял настройку: без Telegram администратором не стать
    ("arena.model_settings", "updated_by"),
    ("arena.site_model", "updated_by"),
    ("arena.site_guard", "updated_by"),
    ("arena.frame_tests", "created_by"),
    ("arena.frame_pickers", "updated_by"),
    ("catalog.tag_runs", "started_by"),
    ("catalog.opinion_runs", "started_by"),
    ("catalog.tag_reviews", "reviewer"),
    ("catalog.tag_review_notes", "reviewer"),
];

/// Все ссылки на человека, для которых есть правило (для теста полноты).
pub fn known_references() -> Vec<(&'static str, &'static str)> {
    let moved = MOVED.iter().map(|(table, column, _)| (*table, *column));
    moved.chain(SPECIAL.iter().copied()).collect()
}

fn refused(reason: &'static str) -> ApiError {
    ApiError::LoginRejected { reason }
}

/// Какой аккаунт останется, а какой вольётся в него.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Plan {
    keep: i64,
    drop: i64,
}

/// Можно ли слить аккаунты. Отказ: `taken` (Telegram есть у обоих: их дневники ведут боты), `another` (у обоих свой профиль одного
/// сервиса), `disabled` (один из аккаунтов заблокирован), `state` (аккаунта уже нет).
async fn plan(db: &mut PgConnection, current: i64, other: i64) -> Result<Plan, ApiError> {
    let accounts: Vec<(i64, String, Vec<String>)> = sqlx::query_as(
        "select u.id, u.status, array(select provider from hub.identities where user_id = u.id)
         from hub.users u where u.id in ($1, $2)",
    )
    .bind(current)
    .bind(other)
    .fetch_all(db)
    .await?;
    let [(a, a_status, a_logins), (_, b_status, b_logins)] = accounts.as_slice() else {
        return Err(refused("state"));
    };
    if a_status != "active" || b_status != "active" {
        return Err(refused("disabled"));
    }
    let telegram = |logins: &[String]| logins.iter().any(|p| p == TELEGRAM);
    if telegram(a_logins) && telegram(b_logins) {
        return Err(refused("taken"));
    }
    if a_logins.iter().any(|p| b_logins.contains(p)) {
        return Err(refused("another"));
    }
    let other_logins = if *a == other { a_logins } else { b_logins };
    Ok(match telegram(other_logins) {
        true => Plan {
            keep: other,
            drop: current,
        },
        false => Plan {
            keep: current,
            drop: other,
        },
    })
}

/// Проверяет, что аккаунты можно слить, ничего не меняя.
pub async fn check(db: &PgPool, current: i64, other: i64) -> Result<(), ApiError> {
    plan(&mut *db.acquire().await?, current, other)
        .await
        .map(|_| ())
}

/// Один из двух аккаунтов глазами человека.
#[derive(Debug, Serialize, ToSchema)]
pub struct MergeSide {
    pub name: Option<String>,
    /// Способы входа: `telegram`, `google`, `discord`.
    pub logins: Vec<String>,
    /// Тайтлов в дневнике.
    pub entries: i64,
}

/// Что получится после слияния. Показываем до подтверждения: отменить слияние нельзя.
#[derive(Debug, Serialize, ToSchema)]
pub struct MergePreview {
    /// Аккаунт, который останется: его имя, настройки и друзья сохранятся.
    pub keep: MergeSide,
    /// Аккаунт, который вольётся в него и исчезнет.
    pub join: MergeSide,
    /// Тайтлов, которые есть в обоих дневниках: останется запись с большим прогрессом.
    pub shared: i64,
}

async fn side(db: &PgPool, user_id: i64) -> Result<MergeSide, ApiError> {
    let (name, entries) = sqlx::query_as(concat!(
        "select u.display_name, (select count(*) from diary.entries e join catalog.titles t on t.id = e.title_id
                                 where e.user_id = u.id and ",
        visible!("t"),
        ") from hub.users u where u.id = $1"
    ))
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let logins = logins::list(db, user_id).await?;
    Ok(MergeSide {
        name,
        logins: logins.into_iter().map(|l| l.provider).collect(),
        entries,
    })
}

pub async fn preview(db: &PgPool, current: i64, other: i64) -> Result<MergePreview, ApiError> {
    let plan = plan(&mut *db.acquire().await?, current, other).await?;
    let shared = sqlx::query_scalar(concat!(
        "select count(*) from diary.entries k join diary.entries d on d.title_id = k.title_id and d.user_id = $2
         join catalog.titles t on t.id = k.title_id where k.user_id = $1 and ",
        visible!("t"),
    ))
    .bind(plan.keep)
    .bind(plan.drop)
    .fetch_one(db)
    .await?;
    Ok(MergePreview {
        keep: side(db, plan.keep).await?,
        join: side(db, plan.drop).await?,
        shared,
    })
}

/// Итог слияния.
#[derive(Debug, PartialEq, Eq)]
pub struct Merged {
    pub kept: i64,
    pub removed: i64,
}

/// Сливает аккаунты. Импорт, который ещё идёт во втором аккаунте, пишет в его дневник, поэтому с ним отказ `busy`.
pub async fn run(db: &PgPool, current: i64, other: i64) -> Result<Merged, ApiError> {
    let mut tx = db.begin().await?;
    // замок на обоих: новые строки со ссылкой на этих людей подождут конца слияния
    sqlx::query("select 1 from hub.users where id in ($1, $2) order by id for update")
        .bind(current)
        .bind(other)
        .execute(&mut *tx)
        .await?;
    let plan = plan(&mut tx, current, other).await?;
    let importing: bool = sqlx::query_scalar(
        "select exists (select 1 from diary.import_jobs where user_id = $1 and status in ('queued', 'running'))",
    )
    .bind(plan.drop)
    .fetch_one(&mut *tx)
    .await?;
    if importing {
        return Err(refused("busy"));
    }
    part_common_friends(&mut tx, plan).await?;
    let shared = merge_diary(&mut tx, plan).await?;
    add_counters(&mut tx, plan).await?;
    drop_conflicts(&mut tx, plan).await?;
    for (table, column, key) in MOVED {
        move_rows(&mut tx, plan, table, column, key).await?;
    }
    move_links(&mut tx, plan).await?;
    take_referrals(&mut tx, plan).await?;
    sqlx::query("delete from hub.users where id = $1")
        .bind(plan.drop)
        .execute(&mut *tx)
        .await?;
    events::audit(
        &mut tx,
        "user",
        &plan.keep.to_string(),
        "user.merged",
        "user",
        &plan.keep.to_string(),
        None,
        Some(serde_json::json!({ "merged_user_id": plan.drop, "shared_titles": shared })),
    )
    .await?;
    tx.commit().await?;
    Ok(Merged {
        kept: plan.keep,
        removed: plan.drop,
    })
}

/// Меняет владельца в двух параметрах (`$1` — кто остаётся, `$2` — кто исчезает).
async fn exec(tx: &mut PgConnection, plan: Plan, sql: &'static str) -> Result<(), ApiError> {
    sqlx::query(sql)
        .bind(plan.keep)
        .bind(plan.drop)
        .execute(tx)
        .await?;
    Ok(())
}

async fn move_rows(
    tx: &mut PgConnection,
    plan: Plan,
    table: &str,
    column: &str,
    key: &[&str],
) -> Result<(), ApiError> {
    let same: String = key.iter().map(|c| format!(" and k.{c} = m.{c}")).collect();
    // имена таблиц и столбцов — только из `MOVED`
    sqlx::query(AssertSqlSafe(format!(
        "update {table} m set {column} = $1 where m.{column} = $2
         and not exists (select 1 from {table} k where k.{column} = $1{same})"
    )))
    .bind(plan.keep)
    .bind(plan.drop)
    .execute(tx)
    .await?;
    Ok(())
}

/// Дружба между самими аккаунтами и повтор дружбы с общим другом снимаются заранее: `sever` вернёт места в лимите друзей всем сторонам.
async fn part_common_friends(tx: &mut PgConnection, plan: Plan) -> Result<(), ApiError> {
    sever(tx, plan.drop, plan.keep).await?;
    exec(tx, plan, "delete from friends.shares where (sender_id = $1 and recipient_id = $2) or (sender_id = $2 and recipient_id = $1)").await?;
    exec(tx, plan, "delete from friends.blocks where (blocker_id = $1 and blocked_id = $2) or (blocker_id = $2 and blocked_id = $1)").await?;
    let common: Vec<i64> = sqlx::query_scalar(
        "select user_a + user_b - $1 from friends.links where $1 in (user_a, user_b)
         intersect select user_a + user_b - $2 from friends.links where $2 in (user_a, user_b)",
    )
    .bind(plan.keep)
    .bind(plan.drop)
    .fetch_all(&mut *tx)
    .await?;
    for friend in common {
        sever(tx, plan.drop, friend).await?;
    }
    Ok(())
}

/// Дружбы второго аккаунта (пара хранится упорядоченной). Кого один аккаунт заблокировал, с тем у объединённого дружбы нет.
async fn move_links(tx: &mut PgConnection, plan: Plan) -> Result<(), ApiError> {
    exec(
        tx,
        plan,
        "update friends.links set user_a = least(user_a + user_b - $2, $1), user_b = greatest(user_a + user_b - $2, $1)
         where $2 in (user_a, user_b)",
    )
    .await?;
    let blocked: Vec<i64> = sqlx::query_scalar(
        "select blocker_id + blocked_id - $1 from friends.blocks where $1 in (blocker_id, blocked_id)",
    )
    .bind(plan.keep)
    .fetch_all(&mut *tx)
    .await?;
    for person in blocked {
        sever(tx, plan.keep, person).await?;
    }
    Ok(())
}

/// Дневник: общий тайтл остаётся один, с записью, где прогресс больше, и с её историей. Оценка и заметка не теряются.
/// Возвращает число общих тайтлов.
async fn merge_diary(tx: &mut PgConnection, plan: Plan) -> Result<usize, ApiError> {
    // пересмотр важнее первого просмотра, досмотренное важнее недосмотренного, при равенстве верна свежая запись
    let shared: Vec<(i64, String, bool)> = sqlx::query_as(
        "select k.title_id, t.media_type,
                (d.rewatch_count, d.status = 'completed', d.progress, d.progress_volumes, d.updated_at)
              > (k.rewatch_count, k.status = 'completed', k.progress, k.progress_volumes, k.updated_at)
         from diary.entries k join diary.entries d on d.title_id = k.title_id and d.user_id = $2
         join catalog.titles t on t.id = k.title_id where k.user_id = $1",
    )
    .bind(plan.keep)
    .bind(plan.drop)
    .fetch_all(&mut *tx)
    .await?;
    let titles = |joined: bool| -> Vec<i64> {
        let chosen = shared.iter().filter(|(_, _, wins)| *wins == joined);
        chosen.map(|(id, ..)| *id).collect()
    };
    let (from_joined, kept) = (titles(true), titles(false));
    for (sql, ids) in [
        (
            "update diary.entries k set status = d.status, progress = d.progress, progress_volumes = d.progress_volumes,
                    known_chapters = d.known_chapters, rewatch_count = d.rewatch_count, started_at = d.started_at,
                    finished_at = d.finished_at, rating = coalesce(d.rating, k.rating), note = coalesce(d.note, k.note)
             from diary.entries d where k.user_id = $1 and d.user_id = $2 and d.title_id = k.title_id and k.title_id = any($3)",
            &from_joined,
        ),
        (
            "update diary.entries k set rating = coalesce(k.rating, d.rating), note = coalesce(k.note, d.note)
             from diary.entries d where k.user_id = $1 and d.user_id = $2 and d.title_id = k.title_id and k.title_id = any($3)
               and ((k.rating is null and d.rating is not null) or (k.note is null and d.note is not null))",
            &kept,
        ),
    ] {
        sqlx::query(sql)
            .bind(plan.keep)
            .bind(plan.drop)
            .bind(ids)
            .execute(&mut *tx)
            .await?;
    }
    // история проигравшей записи задвоила бы статистику: своя удаляется здесь, чужая — вместе со вторым аккаунтом
    sqlx::query("delete from diary.events where user_id = $1 and title_id = any($2)")
        .bind(plan.keep)
        .bind(&from_joined)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update diary.events set user_id = $1 where user_id = $2 and title_id <> all($3)")
        .bind(plan.keep)
        .bind(plan.drop)
        .bind(&kept)
        .execute(&mut *tx)
        .await?;
    // новой строкой, а не сменой владельца: триггер проставил бы всему дневнику сегодняшнюю дату изменения
    exec(
        tx,
        plan,
        "insert into diary.entries (user_id, title_id, status, progress, rating, note, rewatch_count, started_at, finished_at,
                                    created_at, updated_at, progress_volumes, known_chapters)
         select $1, title_id, status, progress, rating, note, rewatch_count, started_at, finished_at,
                created_at, updated_at, progress_volumes, known_chapters
         from diary.entries where user_id = $2 on conflict (user_id, title_id) do nothing",
    )
    .await?;
    for media in [MediaType::Anime, MediaType::Manga] {
        let extra = shared
            .iter()
            .filter(|(_, m, _)| m == media.as_str())
            .count();
        let extra = i64::try_from(extra).unwrap_or(i64::MAX);
        entitlements::release_conn(tx, plan.drop, entries_feature(media), extra).await?;
    }
    Ok(shared.len())
}

/// Где правило «верна строка остающегося аккаунта» потеряло бы живое: действующая подписка важнее отменённой, а два одинаковых
/// ожидающих тайтла от друга — это один.
async fn drop_conflicts(tx: &mut PgConnection, plan: Plan) -> Result<(), ApiError> {
    exec(
        tx,
        plan,
        "delete from notify.subscriptions k using notify.subscriptions d
         where k.user_id = $1 and d.user_id = $2 and d.title_id = k.title_id and d.kind = k.kind
           and k.state in ('done', 'cancelled') and d.state in ('active', 'finishing')",
    )
    .await?;
    exec(
        tx,
        plan,
        "update friends.shares d set state = 'withdrawn', resolved_at = now() from friends.shares k
         where d.state = 'pending' and k.state = 'pending' and d.title_id = k.title_id
           and ((d.sender_id = $2 and k.sender_id = $1 and d.recipient_id = k.recipient_id)
             or (d.recipient_id = $2 and k.recipient_id = $1 and d.sender_id = k.sender_id))",
    )
    .await
}

/// Потраченное обоими складывается: иначе слияние обнуляло бы дневные лимиты. Записи сверх тарифа остаются, новые добавить нельзя.
async fn add_counters(tx: &mut PgConnection, plan: Plan) -> Result<(), ApiError> {
    exec(
        tx,
        plan,
        "insert into billing.usage_counters as k (user_id, feature_key, period_start, used)
         select $1, feature_key, period_start, used from billing.usage_counters where user_id = $2
         on conflict (user_id, feature_key, period_start) do update set used = k.used + excluded.used",
    )
    .await
}

/// Приглашённые вторым аккаунтом и тот, кто пригласил его самого.
async fn take_referrals(tx: &mut PgConnection, plan: Plan) -> Result<(), ApiError> {
    exec(
        tx,
        plan,
        "update hub.users k set referred_by = nullif(d.referred_by, k.id) from hub.users d
         where k.id = $1 and d.id = $2 and (k.referred_by is null or k.referred_by = d.id)",
    )
    .await?;
    exec(
        tx,
        plan,
        "update hub.users set referred_by = $1 where referred_by = $2 and id <> $1",
    )
    .await
}
