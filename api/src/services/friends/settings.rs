//! Как человек называется у друзей и общий выключатель приёма рекомендаций.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::error::ApiError;

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendSettings {
    /// Как вас видят друзья; `null` — показывается имя из хаба.
    pub alias: Option<String>,
    /// Принимать рекомендации тайтлов от друзей (общий выключатель; по каждому другу — в `PUT /me/friends/{link}/prefs`).
    pub accept_shares: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutFriendSettings {
    /// Имя для друзей, 1..32 символа; пустая строка или отсутствие сбрасывает на имя из хаба.
    pub alias: Option<String>,
    pub accept_shares: bool,
}

pub async fn get(db: &PgPool, user_id: i64) -> Result<FriendSettings, ApiError> {
    let row: Option<(Option<String>, bool)> =
        sqlx::query_as("select alias, accept_shares from friends.settings where user_id = $1")
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    let (alias, accept_shares) = row.unwrap_or((None, true));
    Ok(FriendSettings {
        alias,
        accept_shares,
    })
}

pub async fn put(
    db: &PgPool,
    user_id: i64,
    req: PutFriendSettings,
) -> Result<FriendSettings, ApiError> {
    let alias = req
        .alias
        .as_deref()
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(str::to_string);
    if alias
        .as_deref()
        .is_some_and(|a| a.chars().count() > 32 || a.chars().any(char::is_control))
    {
        return Err(ApiError::invalid(
            "alias must be 1..32 characters without control characters",
        ));
    }
    sqlx::query(
        "insert into friends.settings (user_id, alias, accept_shares) values ($1, $2, $3)
         on conflict (user_id) do update set alias = excluded.alias, accept_shares = excluded.accept_shares, updated_at = now()",
    )
    .bind(user_id)
    .bind(alias)
    .bind(req.accept_shares)
    .execute(db)
    .await?;
    get(db, user_id).await
}
