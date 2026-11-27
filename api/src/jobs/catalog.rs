//! Синхронизация каталога с Shikimori (воркер).
//!
//! * [`sync_ongoing`] — онгоинги и анонсы: список целиком (время следующей серии, число вышедших), детали только у изменившихся;
//! * [`sync_popular_page`] — популярный каталог: одна страница (50 тайтлов) за прогон, курсор в `catalog.sync_state`;
//! * [`sync_pending_details`] — детали тайтлов, у которых их ещё нет (новые из списков и из поиска «по сети»).
//!
//! Всё идёт через общий лимитер ([`crate::services::shikimori::limiter`]) с классом `Worker`. Любой отказ сети (лимит, 429,
//! недоступность) останавливает прогон, не роняя воркер: следующий прогон продолжит. Запись идемпотентна (`ON CONFLICT DO UPDATE`).

use std::time::Duration;

use anyhow::Result;
use sqlx::PgPool;

use crate::services::{
    catalog::sync,
    shikimori::{Anime, Class, ListQuery, ShikiError, Shikimori},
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
    /// Не больше стольких запросов деталей за прогон каждой задачи.
    pub details_per_run: usize,
    /// Детали считаются устаревшими через столько часов (у онгоингов).
    pub stale_hours: i64,
}

impl Default for CatalogConfig {
    fn default() -> Self {
        Self {
            ongoing_max_pages: 10,
            anons_max_pages: 5,
            popular_max_pages: 200,
            details_per_run: 30,
            stale_hours: 24,
        }
    }
}

/// Нужно ли тянуть детали: новый, непроверенный, давно не обновлявшийся, изменивший статус/число серий или с просроченной «следующей серией».
#[derive(sqlx::FromRow)]
struct Existing {
    shikimori_id: i64,
    episodes_aired: i32,
    release_status: String,
    unsynced: bool,
    stale: bool,
    overdue: bool,
}

async fn existing(
    db: &PgPool,
    ids: &[i64],
    stale_hours: i64,
) -> Result<std::collections::HashMap<i64, Existing>> {
    let rows: Vec<Existing> = sqlx::query_as(
        "select shikimori_id, episodes_aired, release_status, synced_at is null as unsynced,
                coalesce(synced_at < now() - make_interval(hours => $2::int), true) as stale,
                coalesce(next_episode_at < now(), false) as overdue
         from catalog.titles where media_type = 'anime' and shikimori_id = any($1)",
    )
    .bind(ids)
    .bind(stale_hours as i32)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.shikimori_id, r)).collect())
}

fn needs_detail(prev: Option<&Existing>, a: &Anime, ongoing: bool) -> bool {
    match prev {
        None => true,
        Some(p) => {
            p.unsynced
                || p.release_status != a.status
                || i64::from(p.episodes_aired) != a.episodes_aired.unwrap_or(0)
                || (ongoing && (p.stale || p.overdue))
        }
    }
}

/// Результат попытки получить детали одного тайтла.
enum Detail {
    Saved,
    /// Тайтла нет на Shikimori: скрываем, чтобы не спрашивать снова.
    Gone,
}

async fn fetch_detail(
    db: &PgPool,
    shiki: &Shikimori,
    shikimori_id: i64,
) -> Result<Detail, ShikiError> {
    match shiki.anime(Class::Worker, WAIT, shikimori_id).await {
        Ok(anime) => {
            let cfg = shiki.config();
            match sync::map_detail(&anime, &cfg.base_url, cfg.hide_r_plus) {
                Ok(row) => {
                    sync::save_detail(db, &row)
                        .await
                        .map_err(|e| ShikiError::Unavailable(format!("save detail: {e}")))?;
                    Ok(Detail::Saved)
                }
                Err(err) => {
                    // Неразборчивый тайтл не должен вечно блокировать очередь: скрываем.
                    tracing::warn!(shikimori_id, error = %err, "cannot map anime detail, hiding title");
                    hide(db, shikimori_id).await;
                    Ok(Detail::Gone)
                }
            }
        }
        Err(ShikiError::NotFound) => {
            hide(db, shikimori_id).await;
            Ok(Detail::Gone)
        }
        Err(err) => Err(err),
    }
}

async fn hide(db: &PgPool, shikimori_id: i64) {
    let result = sqlx::query(
        "update catalog.titles set is_hidden = true, synced_at = now()
         where media_type = 'anime' and shikimori_id = $1",
    )
    .bind(shikimori_id)
    .execute(db)
    .await;
    if let Err(err) = result {
        tracing::warn!(shikimori_id, error = %err, "cannot hide title");
    }
}

/// Остановка прогона из-за сети — не ошибка воркера: логируем и выходим с тем, что успели.
fn stop_on_network(err: &ShikiError, what: &str) -> Result<()> {
    match err {
        ShikiError::Busy(_)
        | ShikiError::RateLimited(_)
        | ShikiError::Unavailable(_)
        | ShikiError::Forbidden => {
            tracing::warn!(error = %err, job = what, "shikimori is not available now, run stopped");
            Ok(())
        }
        ShikiError::NotFound => Ok(()),
    }
}

async fn save_list_page(db: &PgPool, shiki: &Shikimori, list: &[Anime]) -> Result<Vec<i64>> {
    let base = &shiki.config().base_url;
    let mut saved = Vec::with_capacity(list.len());
    for a in list {
        match sync::map_list(a, base) {
            Ok(row) => {
                sync::save_list(db, &row).await?;
                saved.push(a.id);
            }
            Err(err) => {
                tracing::warn!(shikimori_id = a.id, error = %err, "skipping broken list item")
            }
        }
    }
    Ok(saved)
}

/// Онгоинги и анонсы. Возвращает число обработанных тайтлов списка.
pub async fn sync_ongoing(db: &PgPool, shiki: &Shikimori, cfg: &CatalogConfig) -> Result<usize> {
    let mut processed = 0;
    let mut want_detail: Vec<(bool, i64)> = Vec::new(); // (непроверенный, id)
    for (status, max_pages) in [
        ("ongoing", cfg.ongoing_max_pages),
        ("anons", cfg.anons_max_pages),
    ] {
        for page in 1..=max_pages {
            let list = match shiki
                .list_animes(
                    Class::Worker,
                    WAIT,
                    &ListQuery {
                        status: Some(status),
                        order: Some("popularity"),
                        page,
                        limit: PAGE,
                        censored: Some(true),
                        ..ListQuery::default()
                    },
                )
                .await
            {
                Ok(list) => list,
                Err(err) => {
                    stop_on_network(&err, "catalog_ongoing")?;
                    return Ok(processed);
                }
            };
            if list.is_empty() {
                break;
            }
            let ids: Vec<i64> = list.iter().map(|a| a.id).collect();
            let prev = existing(db, &ids, cfg.stale_hours).await?;
            for a in &list {
                if needs_detail(prev.get(&a.id), a, status == "ongoing") {
                    want_detail.push((prev.get(&a.id).is_none_or(|p| p.unsynced), a.id));
                }
            }
            processed += save_list_page(db, shiki, &list).await?.len();
            if (list.len() as u32) < PAGE {
                break;
            }
        }
    }
    // Сначала непроверенные (без них тайтл невидим), потом обновления.
    want_detail.sort_by_key(|(unsynced, id)| (!unsynced, *id));
    for (_, id) in want_detail.into_iter().take(cfg.details_per_run) {
        if let Err(err) = fetch_detail(db, shiki, id).await {
            stop_on_network(&err, "catalog_ongoing")?;
            break;
        }
    }
    Ok(processed)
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

/// Одна страница популярного каталога. Страница считается пройденной, даже если часть деталей ещё не получена:
/// их доберёт [`sync_pending_details`]. Так обход не застревает на лимитере.
pub async fn sync_popular_page(
    db: &PgPool,
    shiki: &Shikimori,
    cfg: &CatalogConfig,
) -> Result<usize> {
    let page = cursor(db, POPULAR_CURSOR).await?;
    let list = match shiki
        .list_animes(
            Class::Worker,
            WAIT,
            &ListQuery {
                order: Some("popularity"),
                page,
                limit: PAGE,
                censored: Some(true),
                ..ListQuery::default()
            },
        )
        .await
    {
        Ok(list) => list,
        Err(err) => {
            stop_on_network(&err, "catalog_popular")?;
            return Ok(0);
        }
    };
    let n = save_list_page(db, shiki, &list).await?.len();
    let next = if list.is_empty() || page >= cfg.popular_max_pages {
        1
    } else {
        page + 1
    };
    set_cursor(db, POPULAR_CURSOR, next).await?;
    Ok(n)
}

/// Детали для тайтлов без них (самые ранние первыми).
pub async fn sync_pending_details(
    db: &PgPool,
    shiki: &Shikimori,
    cfg: &CatalogConfig,
) -> Result<usize> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "select shikimori_id from catalog.titles
         where media_type = 'anime' and synced_at is null order by id limit $1",
    )
    .bind(cfg.details_per_run as i64)
    .fetch_all(db)
    .await?;
    let mut done = 0;
    for id in ids {
        match fetch_detail(db, shiki, id).await {
            Ok(_) => done += 1,
            Err(err) => {
                stop_on_network(&err, "catalog_details")?;
                break;
            }
        }
    }
    Ok(done)
}
