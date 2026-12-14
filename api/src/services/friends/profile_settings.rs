//! Что человек показывает в профиле друзьям (`docs/profile-design.md`): выключатели блоков поверх уровня доступа.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::error::ApiError;

#[derive(Debug, Clone, Copy, Serialize, ToSchema, FromRow)]
pub struct ProfileSettings {
    /// Итоги дневника.
    pub show_stats: bool,
    /// «Смотрит сейчас».
    pub show_watching: bool,
    /// Любимое (с уровня друзей `ratings`).
    pub show_favorites: bool,
    pub show_genres: bool,
    /// Последняя активность (с уровня друзей `history`).
    pub show_activity: bool,
    /// Число общих друзей.
    pub show_mutual: bool,
    /// Полка достижений.
    pub show_achievements: bool,
}

impl Default for ProfileSettings {
    fn default() -> Self {
        Self {
            show_stats: true,
            show_watching: true,
            show_favorites: true,
            show_genres: true,
            show_activity: true,
            show_mutual: true,
            show_achievements: true,
        }
    }
}

/// Частичное изменение: отсутствующее поле не меняется.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutProfileSettings {
    pub show_stats: Option<bool>,
    pub show_watching: Option<bool>,
    pub show_favorites: Option<bool>,
    pub show_genres: Option<bool>,
    pub show_activity: Option<bool>,
    pub show_mutual: Option<bool>,
    pub show_achievements: Option<bool>,
}

pub async fn get(db: &PgPool, user: i64) -> Result<ProfileSettings, ApiError> {
    Ok(sqlx::query_as(
        "select show_stats, show_watching, show_favorites, show_genres, show_activity, show_mutual, show_achievements
           from friends.profile_settings where user_id = $1",
    )
    .bind(user)
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

pub async fn put(
    db: &PgPool,
    user: i64,
    req: PutProfileSettings,
) -> Result<ProfileSettings, ApiError> {
    let cur = get(db, user).await?;
    let next = ProfileSettings {
        show_stats: req.show_stats.unwrap_or(cur.show_stats),
        show_watching: req.show_watching.unwrap_or(cur.show_watching),
        show_favorites: req.show_favorites.unwrap_or(cur.show_favorites),
        show_genres: req.show_genres.unwrap_or(cur.show_genres),
        show_activity: req.show_activity.unwrap_or(cur.show_activity),
        show_mutual: req.show_mutual.unwrap_or(cur.show_mutual),
        show_achievements: req.show_achievements.unwrap_or(cur.show_achievements),
    };
    sqlx::query(
        "insert into friends.profile_settings (user_id, show_stats, show_watching, show_favorites, show_genres, show_activity, show_mutual, show_achievements)
         values ($1, $2, $3, $4, $5, $6, $7, $8)
         on conflict (user_id) do update set show_stats = excluded.show_stats, show_watching = excluded.show_watching,
             show_favorites = excluded.show_favorites, show_genres = excluded.show_genres,
             show_activity = excluded.show_activity, show_mutual = excluded.show_mutual,
             show_achievements = excluded.show_achievements, updated_at = now()",
    )
    .bind(user)
    .bind(next.show_stats)
    .bind(next.show_watching)
    .bind(next.show_favorites)
    .bind(next.show_genres)
    .bind(next.show_activity)
    .bind(next.show_mutual)
    .bind(next.show_achievements)
    .execute(db)
    .await?;
    Ok(next)
}
