//! Способы входа человека (`hub.identities`): список, привязка нового и отвязка (`docs/logins.md`).
//!
//! Telegram связывает сайт с ботами, поэтому его не отвязывают: иначе бот при следующем сообщении завёл бы человеку второй аккаунт.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::error::ApiError;

pub const TELEGRAM: &str = "telegram";

/// Привязанный способ входа.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct Login {
    /// `telegram`, `google` или `discord`.
    pub provider: String,
    /// Имя в этом сервисе, если известно.
    pub username: Option<String>,
    pub linked_at: DateTime<Utc>,
    /// Можно ли отвязать: не Telegram и не единственный способ входа.
    pub removable: bool,
}

pub async fn list(db: &PgPool, user_id: i64) -> Result<Vec<Login>, ApiError> {
    Ok(sqlx::query_as(
        "select provider, username, created_at as linked_at,
                provider <> $2 and count(*) over () > 1 as removable
         from hub.identities where user_id = $1 order by created_at, id",
    )
    .bind(user_id)
    .bind(TELEGRAM)
    .fetch_all(db)
    .await?)
}

/// Telegram id человека; `None` — Telegram не привязан.
pub async fn telegram_id(db: &PgPool, user_id: i64) -> Result<Option<i64>, ApiError> {
    let id: Option<String> = sqlx::query_scalar(
        "select external_id from hub.identities where user_id = $1 and provider = $2",
    )
    .bind(user_id)
    .bind(TELEGRAM)
    .fetch_optional(db)
    .await?;
    Ok(id.and_then(|id| id.parse().ok()))
}

/// Чем админка называет человека: Telegram id, а без Telegram — номер аккаунта со знаком минус (у Telegram id людей всегда больше нуля).
pub fn admin_key(user_id: i64, telegram_id: Option<i64>) -> i64 {
    telegram_id.unwrap_or(-user_id)
}

/// Аккаунт по [`admin_key`].
pub async fn by_admin_key(db: impl sqlx::PgExecutor<'_>, key: i64) -> Result<i64, ApiError> {
    sqlx::query_scalar(
        "select user_id from hub.identities where provider = $2 and external_id = $1::text
         union all
         select id from hub.users where id = -$1
           and not exists (select 1 from hub.identities where user_id = -$1 and provider = $2)",
    )
    .bind(key)
    .bind(TELEGRAM)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("user not found".into()))
}

/// Чей это способ входа.
pub async fn owner(
    db: &PgPool,
    provider: &str,
    external_id: &str,
) -> Result<Option<i64>, ApiError> {
    Ok(sqlx::query_scalar(
        "select user_id from hub.identities where provider = $1 and external_id = $2",
    )
    .bind(provider)
    .bind(external_id)
    .fetch_optional(db)
    .await?)
}

/// Итог привязки.
#[derive(Debug, PartialEq, Eq)]
pub enum Attached {
    /// Привязан (или уже был привязан к этому человеку).
    Done,
    /// Этим способом уже входят в другой аккаунт (его номер).
    Taken(i64),
    /// У человека привязан другой аккаунт этого сервиса.
    Another,
}

pub async fn attach(
    db: &PgPool,
    user_id: i64,
    provider: &str,
    external_id: &str,
    username: Option<&str>,
) -> Result<Attached, ApiError> {
    let added = sqlx::query(
        "insert into hub.identities (user_id, provider, external_id, username)
         values ($1, $2, $3, $4) on conflict do nothing",
    )
    .bind(user_id)
    .bind(provider)
    .bind(external_id)
    .bind(username)
    .execute(db)
    .await?
    .rows_affected();
    if added == 1 {
        return Ok(Attached::Done);
    }
    Ok(match owner(db, provider, external_id).await? {
        Some(id) if id == user_id => Attached::Done,
        Some(id) => Attached::Taken(id),
        None => Attached::Another,
    })
}

/// Отвязывает способ входа. Последний и Telegram остаются.
pub async fn detach(db: &PgPool, user_id: i64, provider: &str) -> Result<Vec<Login>, ApiError> {
    let mut tx = db.begin().await?;
    // две отвязки сразу не должны оставить человека совсем без входа
    sqlx::query("select 1 from hub.users where id = $1 for update")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let linked: Vec<String> =
        sqlx::query_scalar("select provider from hub.identities where user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *tx)
            .await?;
    if !linked.iter().any(|p| p == provider) {
        return Err(ApiError::NotFound("login is not linked".into()));
    }
    if provider == TELEGRAM || linked.len() == 1 {
        return Err(ApiError::Conflict("this login cannot be removed".into()));
    }
    sqlx::query("delete from hub.identities where user_id = $1 and provider = $2")
        .bind(user_id)
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    list(db, user_id).await
}
