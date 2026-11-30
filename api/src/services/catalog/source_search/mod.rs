//! Живой поиск по выбранному источнику (`GET /v1/catalog/source-search`) и список допущенных источников (`GET /v1/catalog/sources`).
//!
//! Запрос пользователя уходит в источник в реальном времени и **не пополняет каталог**: в Postgres ничего не пишется. Результаты
//! кешируются только в Redis (нормализованные записи, без сырых ответов) на срок из политики источника. Порядок обработки:
//! допуск источника → кеш → квота пользователя → объединение одинаковых запросов → источник. Сбой одного источника описывается в его
//! `status` и не затрагивает остальные. 18+ скрывается одним осторожным правилом (`merge::hidden_in_live_search`).

use std::time::Duration;

use redis::AsyncCommands;

use serde::{Deserialize, Serialize};

use sha2::{Digest, Sha256};

use sqlx::PgPool;

use utoipa::ToSchema;

use super::{
    MAX_PAGE_SIZE, MAX_QUERY_CHARS, MIN_QUERY_CHARS,
    admission::{Need, admit},
    merge, visibility,
};

use crate::{
    error::ApiError,
    services::{
        diary::Status,
        providers::{
            Call, Capabilities, NameEntry, Page, ProviderError, ProvidersConfig, SourceTitle,
            config::{Attribution, ImagePolicy, PolicyStatus, ProviderSettings},
            names::display_name,
            text::normalize,
        },
    },
    state::AppState,
};

pub async fn search(
    state: &AppState,
    user_id: i64,
    req: Request<'_>,
) -> Result<SourceSearchPage, ApiError> {
    let cfg = state.providers.config();
    if req.source == "all" {
        return Err(ApiError::invalid(
            "source=all is reserved and not available yet",
        ));
    }
    // Допуск: недопущенный, выключенный и неизвестный источники неотличимы — их нет.
    let (settings, provider) = admit(state, cfg, req.source, Need::Search)?;

    let norm = normalize(req.query);
    let chars = norm.chars().count();
    if !(MIN_QUERY_CHARS..=MAX_QUERY_CHARS).contains(&chars) {
        return Err(ApiError::invalid(format!(
            "query must be {MIN_QUERY_CHARS}..{MAX_QUERY_CHARS} characters"
        )));
    }
    let page = req.page.unwrap_or(1);
    let limit = req.limit.unwrap_or(DEFAULT_PAGE_SIZE);
    if !(1..=MAX_PAGE).contains(&page) || !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(ApiError::invalid(format!(
            "page must be 1..{MAX_PAGE} and limit 1..{MAX_PAGE_SIZE}"
        )));
    }

    let ttl = settings.cache_ttl;
    let key = cache_key(&state.config.rate.prefix, settings.code, &norm, page, limit);
    let mut cached_hit = false;
    let mut found: Option<Cached> = None;
    if !ttl.is_zero() {
        found = read_cache(state, &key).await;
        cached_hit = found.is_some();
    }

    if found.is_none() {
        // квота: только промахи кеша бьют в чужой API
        if let Err(wait) = take_quota(state, user_id, cfg.search_quota_per_min).await {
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
            let fetched = provider
                .search_page(Call::api(), &provider_query, page as u32, limit as u32)
                .await;
            if locked {
                let _: Result<(), _> = conn.del::<_, ()>(&lock_key).await;
            }
            match fetched {
                Ok(Page {
                    mut items,
                    has_more,
                    bad,
                }) => {
                    verify_adult(state, &mut items).await;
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
                            .set_ex::<_, _, ()>(&key, raw, ttl.as_secs().max(1))
                            .await;
                        // каждая запись отдельно: карточка и добавление не ходят в источник, пока кеш жив
                        for t in &c.items {
                            cache_record(state, settings, t).await;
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
    let mut hits = decorate(state, cfg, settings, user_id, &lang, items).await?;
    if req.group_franchises {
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
        has_more,
        cached: cached_hit,
        attribution: settings.attribution.clone(),
        franchises: group_by_franchise(&hits, {
            let c = provider.capabilities();
            c.franchises && !c.franchise_in_search
        }),
        items: hits,
    })
}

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
