//! Настройки модуля «Дневник». Флаги только хранятся (публичный список и уведомления о новых сериях ещё не реализованы).
//! Общие настройки (часовой пояс, язык, время дайджеста) живут в хабе (`/v1/me/settings`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::error::ApiError;

#[derive(Debug, Serialize, ToSchema)]
pub struct DiarySettings {
    /// Публичность списка (флаг хранится; публичных страниц пока нет).
    pub list_public: bool,
    /// Уведомления о новых сериях (флаг хранится; уведомления пока не отправляются).
    pub notify_new_episodes: bool,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutDiarySettings {
    pub list_public: bool,
    pub notify_new_episodes: bool,
}

pub async fn get(db: &PgPool, user_id: i64) -> Result<DiarySettings, ApiError> {
    let row: Option<(bool, bool, DateTime<Utc>)> = sqlx::query_as(
        "select list_public, notify_new_episodes, updated_at from diary.settings where user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(match row {
        Some((list_public, notify_new_episodes, updated_at)) => DiarySettings {
            list_public,
            notify_new_episodes,
            updated_at: Some(updated_at),
        },
        // Строки ещё нет: значения по умолчанию из схемы.
        None => DiarySettings {
            list_public: false,
            notify_new_episodes: false,
            updated_at: None,
        },
    })
}

/// Заменяет настройки целиком (абсолютные значения: повтор безопасен).
pub async fn put(
    db: &PgPool,
    user_id: i64,
    req: PutDiarySettings,
) -> Result<DiarySettings, ApiError> {
    let (list_public, notify_new_episodes, updated_at): (bool, bool, DateTime<Utc>) = sqlx::query_as(
        "insert into diary.settings (user_id, list_public, notify_new_episodes) values ($1, $2, $3)
         on conflict (user_id) do update set list_public = excluded.list_public,
                                             notify_new_episodes = excluded.notify_new_episodes
         returning list_public, notify_new_episodes, updated_at",
    )
    .bind(user_id)
    .bind(req.list_public)
    .bind(req.notify_new_episodes)
    .fetch_one(db)
    .await?;
    Ok(DiarySettings {
        list_public,
        notify_new_episodes,
        updated_at: Some(updated_at),
    })
}
