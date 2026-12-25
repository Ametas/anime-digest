//! Поиск для сайта и ботов (`GET /v1/catalog/source-search`; где искать, решает `entry`), живой поиск по источнику и список допущенных источников (`GET /v1/catalog/sources`).
//!
//! Запрос пользователя уходит в источник в реальном времени и **не пополняет каталог**: в Postgres ничего не пишется. Результаты
//! кешируются только в Redis (нормализованные записи, без сырых ответов) на срок из политики источника. Порядок обработки:
//! допуск источника → кеш → квота пользователя → объединение одинаковых запросов → источник. Сбой одного источника описывается в его
//! `status` и не затрагивает остальные. 18+ скрывается одним осторожным правилом (`merge::hidden_in_live_search`).

use super::{
    self as catalog, MAX_PAGE_SIZE, MAX_QUERY_CHARS, MIN_QUERY_CHARS, SearchItem,
    admission::{Need, admit},
    brief::MangaBrief,
    merge, personal, visibility,
};
use crate::{
    error::ApiError,
    services::{
        diary::Status,
        providers::{
            Call, Capabilities, MediaType, NameEntry, Page, ProviderError, ProvidersConfig,
            SourceTitle,
            config::{Attribution, ImagePolicy, PolicyStatus, ProviderSettings},
            names::display_name,
            text::normalize,
        },
    },
    state::AppState,
};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::time::Duration;
use utoipa::ToSchema;

/// Живой поиск в одном источнике.
async fn live(
    state: &AppState,
    user_id: i64,
    source: &str,
    req: &Request<'_>,
) -> Result<SourceSearchPage, ApiError> {
    let cfg = state.providers.config();
    if source == "all" {
        return Err(ApiError::invalid(
            "source=all is reserved and not available yet",
        ));
    }
    // Допуск: недопущенный, выключенный и неизвестный источники неотличимы — их нет.
    let (settings, provider) = admit(state, cfg, source, Need::Search)?;
    let manga = provider.manga().filter(|_| req.media == MediaType::Manga);
    if manga.is_none() && req.media == MediaType::Manga {
        return Err(ApiError::NotFound(format!("{source} has no manga")));
    }

    let norm = normalize(req.query);
    let chars = norm.chars().count();
    if !(MIN_QUERY_CHARS..=MAX_QUERY_CHARS).contains(&chars) {
        return Err(ApiError::invalid(format!(
            "query must be {MIN_QUERY_CHARS}..{MAX_QUERY_CHARS} characters"
        )));
    }
    let (page, limit) = req.window()?;

    let ttl = settings.cache_ttl;
    let key = cache_key(
        &state.config.rate.prefix,
        req.media,
        settings.code,
        &norm,
        page,
        limit,
    );
    let mut cached_hit = false;
    let mut found: Option<Cached> = None;
    if !ttl.is_zero() {
        found = read_cache(state, &key).await;
        cached_hit = found.is_some();
    }

    if found.is_none() {
        // квота: только промахи кеша бьют в чужой API
        if let Err(wait) = take_quota(state, user_id, Quota::Search).await {
            return Ok(empty_page(
                settings,
                page,
                SearchStatus::RateLimited,
                true,
                Some(wait),
            ));
        }
        // одинаковые одновременные запросы: один идёт в источник, остальные ждут его результат из кеша
        let lock_key = format!("{key}:lock");
        let mut conn = state.redis.clone();
        let locked: bool = !ttl.is_zero()
            && redis::cmd("SET")
                .arg(&lock_key)
                .arg(1)
                .arg("NX")
                .arg("PX")
                .arg(FLIGHT_LOCK_MS)
                .query_async::<Option<String>>(&mut conn)
                .await
                .ok()
                .flatten()
                .is_some();
        if !ttl.is_zero() && !locked {
            let deadline = tokio::time::Instant::now() + FLIGHT_WAIT;
            while tokio::time::Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(120)).await;
                if let Some(c) = read_cache(state, &key).await {
                    found = Some(c);
                    cached_hit = true;
                    break;
                }
            }
        }
        if found.is_none() {
            // Источник, который ищет только по японскому названию (Annict), получает его от другого источника (перекрёстный поиск)
            let provider_query = if provider.capabilities().search_japanese_only {
                japanese_query(state, user_id, settings.code, req.query).await
            } else {
                req.query.to_string()
            };
            let (nth, size) = (page as u32, limit as u32);
            let fetched = match manga {
                Some(m) => {
                    m.search_manga(Call::api(), &provider_query, nth, size)
                        .await
                }
                None => {
                    provider
                        .search_page(Call::api(), &provider_query, nth, size)
                        .await
                }
            };
            if locked {
                let _: Result<(), _> = conn.del::<_, ()>(&lock_key).await;
            }
            match fetched {
                Ok(Page {
                    mut items,
                    has_more,
                    bad,
                }) => {
                    let checked = manga.is_some() || verify_adult(state, &mut items).await;
                    if !bad.is_empty() {
                        // Запись, которую не удалось разобрать, пропускаем; в карантин живой поиск не пишет (каталог не пополняется).
                        tracing::warn!(
                            source = settings.code,
                            bad = bad.len(),
                            "live search: records skipped (cannot parse)"
                        );
                    }
                    let c = Cached { items, has_more };
                    if !ttl.is_zero()
                        && let Ok(raw) = serde_json::to_string(&c)
                    {
                        let mut conn = state.redis.clone();
                        let _: Result<(), _> = conn
                            .set_ex::<_, _, ()>(
                                &key,
                                raw,
                                lifetime(settings, checked).as_secs().max(1),
                            )
                            .await;
                        // каждая запись отдельно: карточка и добавление не ходят в источник, пока кеш жив
                        for t in &c.items {
                            cache_record(state, settings, t, checked).await;
                        }
                    }
                    found = Some(c);
                }
                Err(err) => {
                    tracing::warn!(source = settings.code, error = %err, "live search failed");
                    let (status, retryable, retry_after) = map_error(&err);
                    return Ok(empty_page(settings, page, status, retryable, retry_after));
                }
            }
        }
    }

    let Cached { items, has_more } = found.expect("set above");
    let lang = user_language(&state.db, user_id).await;
    let mut hits = decorate(state, cfg, settings, user_id, &lang, req.media, items).await?;
    if req.group_franchises && manga.is_none() {
        let c = provider.capabilities();
        if c.franchises && !c.franchise_in_search {
            resolve_lookup_groups(state, settings.code, &mut hits).await;
        }
    }
    let status = if hits.is_empty() {
        SearchStatus::Empty
    } else {
        SearchStatus::Ok
    };
    Ok(SourceSearchPage {
        source: settings.code.to_string(),
        status,
        retryable: false,
        retry_after_secs: None,
        page,
        has_more: has_more && page < MAX_PAGE,
        cached: cached_hit,
        attribution: settings.attribution.clone(),
        franchises: group_by_franchise(&hits, {
            let c = provider.capabilities();
            c.franchises && !c.franchise_in_search
        }),
        items: hits,
    })
}

mod entry;
pub use entry::*;
mod types;
#[allow(unused_imports)]
pub use types::*;
mod sources;
#[allow(unused_imports)]
pub use sources::*;
mod cache;
#[allow(unused_imports)]
pub use cache::*;
mod japanese;
#[allow(unused_imports)]
pub use japanese::*;
mod decorate;
#[allow(unused_imports)]
pub use decorate::*;
mod record;
#[allow(unused_imports)]
pub use record::*;
