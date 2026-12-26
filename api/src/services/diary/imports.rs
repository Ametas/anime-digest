//! Импорт списка из внешнего сервиса: создание задачи и чтение прогресса (API). Саму работу делает воркер
//! (`jobs::import`): задача возобновляема и идемпотентна, состояние лежит в `diary.import_jobs` и `diary.import_items`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{Status, import_file, import_snapshot};
use crate::{
    error::ApiError,
    services::{
        entitlements,
        providers::{MediaType, Provider, Registry},
    },
};

pub const IMPORT_FEATURE: &str = "diary.import";
const MAX_USERNAME_CHARS: usize = 64;
/// Код «источника» задач из файла (строка реестра `catalog.providers`, миграция 0027); записи в файле ключуются id MyAnimeList = Shikimori.
pub const FILE_SOURCE: &str = "file";
/// Пространство id записей файла.
pub const FILE_ID_SPACE: &str = "shikimori";

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StartImport {
    /// Источник списка: код включённого провайдера, который умеет читать публичные списки (`shikimori`, `anilist`, `mal`, `kitsu`, `yummyanime`).
    pub source: String,
    /// Ник пользователя на внешнем сервисе (публичный список).
    pub username: String,
    /// Какой список переносить: `anime` (по умолчанию) или `manga` (умеет Shikimori).
    #[serde(default)]
    pub media: MediaType,
}

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct ImportJob {
    pub id: Uuid,
    pub source: String,
    /// Чей список: `anime` или `manga`. У файла раздел определяется по нему самому.
    #[sqlx(rename = "media_type", try_from = "String")]
    pub media: MediaType,
    #[sqlx(rename = "external_username")]
    pub username: String,
    /// `queued`, `running`, `done`, `failed`.
    pub status: String,
    /// Тайтлов в списке пользователя (известно, когда список загружен).
    pub total: i32,
    /// Обработано тайтлов (добавлено, пропущено, 18+, не найдено, не поместилось).
    pub processed: i32,
    pub added: i32,
    /// Уже были в дневнике: не перезаписываются.
    pub skipped: i32,
    /// 18+ пропущены.
    pub skipped_adult: i32,
    /// Нет в каталоге и на Shikimori.
    pub not_found: i32,
    /// Не поместились в лимит записей тарифа: импорт остановился на лимите.
    pub over_limit: i32,
    /// Код ошибки у `failed`: `profile_not_found`, `profile_private`, `empty_list`, `<источник>_unavailable` (`shikimori_unavailable`, `anilist_unavailable`, `mal_unavailable`, `kitsu_unavailable`, `yummyanime_unavailable`), `source_unsupported`, `internal_error` (сбой у нас); у импорта из файла (`source = file`) ещё `file_not_mal_xml`, `file_not_anime`, `file_too_big`.
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ActiveImport {
    /// Активная (`queued` или `running`) задача пользователя; `null`, если её нет.
    pub job: Option<ImportJob>,
}

macro_rules! job_cols {
    () => {
        "id, source, media_type, external_username, status, total, processed, added, skipped, skipped_adult, not_found, over_limit, error, created_at, finished_at"
    };
}

/// Ник допустим, если он непустой, не длиннее 64 символов и не содержит управляющих символов и разделителей URL.
pub fn valid_username(name: &str) -> bool {
    let n = name.chars().count();
    (1..=MAX_USERNAME_CHARS).contains(&n)
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | '?' | '#' | '%' | '&'))
}

/// Соответствие статусов Shikimori нашим. `rewatching` (пересматриваю) считаем `watching`: пересмотры вне объёма.
pub fn map_status(shikimori: &str) -> Option<Status> {
    match shikimori {
        "planned" => Some(Status::Planned),
        "watching" | "rewatching" => Some(Status::Watching),
        "completed" => Some(Status::Completed),
        "on_hold" => Some(Status::OnHold),
        "dropped" => Some(Status::Dropped),
        _ => None,
    }
}

/// Создаёт задачу (ответ сразу, работа в воркере). Доступно по флагу тарифа `diary.import`; не больше одной активной задачи.
pub async fn start(
    db: &PgPool,
    providers: &Registry,
    user_id: i64,
    req: StartImport,
) -> Result<ImportJob, ApiError> {
    let can = |p: &dyn Provider| {
        p.capabilities().user_lists
            && (req.media.is_anime() || (providers.config().manga.get() && p.manga().is_some()))
    };
    let source = providers
        .get(&req.source)
        .filter(|p| can(p.as_ref()))
        .map(|p| p.code())
        .ok_or_else(|| {
            let supported: Vec<&str> = providers
                .with(|c| c.user_lists)
                .iter()
                .filter(|p| can(p.as_ref()))
                .map(|p| p.code())
                .collect();
            ApiError::invalid(format!(
                "source must be one of the enabled sources that can read user lists: {}",
                supported.join(", ")
            ))
        })?;
    let username = req.username.trim();
    if !valid_username(username) {
        return Err(ApiError::invalid(
            "username is empty, too long or contains forbidden characters",
        ));
    }
    let feature = entitlements::feature(db, user_id, IMPORT_FEATURE).await?;
    if !feature.is_some_and(|f| f.enabled) {
        return Err(ApiError::FeatureDisabled {
            feature: IMPORT_FEATURE.to_string(),
        });
    }
    let created = sqlx::query_as::<_, ImportJob>(concat!(
        "insert into diary.import_jobs (user_id, source, external_username, media_type) values ($1, $2, $3, $4) returning ",
        job_cols!()
    ))
    .bind(user_id)
    .bind(source)
    .bind(username)
    .bind(req.media.as_str())
    .fetch_one(db)
    .await;
    match created {
        Ok(job) => Ok(job),
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("23505") => Err(
            ApiError::Conflict("an import is already running for this user".into()),
        ),
        Err(e) => Err(e.into()),
    }
}

/// Имя файла для показа: без управляющих символов и разделителей пути, не длиннее ника.
fn display_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let clean: String = base
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_USERNAME_CHARS)
        .collect();
    let clean = clean.trim().to_string();
    if clean.is_empty() {
        "file".into()
    } else {
        clean
    }
}

/// Задача импорта из файла (MyAnimeList XML и совместимые). Файл разбирается сразу: нечитаемый — задача `failed` с кодом (`file_not_mal_xml`,
/// `file_not_anime`, `file_too_big`, `empty_list`), годный — `queued` (аниме или манга — видно по файлу; `manga` — включена ли манга) со снимком списка, дальше работает воркер. Флаг тарифа и «одна
/// активная задача» те же, что у импорта по нику.
pub async fn start_file(
    db: &PgPool,
    user_id: i64,
    name: &str,
    bytes: Vec<u8>,
    manga: bool,
) -> Result<ImportJob, ApiError> {
    let feature = entitlements::feature(db, user_id, IMPORT_FEATURE).await?;
    if !feature.is_some_and(|f| f.enabled) {
        return Err(ApiError::FeatureDisabled {
            feature: IMPORT_FEATURE.to_string(),
        });
    }
    let name = display_name(name);
    // разбор файла — работа процессора: не на потоке запросов
    let parsed = tokio::task::spawn_blocking(move || import_file::parse(&bytes, manga))
        .await
        .map_err(ApiError::internal)?;
    let mut tx = db.begin().await?;
    let created = match &parsed {
        Ok(parsed) => {
            sqlx::query_as::<_, ImportJob>(concat!(
                "insert into diary.import_jobs (user_id, source, external_username, media_type) values ($1, $2, $3, $4) returning ",
                job_cols!()
            ))
            .bind(user_id)
            .bind(FILE_SOURCE)
            .bind(&name)
            .bind(parsed.media.as_str())
            .fetch_one(&mut *tx)
            .await
        }
        Err(e) => {
            sqlx::query_as::<_, ImportJob>(concat!(
                "insert into diary.import_jobs (user_id, source, external_username, status, error, finished_at)
                 values ($1, $2, $3, 'failed', $4, now()) returning ",
                job_cols!()
            ))
            .bind(user_id)
            .bind(FILE_SOURCE)
            .bind(&name)
            .bind(e.code())
            .fetch_one(&mut *tx)
            .await
        }
    };
    let job = match created {
        Ok(job) => job,
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("23505") => {
            return Err(ApiError::Conflict(
                "an import is already running for this user".into(),
            ));
        }
        Err(e) => return Err(e.into()),
    };
    if let Ok(parsed) = &parsed {
        import_snapshot::write(&mut tx, job.id, FILE_ID_SPACE, &parsed.entries).await?;
        tracing::info!(job = %job.id, entries = parsed.entries.len(), skipped = parsed.skipped, "file import accepted");
    }
    tx.commit().await?;
    // счётчики записал снимок: отдаём задачу в её настоящем виде
    get(db, user_id, job.id).await
}

pub async fn get(db: &PgPool, user_id: i64, id: Uuid) -> Result<ImportJob, ApiError> {
    sqlx::query_as::<_, ImportJob>(concat!(
        "select ",
        job_cols!(),
        " from diary.import_jobs where id = $1 and user_id = $2"
    ))
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("import not found".into()))
}

pub async fn active(db: &PgPool, user_id: i64) -> Result<ActiveImport, ApiError> {
    let job = sqlx::query_as::<_, ImportJob>(concat!(
        "select ",
        job_cols!(),
        " from diary.import_jobs where user_id = $1 and status in ('queued', 'running')"
    ))
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(ActiveImport { job })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_validated() {
        for ok in ["morr", "Some_User-1.2", "Иван Иванов", "a"] {
            assert!(valid_username(ok), "{ok}");
        }
        for bad in [
            "",
            "a/b",
            "a?b",
            "a#b",
            "a%20b",
            "a\nb",
            "a&b",
            &"x".repeat(65),
        ] {
            assert!(!valid_username(bad), "{bad:?}");
        }
    }

    #[test]
    fn shikimori_statuses_map_to_ours() {
        assert_eq!(map_status("planned"), Some(Status::Planned));
        assert_eq!(map_status("watching"), Some(Status::Watching));
        assert_eq!(map_status("rewatching"), Some(Status::Watching));
        assert_eq!(map_status("completed"), Some(Status::Completed));
        assert_eq!(map_status("on_hold"), Some(Status::OnHold));
        assert_eq!(map_status("dropped"), Some(Status::Dropped));
        assert_eq!(map_status("weird"), None);
    }
}
