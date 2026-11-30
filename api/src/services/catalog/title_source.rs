//! Источник данных конкретного тайтла у конкретного пользователя.
//!
//! Общий выбор (`diary.settings.preferred_source`) остаётся на экране настроек; выбор в карточке относится только к её тайтлу
//! (`diary.title_source_prefs`) и перекрывает общий. Нет строки — общий выбор, нет и его — общий приоритет каталога.
//! После выбора API сообщает, можно ли применить его ко всей франшизе тайтла (есть другие видимые тайтлы с записью этого источника),
//! а применение — отдельный явный вызов: массовая смена без вопроса человеку не делается.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{admission::allowed, visibility};
use crate::{error::ApiError, services::providers::ProvidersConfig};

#[derive(Debug, Deserialize, ToSchema)]
pub struct PutTitleSource {
    /// Код допущенного источника; `null` или пусто — сбросить выбор для этого тайтла (снова действует общий).
    pub source: Option<String>,
}

/// Предложение применить выбор ко всей франшизе тайтла.
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseOffer {
    /// Франшиза каталога.
    pub id: i64,
    /// Сколько ДРУГИХ видимых тайтлов франшизы можно переключить на этот источник (у них есть его записи и выбор ещё не такой).
    pub titles: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TitleSourceResult {
    pub title_id: i64,
    /// Выбранный для тайтла источник; `null` — выбор сброшен.
    pub source: Option<String>,
    /// Есть ли смысл предложить применить выбор ко всей франшизе; `null` — нет (нет франшизы, нечего переключать, выбор сброшен).
    pub franchise: Option<FranchiseOffer>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseSourceResult {
    /// Сколько тайтлов франшизы теперь используют этот источник (включая те, где он уже был выбран).
    pub updated: i64,
}

fn check_source(cfg: &ProvidersConfig, source: Option<&str>) -> Result<Option<String>, ApiError> {
    match source.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(code) => Ok(Some(allowed(cfg, code)?.code.to_string())),
    }
}

/// Выбрать (или сбросить) источник для одного тайтла.
pub async fn set(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
    req: PutTitleSource,
) -> Result<TitleSourceResult, ApiError> {
    let source = check_source(cfg, req.source.as_deref())?;
    let mut conn = db.acquire().await?;
    visibility::require_visible(&mut conn, title_id).await?;
    match &source {
        Some(code) => {
            sqlx::query(
                "insert into diary.title_source_prefs (user_id, title_id, source) values ($1, $2, $3)
                 on conflict (user_id, title_id) do update set source = excluded.source, updated_at = now()",
            )
            .bind(user_id)
            .bind(title_id)
            .bind(code)
            .execute(&mut *conn)
            .await?;
        }
        None => {
            sqlx::query(
                "delete from diary.title_source_prefs where user_id = $1 and title_id = $2",
            )
            .bind(user_id)
            .bind(title_id)
            .execute(&mut *conn)
            .await?;
        }
    }
    let franchise = match &source {
        Some(code) => offer(db, user_id, title_id, code).await?,
        None => None,
    };
    Ok(TitleSourceResult {
        title_id,
        source,
        franchise,
    })
}

/// Франшиза, в которой не меньше двух видимых тайтлов, и сколько других её тайтлов можно переключить на `source`.
async fn offer(
    db: &PgPool,
    user_id: i64,
    title_id: i64,
    source: &str,
) -> Result<Option<FranchiseOffer>, ApiError> {
    let row: Option<(i64, i64)> = sqlx::query_as(concat!(
        "select ft.franchise_id,
                count(*) filter (where t.id <> $1
                                 and exists (select 1 from catalog.source_records r where r.title_id = t.id and r.provider = $3 and r.media_type = 'anime')
                                 and not exists (select 1 from diary.title_source_prefs p where p.user_id = $2 and p.title_id = t.id and p.source = $3)) as switchable,
                count(*) as total
         from catalog.franchise_titles me
         join catalog.franchise_titles ft on ft.franchise_id = me.franchise_id
         join catalog.titles t on t.id = ft.title_id and ",
        visible!("t"),
        "
         where me.title_id = $1
         group by ft.franchise_id
         having count(*) >= 2"
    ))
    .bind(title_id)
    .bind(user_id)
    .bind(source)
    .fetch_optional(db)
    .await
    .map(|r: Option<(i64, i64, i64)>| r.map(|(id, switchable, _)| (id, switchable)))?;
    Ok(row
        .filter(|(_, n)| *n > 0)
        .map(|(id, titles)| FranchiseOffer { id, titles }))
}

/// Применить источник ко всем видимым тайтлам франшизы, у которых есть его записи. `None` — сбросить выбор у всех тайтлов франшизы.
pub async fn set_franchise(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    franchise_id: i64,
    req: PutTitleSource,
) -> Result<FranchiseSourceResult, ApiError> {
    let source = check_source(cfg, req.source.as_deref())?;
    let exists: bool = sqlx::query_scalar(concat!(
        "select exists (select 1 from catalog.franchise_titles ft join catalog.titles t on t.id = ft.title_id and ",
        visible!("t"),
        " where ft.franchise_id = $1)"
    ))
    .bind(franchise_id)
    .fetch_one(db)
    .await?;
    if !exists {
        return Err(ApiError::NotFound("franchise not found".into()));
    }
    let updated = match &source {
        Some(code) => {
            sqlx::query(concat!(
                "insert into diary.title_source_prefs (user_id, title_id, source)
                 select $1, t.id, $3
                 from catalog.franchise_titles ft join catalog.titles t on t.id = ft.title_id and ",
                visible!("t"),
                " where ft.franchise_id = $2
                   and exists (select 1 from catalog.source_records r where r.title_id = t.id and r.provider = $3 and r.media_type = 'anime')
                 on conflict (user_id, title_id) do update set source = excluded.source, updated_at = now()"
            ))
            .bind(user_id)
            .bind(franchise_id)
            .bind(code)
            .execute(db)
            .await?
            .rows_affected() as i64
        }
        None => {
            sqlx::query(
                "delete from diary.title_source_prefs where user_id = $1
                 and title_id in (select title_id from catalog.franchise_titles where franchise_id = $2)",
            )
            .bind(user_id)
            .bind(franchise_id)
            .execute(db)
            .await?
            .rows_affected() as i64
        }
    };
    Ok(FranchiseSourceResult { updated })
}
