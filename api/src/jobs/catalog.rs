//! Синхронизация каталога с Shikimori (воркер) через GraphQL: тайтлы приходят сразу с деталями (рейтинг, жанры, постер, время
//! следующей серии), одним запросом на страницу из 50 тайтлов.
//!
//! * [`sync_ongoing`] — онгоинги и анонсы: страницы по популярности, всё свежее за один проход;
//! * [`sync_popular_page`] — популярный каталог: одна страница (50 тайтлов) за прогон, курсор в `catalog.sync_state`;
//! * [`sync_pending_details`] — тайтлы без деталей (остатки прежних записей «из списка»): пачка по `ids` одним запросом.
//!
//! Всё идёт через общий лимитер ([`crate::services::shikimori::limiter`]) с классом `Worker`. Любой отказ сети (лимит, 429,
//! недоступность) останавливает прогон, не роняя воркер: следующий прогон продолжит. Запись идемпотентна (`ON CONFLICT DO UPDATE`).

use std::time::Duration;

use anyhow::Result;
use sqlx::PgPool;

use crate::services::{
    catalog::sync,
    shikimori::{Anime, Class, ShikiError, Shikimori, graphql::AnimeQuery},
};

/// Воркер готов ждать слот лимитера долго: он не спешит.
const WAIT: Duration = Duration::from_secs(120);
const PAGE: u32 = 50;
const POPULAR_CURSOR: &str = "popular_page";

#[derive(Debug, Clone)]
pub struct CatalogConfig {
    /// Сколько страниц онгоингов обходим за прогон (по 50).
    pub ongoing_max_pages: u32,
    /// Сколько страниц анонсов (самые популярные).
    pub anons_max_pages: u32,
    /// Сколько страниц популярного каталога обходим до возврата к началу.
    pub popular_max_pages: u32,
    /// Сколько тайтлов без деталей догружаем за прогон (не больше 50: предел GraphQL на запрос).
    pub details_per_run: usize,
    /// Оставлено для совместимости настроек: свежесть деталей теперь обеспечивает сам обход (каждый прогон обновляет страницу целиком).
    pub stale_hours: i64,
}

impl Default for CatalogConfig {
    fn default() -> Self {
        Self {
            ongoing_max_pages: 10,
            anons_max_pages: 5,
            popular_max_pages: 200,
            details_per_run: 50,
            stale_hours: 24,
        }
    }
}

/// Остановка прогона из-за сети — не ошибка воркера: логируем и выходим с тем, что успели.
fn stop_on_network(err: &ShikiError, what: &str) {
    tracing::warn!(error = %err, job = what, "shikimori is not available now, run stopped");
}

/// Сохраняет тайтлы с деталями; битые записи пропускает. Возвращает, сколько сохранено.
async fn save_all(db: &PgPool, shiki: &Shikimori, list: &[Anime]) -> Result<usize> {
    let cfg = shiki.config();
    let mut saved = 0;
    for a in list {
        match sync::map_detail(a, &cfg.base_url, cfg.hide_r_plus) {
            Ok(row) => {
                sync::save_detail(db, &row).await?;
                saved += 1;
            }
            Err(err) => tracing::warn!(shikimori_id = a.id, error = %err, "skipping broken title"),
        }
    }
    Ok(saved)
}

/// Онгоинги и анонсы. Возвращает число сохранённых тайтлов.
pub async fn sync_ongoing(db: &PgPool, shiki: &Shikimori, cfg: &CatalogConfig) -> Result<usize> {
    let mut saved = 0;
    for (status, max_pages) in [
        ("ongoing", cfg.ongoing_max_pages),
        ("anons", cfg.anons_max_pages),
    ] {
        for page in 1..=max_pages {
            let list = match shiki
                .animes(
                    Class::Worker,
                    WAIT,
                    &AnimeQuery {
                        status: Some(status),
                        order: Some("popularity"),
                        page,
                        limit: PAGE,
                        censored: Some(true),
                        ..AnimeQuery::default()
                    },
                )
                .await
            {
                Ok(list) => list,
                Err(err) => {
                    stop_on_network(&err, "catalog_ongoing");
                    return Ok(saved);
                }
            };
            saved += save_all(db, shiki, &list).await?;
            if (list.len() as u32) < PAGE {
                break;
            }
        }
    }
    Ok(saved)
}

async fn cursor(db: &PgPool, key: &str) -> Result<u32> {
    let v: Option<serde_json::Value> =
        sqlx::query_scalar("select value from catalog.sync_state where key = $1")
            .bind(key)
            .fetch_optional(db)
            .await?;
    Ok(v.and_then(|v| v["page"].as_u64()).unwrap_or(1).max(1) as u32)
}

async fn set_cursor(db: &PgPool, key: &str, page: u32) -> Result<()> {
    sqlx::query(
        "insert into catalog.sync_state (key, value) values ($1, jsonb_build_object('page', $2::int))
         on conflict (key) do update set value = excluded.value, updated_at = now()",
    )
    .bind(key)
    .bind(page as i32)
    .execute(db)
    .await?;
    Ok(())
}

/// Одна страница популярного каталога (50 тайтлов с деталями за один запрос).
pub async fn sync_popular_page(
    db: &PgPool,
    shiki: &Shikimori,
    cfg: &CatalogConfig,
) -> Result<usize> {
    let page = cursor(db, POPULAR_CURSOR).await?;
    let list = match shiki
        .animes(
            Class::Worker,
            WAIT,
            &AnimeQuery {
                order: Some("popularity"),
                page,
                limit: PAGE,
                censored: Some(true),
                ..AnimeQuery::default()
            },
        )
        .await
    {
        Ok(list) => list,
        Err(err) => {
            stop_on_network(&err, "catalog_popular");
            return Ok(0);
        }
    };
    let saved = save_all(db, shiki, &list).await?;
    let next = if list.is_empty() || page >= cfg.popular_max_pages {
        1
    } else {
        page + 1
    };
    set_cursor(db, POPULAR_CURSOR, next).await?;
    Ok(saved)
}

/// Детали для тайтлов без них (самые ранние первыми), одним запросом по `ids`. Тайтлы, которых Shikimori не вернул
/// (удалены или закрыты цензурой источника), скрываются, чтобы не спрашивать снова.
pub async fn sync_pending_details(
    db: &PgPool,
    shiki: &Shikimori,
    cfg: &CatalogConfig,
) -> Result<usize> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "select shikimori_id from catalog.titles
         where media_type = 'anime' and synced_at is null order by id limit $1",
    )
    .bind(cfg.details_per_run.min(PAGE as usize) as i64)
    .fetch_all(db)
    .await?;
    if ids.is_empty() {
        return Ok(0);
    }
    let list = match shiki
        .animes(
            Class::Worker,
            WAIT,
            &AnimeQuery {
                ids: ids.clone(),
                page: 1,
                limit: PAGE,
                // 18+ тоже нужен: тайтл сохраняется с is_adult и больше не запрашивается
                censored: Some(false),
                ..AnimeQuery::default()
            },
        )
        .await
    {
        Ok(list) => list,
        Err(err) => {
            stop_on_network(&err, "catalog_details");
            return Ok(0);
        }
    };
    let returned: std::collections::HashSet<i64> = list.iter().map(|a| a.id).collect();
    let saved = save_all(db, shiki, &list).await?;
    let missing: Vec<i64> = ids
        .into_iter()
        .filter(|id| !returned.contains(id))
        .collect();
    if !missing.is_empty() {
        sqlx::query(
            "update catalog.titles set is_hidden = true, synced_at = now()
             where media_type = 'anime' and shikimori_id = any($1) and synced_at is null",
        )
        .bind(&missing)
        .execute(db)
        .await?;
    }
    Ok(saved + missing.len())
}
