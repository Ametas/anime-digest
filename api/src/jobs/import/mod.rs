//! Импорт публичного списка пользователя из внешнего источника (воркер). Источник — любой включённый провайдер, который заявил `user_lists`
//! (Shikimori, AniList, MyAnimeList, Kitsu); он записан в самой задаче (`import_jobs.source`).
//!
//! Поток: воркер «арендует» задачу (`locked_until`), скачивает публичный список целиком в снимок `diary.import_items`
//! (статусы приводит к нашим сам провайдер, 18+ отмечается сразу, если источник это знает), затем обрабатывает снимок пачками:
//! недостающие тайтлы подгружает пачкой через лимитер и принимает общим приёмом каталога, а записи, счётчики задачи и состояния строк
//! меняет **одной транзакцией**. Поэтому падение воркера в любой точке не создаёт дублей и не теряет прогресс: необработанные строки остаются
//! `pending`, после окончания аренды задачу подхватывает любой воркер.
//!
//! Задача переносит один раздел (`import_jobs.media_type`): аниме или мангу. У манги `progress` — главы, тома отдельно, лимит свой.
//!
//! Правила: существующие записи не перезаписываются (`exists`); 18+ пропускаются (`adult`: по голосу источника или по итоговому тайтлу каталога);
//! тайтлы, которых нет в каталоге и у источника, — `not_found`; упёрлись в лимит записей тарифа — импорт останавливается на лимите,
//! остаток — `over_limit` (а то, что уже есть в дневнике, — по-прежнему `exists`). События: `diary.entry_added` на каждую запись (источник `import`); события завершения не шлются: импорт переносит
//! историю, а не отмечает просмотр.

use crate::services::{
    catalog::{ingest, visibility::TitleFacts},
    diary::{
        Status, entries_feature, import_snapshot,
        imports::{FILE_ID_SPACE, FILE_SOURCE},
        rules::{self, EntryState, Patch},
    },
    entitlements, events,
    events::topic,
    providers::{self, Call, MediaType, Provider, ProviderError, Registry},
};
use anyhow::Result;
use serde_json::json;
use sqlx::{FromRow, PgPool};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ImportConfig {
    /// Сколько тайтлов обрабатывается за одну транзакцию.
    pub batch: usize,
    /// На сколько секунд воркер арендует задачу; упавший воркер перестаёт её продлевать.
    pub lease_secs: f64,
    /// Через сколько секунд повторить после сбоя сети.
    pub retry_delay_secs: f64,
    /// После стольких сбоев подряд задача считается проваленной (`<источник>_unavailable`).
    pub max_failures: i32,
}

impl Default for ImportConfig {
    fn default() -> Self {
        Self {
            batch: 50,
            lease_secs: 180.0,
            retry_delay_secs: 20.0,
            max_failures: 20,
        }
    }
}

#[derive(FromRow)]
struct Claimed {
    id: Uuid,
    user_id: i64,
    source: String,
    external_username: String,
    list_loaded: bool,
    #[sqlx(rename = "media_type", try_from = "String")]
    media: MediaType,
}

enum Outcome {
    /// Задача завершена успешно.
    Finished,
    /// Задача провалена с кодом ошибки.
    Failed(&'static str),
    /// Источник недоступен: пробуем позже.
    Transient(String),
    /// Сбой у нас (база, битая запись): тоже пробуем позже, но не вечно. Иначе одна запись навсегда оставила бы импорт «идущим», а новый не начать.
    Internal(String),
}

#[derive(FromRow, Clone)]
struct Item {
    external_id: String,
    status: String,
    progress: i32,
    progress_volumes: i32,
    rating: Option<i16>,
    note: Option<String>,
}

#[derive(Clone)]
enum Resolution {
    Title { title_id: i64, facts: TitleFacts },
    Adult,
    NotFound,
}

/// Берёт одну задачу и ведёт её до конца (или до сбоя). Возвращает число обработанных тайтлов.
pub async fn run_pending(db: &PgPool, reg: &Registry, cfg: &ImportConfig) -> Result<usize> {
    let claimed: Option<Claimed> = sqlx::query_as(
        "update diary.import_jobs set status = 'running', locked_until = now() + make_interval(secs => $1::float8)
         where id = (select id from diary.import_jobs
                     where status in ('queued', 'running') and (locked_until is null or locked_until < now())
                     order by created_at limit 1 for update skip locked)
         returning id, user_id, source, external_username, list_loaded, media_type",
    )
    .bind(cfg.lease_secs)
    .fetch_optional(db)
    .await?;
    let Some(job) = claimed else {
        return Ok(0);
    };
    let (outcome, done) = process(db, reg, cfg, &job)
        .await
        .unwrap_or_else(|e| (Outcome::Internal(format!("{e:#}")), 0));
    let internal = matches!(outcome, Outcome::Internal(_));
    match outcome {
        Outcome::Finished => {
            sqlx::query(
                "update diary.import_jobs set status = 'done', finished_at = now(), locked_until = null
                 where id = $1 and status = 'running'",
            )
            .bind(job.id)
            .execute(db)
            .await?;
        }
        Outcome::Failed(code) => fail(db, job.id, code).await?,
        Outcome::Transient(reason) | Outcome::Internal(reason) => {
            let attempts: i32 = sqlx::query_scalar(
                "update diary.import_jobs set attempts = attempts + 1,
                        locked_until = now() + make_interval(secs => $2::float8)
                 where id = $1 and status = 'running' returning attempts",
            )
            .bind(job.id)
            .bind(cfg.retry_delay_secs)
            .fetch_optional(db)
            .await?
            .unwrap_or(0);
            tracing::warn!(job = %job.id, source = %job.source, attempts, reason, "import paused");
            if attempts >= cfg.max_failures {
                let code = if internal {
                    "internal_error"
                } else {
                    unavailable_code(&job.source)
                };
                fail(db, job.id, code).await?;
            }
        }
    }
    Ok(done)
}

/// Код ошибки «источник недоступен» для задачи: у каждого источника свой (бот показывает понятный текст).
fn unavailable_code(source: &str) -> &'static str {
    match source {
        "shikimori" => "shikimori_unavailable",
        "anilist" => "anilist_unavailable",
        "mal" => "mal_unavailable",
        "kitsu" => "kitsu_unavailable",
        "yummyanime" => "yummyanime_unavailable",
        _ => "source_unavailable",
    }
}

async fn fail(db: &PgPool, id: Uuid, code: &str) -> Result<()> {
    sqlx::query(
        "update diary.import_jobs set status = 'failed', error = $2, finished_at = now(), locked_until = null
         where id = $1 and status = 'running'",
    )
    .bind(id)
    .bind(code)
    .execute(db)
    .await?;
    tracing::info!(job = %id, code, "import failed");
    Ok(())
}

async fn touch_lease(db: &PgPool, id: Uuid, cfg: &ImportConfig) -> Result<()> {
    sqlx::query(
        "update diary.import_jobs set locked_until = now() + make_interval(secs => $2::float8)
         where id = $1 and status = 'running'",
    )
    .bind(id)
    .bind(cfg.lease_secs)
    .execute(db)
    .await?;
    Ok(())
}

async fn process(
    db: &PgPool,
    reg: &Registry,
    cfg: &ImportConfig,
    job: &Claimed,
) -> Result<(Outcome, usize)> {
    // Список из файла уже в снимке (его пишет API при создании задачи): источника списка нет, id ключуются в пространстве Shikimori.
    // Иначе: источник выключили после создания задачи или он не умеет читать списки — ждём (его могут включить обратно), потом задача провалится.
    let provider = if job.source == FILE_SOURCE {
        None
    } else {
        let Some(p) = reg.get(&job.source).filter(|p| p.capabilities().user_lists) else {
            return Ok((
                Outcome::Transient(format!("source {} is not enabled", job.source)),
                0,
            ));
        };
        Some(p)
    };
    // Записи списка ключуются в пространстве `space`: у всех источников это они сами, у файла MAL-XML — Shikimori (id MyAnimeList).
    // Тайтлы ищутся и подгружаются через источник этого пространства; если он выключен, ждём, как и с выключенным источником списка.
    let space = provider
        .as_ref()
        .map_or(FILE_ID_SPACE, |p| p.list_id_space());
    let Some(catalog) = reg.get(space) else {
        return Ok((
            Outcome::Transient(format!("source {space} is not enabled")),
            0,
        ));
    };
    if !job.list_loaded {
        // снимок файла пишет API в одной транзакции с задачей: без него задача из файла не имеет смысла
        let Some(provider) = &provider else {
            return Ok((Outcome::Failed("source_unsupported"), 0));
        };
        if let Some(stop) = load_list(db, provider.as_ref(), job).await? {
            return Ok((stop, 0));
        }
    }
    let mut done = 0;
    loop {
        touch_lease(db, job.id, cfg).await?;
        // место на тарифе может кончиться: сначала то, что смотрят сейчас, а не то, у чего меньше номер
        let items: Vec<Item> = sqlx::query_as(
            "select external_id, status, progress, progress_volumes, rating, note from diary.import_items
             where job_id = $1 and state = 'pending'
             order by array_position(array['watching', 'on_hold', 'completed', 'planned', 'dropped'], status), external_id limit $2",
        )
        .bind(job.id)
        .bind(cfg.batch as i64)
        .fetch_all(db)
        .await?;
        if items.is_empty() {
            return Ok((Outcome::Finished, done));
        }
        let resolved = match resolve(db, reg, catalog.as_ref(), cfg, job, &items).await? {
            Ok(r) => r,
            Err(stop) => return Ok((stop, done)),
        };
        if !apply_batch(db, cfg, job, space, &items, resolved).await? {
            // задачу перехватил другой воркер или она остановлена: не мешаем
            return Ok((Outcome::Transient("job taken over".into()), done));
        }
        done += items.len();
    }
}

fn stop_for(err: ProviderError) -> Outcome {
    match err {
        ProviderError::NotFound => Outcome::Failed("profile_not_found"),
        ProviderError::Forbidden => Outcome::Failed("profile_private"),
        ProviderError::Unsupported(_) => Outcome::Failed("source_unsupported"),
        other => Outcome::Transient(other.to_string()),
    }
}

mod list;
#[allow(unused_imports)]
pub use list::*;
mod resolve;
#[allow(unused_imports)]
pub use resolve::*;
mod apply;
#[allow(unused_imports)]
pub use apply::*;
