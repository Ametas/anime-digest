//! Настройки модуля «Дневник». Флаги только хранятся (публичный список и уведомления о новых сериях ещё не реализованы).
//! Общие настройки (часовой пояс, язык, время дайджеста) живут в хабе (`/v1/me/settings`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::{error::ApiError, services::providers::ProvidersConfig};

#[derive(Debug, Serialize, ToSchema)]
pub struct DiarySettings {
    /// Публичность списка (флаг хранится; публичных страниц пока нет).
    pub list_public: bool,
    /// Уведомления о новых сериях (флаг хранится; уведомления пока не отправляются).
    pub notify_new_episodes: bool,
    /// Группировать сезоны одной франшизы в списке дневника (по умолчанию да).
    pub group_franchises: bool,
    /// Во франшизах только основная история: состав и «добавить весь состав» берут ТВ-сериалы и фильмы цепочки продолжений, без побочных историй,
    /// спешлов, пересказов, клипов и саундтреков (по умолчанию нет).
    pub main_story_only: bool,
    /// Источник, чьи названия, постер и описание пользователь предпочитает; `null` — по общему приоритету каталога.
    pub preferred_source: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutDiarySettings {
    pub list_public: bool,
    pub notify_new_episodes: bool,
    /// Отсутствует — не меняется.
    pub group_franchises: Option<bool>,
    /// Отсутствует — не меняется.
    pub main_story_only: Option<bool>,
    /// Код источника из `GET /v1/catalog/sources` (допущенный политикой). Пустая строка сбрасывает на общий приоритет; отсутствует — не меняется.
    pub preferred_source: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Row {
    list_public: bool,
    notify_new_episodes: bool,
    group_franchises: bool,
    main_story_only: bool,
    preferred_source: Option<String>,
    updated_at: DateTime<Utc>,
}

impl From<Row> for DiarySettings {
    fn from(r: Row) -> Self {
        Self {
            list_public: r.list_public,
            notify_new_episodes: r.notify_new_episodes,
            group_franchises: r.group_franchises,
            main_story_only: r.main_story_only,
            preferred_source: r.preferred_source,
            updated_at: Some(r.updated_at),
        }
    }
}

pub async fn get(db: &PgPool, user_id: i64) -> Result<DiarySettings, ApiError> {
    let row: Option<Row> = sqlx::query_as(
        "select list_public, notify_new_episodes, group_franchises, main_story_only, preferred_source, updated_at
         from diary.settings where user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(match row {
        Some(r) => r.into(),
        // Строки ещё нет: значения по умолчанию из схемы.
        None => DiarySettings {
            list_public: false,
            notify_new_episodes: false,
            group_franchises: true,
            main_story_only: false,
            preferred_source: None,
            updated_at: None,
        },
    })
}

/// Заменяет настройки (абсолютные значения: повтор безопасен). Новые поля необязательны: старый клиент, который их не шлёт, их не затирает.
/// `preferred_source` должен быть допущенным и включённым источником.
pub async fn put(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    req: PutDiarySettings,
) -> Result<DiarySettings, ApiError> {
    // None — не менять; Some("") — сбросить; иначе проверенный код
    let source: Option<Option<String>> = match req.preferred_source.as_deref() {
        None => None,
        Some("") => Some(None),
        Some(code) => {
            if !cfg.searchable().iter().any(|s| s.code == code) {
                return Err(ApiError::invalid(
                    "preferred_source is not an available source",
                ));
            }
            Some(Some(code.to_string()))
        }
    };
    let row: Row = sqlx::query_as(
        "insert into diary.settings (user_id, list_public, notify_new_episodes, group_franchises, main_story_only, preferred_source)
         values ($1, $2, $3, coalesce($4, true), coalesce($7, false), case when $5 then $6 else null end)
         on conflict (user_id) do update set
             list_public = excluded.list_public,
             notify_new_episodes = excluded.notify_new_episodes,
             group_franchises = coalesce($4, diary.settings.group_franchises),
             main_story_only = coalesce($7, diary.settings.main_story_only),
             preferred_source = case when $5 then $6 else diary.settings.preferred_source end
         returning list_public, notify_new_episodes, group_franchises, main_story_only, preferred_source, updated_at",
    )
    .bind(user_id)
    .bind(req.list_public)
    .bind(req.notify_new_episodes)
    .bind(req.group_franchises)
    .bind(source.is_some())
    .bind(source.flatten())
    .bind(req.main_story_only)
    .fetch_one(db)
    .await?;
    Ok(row.into())
}
