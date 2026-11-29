//! Состав франшизы тайтла (`GET /v1/catalog/source-franchise`): все сезоны, фильмы и спешлы, в порядке выхода.
//!
//! Как и живой поиск, ничего не пишет в БД: состав берётся у источника (сейчас у Shikimori: список участников франшизы, затем одним пакетным запросом
//! полные записи участников — нужны флаг 18+, названия и числа серий) и кешируется в Redis на срок из политики источника. Квота пользователя тратится
//! один раз на весь состав. Участники 18+ скрываются тем же осторожным правилом, что и в поиске; `total` считает только показываемых.

use std::time::Duration;

use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{
    MAX_PAGE_SIZE,
    source_search::{
        SearchStatus, SourceHit, cache_record, decorate, map_error, take_quota, user_language,
    },
};
use crate::{
    error::ApiError,
    services::providers::{
        Call, SourceTitle,
        config::{Attribution, ProviderSettings},
    },
    state::AppState,
};

pub const DEFAULT_PAGE_SIZE: i64 = 8;
/// Больше участников у франшизы не берём: пакет источника — до 50 записей.
const MAX_MEMBERS: usize = 50;
const FLIGHT_WAIT: Duration = Duration::from_secs(3);
const FLIGHT_LOCK_MS: u64 = 8_000;

#[derive(Debug, Serialize, ToSchema)]
pub struct FranchisePage {
    pub source: String,
    /// Итог: `ok`, `empty` (франшизы нет или все участники скрыты), `unavailable`, `rate_limited`.
    pub status: SearchStatus,
    pub retryable: bool,
    pub retry_after_secs: Option<u64>,
    /// Название франшизы: название для показа главного (самого «тяжёлого») участника.
    pub name: Option<String>,
    /// Сколько участников показывается всего (без скрытых 18+).
    pub total: i64,
    pub page: i64,
    pub has_more: bool,
    pub attribution: Option<Attribution>,
    /// Участники страницы в порядке выхода, в том же формате, что и результаты поиска.
    pub items: Vec<SourceHit>,
}

#[derive(Serialize, Deserialize)]
struct Cached {
    /// Полные записи участников в порядке выхода.
    items: Vec<SourceTitle>,
    /// Идентификатор главного участника (по весу у источника).
    main: Option<String>,
    /// Название франшизы, если источник его отдал (иначе название главного участника).
    #[serde(default)]
    name: Option<String>,
    /// Ключ франшизы у источника (uuid AniLiberty, id серии Annict) — для склейки франшиз каталога.
    #[serde(default)]
    key: Option<String>,
}

pub struct Request<'a> {
    pub source: &'a str,
    pub external_id: &'a str,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

fn problem_page(
    settings: &ProviderSettings,
    page: i64,
    status: SearchStatus,
    retryable: bool,
    retry_after: Option<u64>,
) -> FranchisePage {
    FranchisePage {
        source: settings.code.to_string(),
        status,
        retryable,
        retry_after_secs: retry_after,
        name: None,
        total: 0,
        page,
        has_more: false,
        attribution: settings.attribution.clone(),
        items: Vec::new(),
    }
}

fn key(prefix: &str, source: &str, ext: &str) -> String {
    format!("{prefix}srcfr:{source}:{ext}")
}

async fn read(state: &AppState, key: &str) -> Option<Cached> {
    let mut conn = state.redis.clone();
    let raw: Option<String> = conn.get(key).await.ok().flatten();
    raw.and_then(|r| serde_json::from_str(&r).ok())
}

pub async fn franchise(
    state: &AppState,
    user_id: i64,
    req: Request<'_>,
) -> Result<FranchisePage, ApiError> {
    let cfg = state.providers.config();
    let settings = cfg
        .searchable()
        .into_iter()
        .find(|s| s.code == req.source)
        .ok_or_else(|| ApiError::NotFound(format!("source {} is not available", req.source)))?;
    let provider = state
        .providers
        .get(settings.code)
        .filter(|p| p.capabilities().franchises)
        .ok_or_else(|| {
            ApiError::NotFound(format!("source {} does not provide franchises", req.source))
        })?;
    let ext = req.external_id.trim();
    if ext.is_empty() || ext.len() > 32 || !ext.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ApiError::invalid("external_id must be a number"));
    }
    let page = req.page.unwrap_or(1);
    let limit = req.limit.unwrap_or(DEFAULT_PAGE_SIZE);
    if !(1..=10).contains(&page) || !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(ApiError::invalid(format!(
            "page must be 1..10 and limit 1..{MAX_PAGE_SIZE}"
        )));
    }

    let ttl = settings.cache_ttl;
    let k = key(&state.config.rate.prefix, settings.code, ext);
    let mut found = if ttl.is_zero() {
        None
    } else {
        read(state, &k).await
    };
    if found.is_none() {
        if let Err(wait) = take_quota(state, user_id, cfg.search_quota_per_min).await {
            return Ok(problem_page(
                settings,
                page,
                SearchStatus::RateLimited,
                true,
                Some(wait),
            ));
        }
        // одинаковые одновременные запросы: один идёт в источник, остальные ждут кеш
        let lock_key = format!("{k}:lock");
        let mut conn = state.redis.clone();
        let locked = !ttl.is_zero()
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
            while found.is_none() && tokio::time::Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(120)).await;
                found = read(state, &k).await;
            }
        }
        if found.is_none() {
            let fetched = fetch(state, provider.as_ref(), ext).await;
            if locked {
                let _: Result<(), _> = conn.del::<_, ()>(&lock_key).await;
            }
            match fetched {
                Ok(c) => {
                    if !ttl.is_zero()
                        && let Ok(raw) = serde_json::to_string(&c)
                    {
                        let _: Result<(), _> =
                            conn.set_ex::<_, _, ()>(&k, raw, ttl.as_secs().max(1)).await;
                        for t in &c.items {
                            cache_record(state, settings, t).await;
                        }
                    }
                    found = Some(c);
                }
                Err(Fetch::Provider(err)) => {
                    tracing::warn!(source = settings.code, error = %err, "franchise lookup failed");
                    let (status, retryable, retry_after) = map_error(&err);
                    return Ok(problem_page(settings, page, status, retryable, retry_after));
                }
                Err(Fetch::Empty) => {
                    return Ok(problem_page(
                        settings,
                        page,
                        SearchStatus::Empty,
                        false,
                        None,
                    ));
                }
            }
        }
    }

    let Cached {
        items, main, name, ..
    } = found.expect("set above");
    let lang = user_language(&state.db, user_id).await;
    let hits = decorate(state, cfg, settings, user_id, &lang, items).await?;
    let name = name.or_else(|| {
        main.as_deref()
            .and_then(|m| hits.iter().find(|h| h.external_id == m))
            .or_else(|| hits.first())
            .map(|h| h.display_name.clone())
    });
    let total = hits.len() as i64;
    let start = ((page - 1) * limit) as usize;
    let slice: Vec<SourceHit> = hits.into_iter().skip(start).take(limit as usize).collect();
    let has_more = (start + slice.len()) as i64 > 0 && ((start + slice.len()) as i64) < total;
    Ok(FranchisePage {
        source: settings.code.to_string(),
        status: if total == 0 {
            SearchStatus::Empty
        } else {
            SearchStatus::Ok
        },
        retryable: false,
        retry_after_secs: None,
        name,
        total,
        page,
        has_more,
        attribution: settings.attribution.clone(),
        items: slice,
    })
}

enum Fetch {
    Provider(crate::services::providers::ProviderError),
    Empty,
}

async fn fetch(
    state: &AppState,
    provider: &dyn crate::services::providers::Provider,
    ext: &str,
) -> Result<Cached, Fetch> {
    use crate::services::providers::ProviderError;
    let fr = match provider.franchise(Call::api(), ext).await {
        Ok(f) => f,
        // у источника нет такого тайтла: франшизы нет, а не сбой источника
        Err(ProviderError::NotFound) => return Err(Fetch::Empty),
        Err(e) => return Err(Fetch::Provider(e)),
    };
    let main = fr
        .members
        .iter()
        .max_by_key(|m| m.weight)
        .map(|m| m.external_id.clone());
    let ids: Vec<String> = fr
        .members
        .iter()
        .take(MAX_MEMBERS)
        .map(|m| m.external_id.clone())
        .collect();
    if ids.is_empty() {
        return Err(Fetch::Empty);
    }
    // источник мог отдать полные записи сразу (AniLiberty): тогда второй запрос не нужен
    let mut items = if fr.records.is_empty() {
        provider
            .get_many(Call::api(), &ids)
            .await
            .map_err(Fetch::Provider)?
            .items
    } else {
        fr.records
    };
    // порядок выхода — как в составе франшизы
    items.sort_by_key(|t| {
        ids.iter()
            .position(|i| *i == t.external_id)
            .unwrap_or(usize::MAX)
    });
    super::source_search::verify_adult(state, &mut items).await;
    Ok(Cached {
        items,
        main,
        name: fr.name,
        key: fr.key,
    })
}

/// После добавления тайтла из источника, который не называет франшизу в результатах поиска (AniLiberty, Annict): состав франшизы у источника
/// сопоставляется с каталогом по идентификаторам (свои и перекрёстные), и добавленный тайтл вместе с уже известными каталогу участниками
/// привязывается к франшизе каталога. Франшизы, которым эти тайтлы уже принадлежат (например, по слагу Shikimori), сливаются в одну.
/// Каталог не пополняется: берутся только тайтлы, которые в нём уже есть. Это best effort: сбой источника или базы не отменяет добавление.
pub async fn link_known_members(state: &AppState, source: &str, external_id: &str, title_id: i64) {
    if let Err(err) = try_link_known_members(state, source, external_id, title_id).await {
        tracing::warn!(source, external_id, error = %err, "franchise linking skipped");
    }
}

async fn try_link_known_members(
    state: &AppState,
    source: &str,
    external_id: &str,
    title_id: i64,
) -> anyhow::Result<()> {
    let Some(cached) = load_cached(state, source, external_id).await? else {
        return Ok(());
    };
    let Some(franchise_key) = cached.key.as_deref() else {
        return Ok(());
    };
    // участники франшизы, которые каталог уже знает: по собственному и перекрёстным идентификаторам
    let mut providers: Vec<String> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for t in &cached.items {
        providers.push(t.provider.clone());
        ids.push(t.external_id.clone());
        for c in &t.cross_ids {
            providers.push(c.provider.clone());
            ids.push(c.id.clone());
        }
    }
    let mut known: Vec<i64> = sqlx::query_scalar(
        "select distinct title_id from catalog.title_external_ids
         where media_type = 'anime' and (provider, external_id) in (select * from unnest($1::text[], $2::text[]))",
    )
    .bind(&providers)
    .bind(&ids)
    .fetch_all(&state.db)
    .await?;
    if !known.contains(&title_id) {
        known.push(title_id);
    }
    let mut tx = state.db.begin().await?;
    super::franchise_link::link(&mut tx, source, franchise_key, &known).await?;
    tx.commit().await?;
    Ok(())
}

/// Состав франшизы тайтла у источника без франшиз в результатах поиска (AniLiberty, Annict, AniList, MAL): из кеша Redis, иначе запросом к источнику
/// (с записью в кеш; квота запросов пользователя не тратится, источник ограничивает сам шлюз). `None` — у источника нет франшиз или у тайтла её нет.
async fn load_cached(
    state: &AppState,
    source: &str,
    external_id: &str,
) -> anyhow::Result<Option<Cached>> {
    let cfg = state.providers.config();
    let Some(settings) = cfg.settings(source).filter(|s| s.enabled) else {
        return Ok(None);
    };
    let Some(provider) = state.providers.get(source) else {
        return Ok(None);
    };
    let caps = provider.capabilities();
    // у источников с ключом в поиске (Shikimori) состав не нужен: тайтл привязывается при приёме записи
    if !caps.franchises || caps.franchise_in_search {
        return Ok(None);
    }
    let k = key(&state.config.rate.prefix, source, external_id);
    if let Some(c) = read(state, &k).await {
        return Ok(Some(c));
    }
    match fetch(state, provider.as_ref(), external_id).await {
        Ok(c) => {
            if !settings.cache_ttl.is_zero()
                && let Ok(raw) = serde_json::to_string(&c)
            {
                let mut conn = state.redis.clone();
                let _: Result<(), _> = conn
                    .set_ex::<_, _, ()>(&k, raw, settings.cache_ttl.as_secs().max(1))
                    .await;
            }
            Ok(Some(c))
        }
        Err(Fetch::Empty) => Ok(None),
        Err(Fetch::Provider(e)) => Err(anyhow::anyhow!("{e}")),
    }
}

/// Ключ франшизы у источника и идентификаторы её участников у него (для склейки строк поиска в одну франшизу); `None` — состава нет или он недоступен.
pub(super) async fn composition(
    state: &AppState,
    source: &str,
    external_id: &str,
) -> Option<(String, Vec<String>)> {
    let c = load_cached(state, source, external_id)
        .await
        .ok()
        .flatten()?;
    let key = c.key?;
    Some((
        key,
        c.items
            .into_iter()
            .map(|t| t.external_id)
            .collect::<Vec<_>>(),
    ))
}
