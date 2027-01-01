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
            Call, Capabilities, MangaCatalog, MediaType, NameEntry, Page, Provider, ProviderError,
            ProvidersConfig, SourceTitle,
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
    let cached = if ttl.is_zero() {
        None
    } else {
        read_cache(state, &key).await
    };
    let (Cached { items, has_more }, cached_hit) = match cached {
        Some(found) => (found, true),
        None => {
            let ask = Ask {
                state,
                user_id,
                settings,
                provider: provider.as_ref(),
                manga,
                query: req.query,
                key: &key,
                page,
                limit,
            };
            match ask.run().await {
                Ok(found) => found,
                Err(Refusal {
                    status,
                    retryable,
                    wait,
                }) => return Ok(empty_page(settings, page, status, retryable, wait)),
            }
        }
    };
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

mod ask;
use ask::*;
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
