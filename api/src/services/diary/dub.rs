//! Подписка на выход русской озвучки (веха M3, за флагом `DUB_SUBSCRIPTIONS_ENABLED`).
//!
//! Предмет подписки — серия с русской озвучкой: отдельный вид события (`schedule_events.kind = dub_ru`), с японским выходом не смешивается.
//! Источник расписания озвучки — AniLiberty, поэтому функция доступна, только если она допущена политикой источников. Правила (флаг,
//! доступность, лимит тарифа) — здесь; БД хранит данные и целостность. Рассылку делает воркер ([`crate::jobs::dub`]).

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::entries::TitleBrief;
use crate::{
    error::ApiError,
    services::{catalog::visibility, entitlements, providers::ProvidersConfig},
};

pub const FEATURE: &str = "diary.dub_subscriptions";

/// Функция доступна: включён флаг и допущен источник расписания озвучки. Иначе она для пользователя не существует (404).
pub fn is_enabled(cfg: &ProvidersConfig) -> bool {
    cfg.dub_subscriptions && cfg.settings("anilibria").is_some_and(|s| s.enabled)
}

fn ensure_enabled(cfg: &ProvidersConfig) -> Result<(), ApiError> {
    if is_enabled(cfg) {
        Ok(())
    } else {
        Err(ApiError::NotFound(
            "dub subscriptions are not available".into(),
        ))
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DubSubscription {
    pub title: TitleBrief,
    pub subscribed_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DubSubscriptions {
    pub items: Vec<DubSubscription>,
    /// Предел подписок по тарифу; пусто — без предела.
    pub limit: Option<i64>,
    pub used: i64,
    pub remaining: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DubSubscribeResult {
    /// `true` — подписка создана сейчас, `false` — уже была.
    pub created: bool,
    pub subscription: DubSubscription,
}

#[derive(FromRow)]
struct Row {
    id: i64,
    name: String,
    name_orig: String,
    kind: Option<String>,
    year: Option<i32>,
    release_status: String,
    episodes_total: Option<i32>,
    episodes_aired: i32,
    score: Option<f64>,
    poster_url: Option<String>,
    subscribed_at: DateTime<Utc>,
}

impl From<Row> for DubSubscription {
    fn from(r: Row) -> Self {
        Self {
            title: TitleBrief {
                id: r.id,
                name: r.name,
                name_orig: r.name_orig,
                kind: r.kind,
                year: r.year,
                release_status: r.release_status,
                episodes_total: r.episodes_total,
                episodes_aired: r.episodes_aired,
                score: r.score,
                poster_url: r.poster_url,
                sources: Vec::new(),
                franchise_id: None,
            },
            subscribed_at: r.subscribed_at,
        }
    }
}

const SELECT: &str = "select t.id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind,
        extract(year from t.aired_on)::int as year, t.release_status, t.episodes_total, t.episodes_aired,
        t.score::float8 as score, t.poster_url, s.created_at as subscribed_at
    from diary.dub_subscriptions s join catalog.titles t on t.id = s.title_id";

pub async fn list(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
) -> Result<DubSubscriptions, ApiError> {
    ensure_enabled(cfg)?;
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} where s.user_id = $1 order by s.created_at desc, s.id desc limit 200"
    )))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let f = entitlements::feature(db, user_id, FEATURE).await?;
    let used = rows.len() as i64;
    Ok(DubSubscriptions {
        items: rows.into_iter().map(Into::into).collect(),
        limit: f.as_ref().and_then(|f| f.limit),
        used: f.as_ref().and_then(|f| f.used).unwrap_or(used),
        remaining: f.and_then(|f| f.remaining),
    })
}

/// Есть ли у тайтла озвучка, о выходе которой можно уведомлять: источник расписания знает этот тайтл.
pub async fn title_has_dub(db: &PgPool, title_id: i64) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar(
        "select exists (select 1 from catalog.title_external_ids where title_id = $1 and provider = 'anilibria')",
    )
    .bind(title_id)
    .fetch_one(db)
    .await?)
}

pub async fn is_subscribed(db: &PgPool, user_id: i64, title_id: i64) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar(
        "select exists (select 1 from diary.dub_subscriptions where user_id = $1 and title_id = $2)",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_one(db)
    .await?)
}

/// Подписаться на озвучку тайтла (идемпотентно). Нельзя подписаться на то, чего нет: тайтл без озвучки у источника — `409 dub_unavailable`.
/// Лимит тарифа списывается в той же транзакции, что и создание подписки.
pub async fn subscribe(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
) -> Result<DubSubscribeResult, ApiError> {
    ensure_enabled(cfg)?;
    let mut tx = db.begin().await?;
    visibility::require_visible(&mut tx, title_id).await?;
    let has_dub: bool = sqlx::query_scalar(
        "select exists (select 1 from catalog.title_external_ids where title_id = $1 and provider = 'anilibria')",
    )
    .bind(title_id)
    .fetch_one(&mut *tx)
    .await?;
    if !has_dub {
        return Err(ApiError::Conflict(
            "dub_unavailable: there is no Russian dub for this title".into(),
        ));
    }
    let inserted: Option<i64> = sqlx::query_scalar(
        "insert into diary.dub_subscriptions (user_id, title_id) values ($1, $2)
         on conflict (user_id, title_id) do nothing returning id",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(&mut *tx)
    .await?;
    if inserted.is_some() {
        entitlements::consume_conn(&mut tx, user_id, FEATURE, Some(1)).await?;
    }
    let row: Row = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} where s.user_id = $1 and s.title_id = $2"
    )))
    .bind(user_id)
    .bind(title_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(DubSubscribeResult {
        created: inserted.is_some(),
        subscription: row.into(),
    })
}

/// Отписаться (идемпотентно): место в лимите освобождается в той же транзакции.
pub async fn unsubscribe(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
) -> Result<(), ApiError> {
    ensure_enabled(cfg)?;
    let mut tx = db.begin().await?;
    let removed =
        sqlx::query("delete from diary.dub_subscriptions where user_id = $1 and title_id = $2")
            .bind(user_id)
            .bind(title_id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if removed > 0 {
        entitlements::release_conn(&mut tx, user_id, FEATURE, 1).await?;
    }
    tx.commit().await?;
    Ok(())
}
