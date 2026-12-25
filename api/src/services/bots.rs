//! Реестр ботов.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::{config::HUB_BOT_CODE, error::ApiError};

#[derive(Debug, Serialize, ToSchema)]
pub struct BotInfo {
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    /// Telegram username без @ (бот сообщает его сам при старте); пусто, если ещё не зарегистрировался.
    pub username: Option<String>,
    /// Ссылка `https://t.me/<username>` или пусто.
    pub url: Option<String>,
    /// Ссылка, открывающая миниапп бота (`https://t.me/<username>?startapp`); пусто, если миниапп не включён.
    pub app_url: Option<String>,
}

#[derive(FromRow)]
struct Row {
    code: String,
    name: String,
    description: Option<String>,
    username: Option<String>,
    mini_app: bool,
}

/// Начало ссылки в миниапп: дальше может идти `=<что открыть>`.
fn app_url(username: &str) -> String {
    format!("https://t.me/{username}?startapp")
}

impl From<Row> for BotInfo {
    fn from(r: Row) -> Self {
        BotInfo {
            app_url: r.username.as_deref().filter(|_| r.mini_app).map(app_url),
            url: r.username.as_ref().map(|u| format!("https://t.me/{u}")),
            code: r.code,
            name: r.name,
            description: r.description,
            username: r.username,
        }
    }
}

/// Боты, которых показываем людям. Служебные (`visible = false`) в список не попадают никому.
pub async fn list_visible(db: &PgPool) -> Result<Vec<BotInfo>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(
        "select code, name, description, username, mini_app from hub.bots where is_active and visible order by code",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(BotInfo::from).collect())
}

/// Миниапп хаба: ссылки в него ставит канал. `None` — не включён или хаб ещё не запускался.
pub async fn hub_app(db: &PgPool) -> Result<Option<String>, sqlx::Error> {
    let username: Option<String> = sqlx::query_scalar(
        "select username from hub.bots where code = $1 and is_active and mini_app and username is not null",
    )
    .bind(HUB_BOT_CODE)
    .fetch_optional(db)
    .await?;
    Ok(username.as_deref().map(app_url))
}

/// Ссылка на бота хаба (`https://t.me/<username>`). `None` — хаб ещё не запускался.
pub async fn hub_url(db: &PgPool) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select 'https://t.me/' || username from hub.bots where code = $1 and is_active and username is not null",
    )
    .bind(HUB_BOT_CODE)
    .fetch_optional(db)
    .await
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RegisterSelf {
    /// Telegram username бота без @ (результат getMe).
    pub username: String,
    /// Включён ли главный миниапп (`has_main_web_app` из getMe).
    #[serde(default)]
    pub mini_app: bool,
}

/// Бот сообщает свой username: правится только его собственная строка реестра (код берётся из токена).
pub async fn register_self(
    db: &PgPool,
    bot_code: &str,
    body: RegisterSelf,
) -> Result<BotInfo, ApiError> {
    let username = body.username.trim().trim_start_matches('@').to_string();
    let valid = (5..=32).contains(&username.len())
        && username.as_bytes()[0].is_ascii_alphabetic()
        && username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !valid {
        return Err(ApiError::invalid(
            "username must be 5..32 characters: latin letters, digits, underscore",
        ));
    }
    let updated = sqlx::query("update hub.bots set username = $2, mini_app = $3 where code = $1")
        .bind(bot_code)
        .bind(&username)
        .bind(body.mini_app)
        .execute(db)
        .await?
        .rows_affected();
    if updated == 0 {
        return Err(ApiError::NotFound(format!(
            "bot {bot_code} is not in the registry"
        )));
    }
    let own: Option<Row> = sqlx::query_as(
        "select code, name, description, username, mini_app from hub.bots where code = $1 and is_active",
    )
    .bind(bot_code)
    .fetch_optional(db)
    .await?;
    own.map(BotInfo::from)
        .ok_or_else(|| ApiError::NotFound(format!("bot {bot_code} is not active")))
}
