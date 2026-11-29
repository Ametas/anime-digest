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

use super::{MAX_PAGE_SIZE, MAX_QUERY_CHARS, MIN_QUERY_CHARS, merge};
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

/// Размер страницы живого поиска по умолчанию.
pub const DEFAULT_PAGE_SIZE: i64 = 8;
/// Глубже этой страницы не листаем: дальше только нагрузка на чужой API.
pub const MAX_PAGE: i64 = 10;
/// Сколько ждём результат параллельного такого же запроса, прежде чем спросить источник самим.
const FLIGHT_WAIT: Duration = Duration::from_secs(3);
const FLIGHT_LOCK_MS: u64 = 8_000;

pub(super) fn official_name(code: &str) -> &'static str {
    match code {
        "shikimori" => "Shikimori",
        "anilist" => "AniList",
        "mal" => "MyAnimeList",
        "anilibria" => "AniLiberty",
        "annict" => "Annict",
        _ => "",
    }
}

// ---------- список источников ----------

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceInfo {
    /// Код источника для `source` в запросах: `shikimori`, `anilist`, `mal`, `anilibria`.
    pub code: String,
    /// Официальное название источника (данные, а не оформление).
    pub name: String,
    /// Статус допуска из политики: `confirmed` или `owner_accepted` (остальные не попадают в список).
    pub policy: PolicyStatus,
    pub capabilities: Capabilities,
    /// Обязательная атрибуция из условий источника; оформление — на слое отображения.
    pub attribution: Option<Attribution>,
    /// Отдаётся ли адрес изображения (`false` — слой отображения изображения не получает).
    pub images: bool,
    /// Можно ли сохранять тайтл из этого источника при добавлении в дневник.
    pub store_on_add: bool,
    /// Размер страницы по умолчанию.
    pub page_size: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceList {
    /// Источники, доступные пользователю для поиска, в порядке приоритета. Пусто — живого поиска нет (остаётся поиск по каталогу).
    pub sources: Vec<SourceInfo>,
    /// Источник по умолчанию (`null`, если список пуст).
    pub default_source: Option<String>,
}

pub fn sources(state: &AppState) -> SourceList {
    let cfg = state.providers.config();
    let sources: Vec<SourceInfo> = cfg
        .searchable()
        .into_iter()
        .filter_map(|s| {
            let p = state.providers.get(s.code)?;
            let capabilities = p.capabilities();
            capabilities.search.then(|| SourceInfo {
                code: s.code.to_string(),
                name: official_name(s.code).to_string(),
                policy: s.status,
                capabilities,
                attribution: s.attribution.clone(),
                images: s.images == ImagePolicy::Hotlink,
                store_on_add: s.store_on_add,
                page_size: DEFAULT_PAGE_SIZE,
            })
        })
        .collect();
    let default_source = cfg
        .default_search()
        .filter(|d| sources.iter().any(|s| s.code == d.code))
        .map(|d| d.code.to_string())
        .or_else(|| sources.first().map(|s| s.code.clone()));
    SourceList {
        sources,
        default_source,
    }
}

// ---------- результат ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SearchStatus {
    /// Есть результаты.
    Ok,
    /// Источник ответил, результатов нет (или все скрыты правилом 18+).
    Empty,
    /// Источник сейчас недоступен (сеть, выключатель, ошибка ответа).
    Unavailable,
    /// Лимит: общий лимитер источника, пауза после 429 или квота пользователя.
    RateLimited,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HitName {
    pub name: String,
    /// Код языка (`ru`, `en`, `ja`), если источник его указал.
    pub lang: Option<String>,
    /// `main` — основное на языке источника, `orig` — оригинальное (ромадзи), `synonym`.
    pub kind: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceHit {
    pub source: String,
    /// Идентификатор тайтла у источника.
    pub external_id: String,
    /// Название для показа: язык профиля → ромадзи → оригинал → любое (выбор сделан на сервере).
    pub display_name: String,
    pub names: Vec<HitName>,
    pub kind: Option<String>,
    pub year: Option<i32>,
    pub episodes_total: Option<i32>,
    /// Возрастной признак источника как есть (`pg_13`, `R16_PLUS`, ...); 18+ в результатах не бывает.
    pub age_rating: Option<String>,
    /// Адрес изображения источника, только если политика разрешает показ (`images`).
    pub image_url: Option<String>,
    /// Тайтл уже есть в каталоге (определено по идентификаторам: своему и перекрёстным), иначе `null`.
    pub title_id: Option<i64>,
    /// Статус записи пользователя по этому тайтлу (по идентификаторам, не по названию).
    pub in_diary: Option<Status>,
    /// Можно ли добавить результат в дневник. Известно заранее, чтобы слой отображения не предлагал невозможное.
    pub can_add: bool,
    /// Причина отказа при `can_add = false`: `store_on_add_disabled` или `no_creatable_id`.
    pub can_add_reason: Option<String>,
    /// Есть ли смысл предлагать подписку на выход русской озвучки: функция включена, источник расписания озвучки допущен и у тайтла он есть.
    pub dub_subscription_available: bool,
    /// Франшиза, к которой источник относит тайтл (`<источник>:<ключ>`); `null`, если источник франшизы не сообщил.
    /// Тайтлы с одинаковым ключом — одна франшиза.
    pub group_key: Option<String>,
    /// Побочная история: спешл, ONA/OVA, пересказ, спин-офф, клип или саундтрек вне основной цепочки продолжений. Заполняется только в составе
    /// франшизы (`source-franchise`); в результатах поиска всегда `false`.
    pub side_story: bool,
}

/// Результаты страницы, сгруппированные по франшизам: для режима «по франшизам». Группа — тайтлы страницы с одним `group_key`;
/// тайтл без франшизы — группа из одного тайтла (`group_key = null`). Порядок — по первому появлению на странице.
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseGroup {
    pub group_key: Option<String>,
    /// Название группы: название для показа первого (самого подходящего) тайтла группы.
    pub name: String,
    /// Сколько тайтлов страницы вошло в группу.
    pub titles: i64,
    /// Сколько из них уже в дневнике.
    pub in_diary: i64,
    /// Источник и идентификатор тайтла, по которому открывать франшизу (`GET /v1/catalog/source-franchise`).
    pub source: String,
    pub external_id: String,
    /// id тайтла в каталоге, если он там уже есть.
    pub title_id: Option<i64>,
    /// Принадлежность к франшизе неизвестна, пока не запросишь состав: источник не кладёт ключ франшизы в результаты поиска (AniLiberty),
    /// но состав по этому тайтлу отдаёт. Для источников с ключом в поиске (Shikimori) `false`: нет `group_key` — франшизы нет.
    pub lookup: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceSearchPage {
    pub source: String,
    pub status: SearchStatus,
    /// Стоит ли повторить запрос позже.
    pub retryable: bool,
    /// Через сколько секунд повторять (`null`, если неизвестно).
    pub retry_after_secs: Option<u64>,
    pub page: i64,
    pub has_more: bool,
    /// Ответ взят из кеша (источник не запрашивался).
    pub cached: bool,
    pub attribution: Option<Attribution>,
    pub items: Vec<SourceHit>,
    /// Те же результаты, сгруппированные по франшизам (для режима «по франшизам»).
    pub franchises: Vec<FranchiseGroup>,
}

pub(super) fn group_by_franchise(items: &[SourceHit], lookup: bool) -> Vec<FranchiseGroup> {
    let mut groups: Vec<FranchiseGroup> = Vec::new();
    // лучший по виду участник каждой группы (по нему называется группа и открывается франшиза): ТВ-сериал раньше спешла, клипа и саундтрека
    let mut best: Vec<u8> = Vec::new();
    for h in items {
        let rank = crate::services::diary::groups::primary_rank(h.kind.as_deref());
        let pos = h
            .group_key
            .as_ref()
            .and_then(|k| groups.iter().position(|g| g.group_key.as_ref() == Some(k)));
        match pos {
            Some(i) => {
                let g = &mut groups[i];
                g.titles += 1;
                g.in_diary += i64::from(h.in_diary.is_some());
                if rank < best[i] {
                    best[i] = rank;
                    g.name = h.display_name.clone();
                    g.external_id = h.external_id.clone();
                    g.title_id = h.title_id;
                }
            }
            None => {
                best.push(rank);
                groups.push(FranchiseGroup {
                    group_key: h.group_key.clone(),
                    name: h.display_name.clone(),
                    titles: 1,
                    in_diary: i64::from(h.in_diary.is_some()),
                    source: h.source.clone(),
                    external_id: h.external_id.clone(),
                    title_id: h.title_id,
                    lookup: lookup && h.group_key.is_none(),
                })
            }
        }
    }
    groups
}

fn empty_page(
    settings: &ProviderSettings,
    page: i64,
    status: SearchStatus,
    retryable: bool,
    retry_after: Option<u64>,
) -> SourceSearchPage {
    SourceSearchPage {
        source: settings.code.to_string(),
        status,
        retryable,
        retry_after_secs: retry_after,
        page,
        has_more: false,
        cached: false,
        attribution: settings.attribution.clone(),
        items: Vec::new(),
        franchises: Vec::new(),
    }
}

// ---------- кеш, квота, объединение запросов ----------

#[derive(Serialize, Deserialize)]
struct Cached {
    items: Vec<SourceTitle>,
    has_more: bool,
}

fn cache_key(prefix: &str, source: &str, norm: &str, page: i64, limit: i64) -> String {
    let digest = Sha256::digest(norm.as_bytes());
    let hash: String = digest.iter().take(12).map(|b| format!("{b:02x}")).collect();
    format!("{prefix}srcsearch:{source}:{limit}:{page}:{hash}")
}

async fn read_cache(state: &AppState, key: &str) -> Option<Cached> {
    let mut conn = state.redis.clone();
    let raw: Option<String> = conn.get(key).await.ok().flatten();
    raw.and_then(|r| serde_json::from_str(&r).ok())
}

/// Квота живых запросов пользователя в минуту: атомарный счётчик с окном. `Err(секунды)` — квота исчерпана.
pub(super) async fn take_quota(state: &AppState, user_id: i64, limit: u32) -> Result<(), u64> {
    const SCRIPT: &str = "local n = redis.call('INCR', KEYS[1])
        if n == 1 then redis.call('EXPIRE', KEYS[1], tonumber(ARGV[1])) end
        return {n, redis.call('TTL', KEYS[1])}";
    let key = format!("{}srcquota:{user_id}", state.config.rate.prefix);
    let mut conn = state.redis.clone();
    let res: Result<(i64, i64), _> = redis::Script::new(SCRIPT)
        .key(&key)
        .arg(60)
        .invoke_async(&mut conn)
        .await;
    match res {
        Ok((n, ttl)) if n > i64::from(limit) => Err(ttl.max(1) as u64),
        // Redis недоступен: квота не должна ронять поиск, лимитер источника всё равно защищает чужой API.
        _ => Ok(()),
    }
}

pub(super) fn map_error(err: &ProviderError) -> (SearchStatus, bool, Option<u64>) {
    match err {
        ProviderError::RateLimited(d) => {
            (SearchStatus::RateLimited, true, Some(d.as_secs().max(1)))
        }
        ProviderError::Busy(_) => (SearchStatus::RateLimited, true, Some(2)),
        ProviderError::BreakerOpen(d) => {
            (SearchStatus::Unavailable, true, Some(d.as_secs().max(1)))
        }
        ProviderError::Unavailable(_) => (SearchStatus::Unavailable, true, None),
        ProviderError::BadResponse(_)
        | ProviderError::NotFound
        | ProviderError::Forbidden
        | ProviderError::Unsupported(_) => (SearchStatus::Unavailable, false, None),
    }
}

// ---------- перекрёстный поиск по японскому названию ----------

/// Источник, у которого берётся японское название для источников, ищущих только по нему. Shikimori понимает русский, английский и ромадзи
/// и отдаёт японское написание в записи.
const RESOLVER: &str = "shikimori";
/// Сколько первых результатов резолвера просматривается в поисках японского названия.
const RESOLVE_TOP: usize = 3;

/// Есть ли в строке японские символы (хирагана, катакана, иероглифы): такой запрос источник с японским поиском понимает как есть.
pub fn looks_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c,
            '\u{3040}'..='\u{30ff}' // хирагана и катакана
            | '\u{31f0}'..='\u{31ff}' // расширение катаканы
            | '\u{3400}'..='\u{4dbf}' // иероглифы, расширение A
            | '\u{4e00}'..='\u{9fff}' // иероглифы
            | '\u{ff66}'..='\u{ff9f}' // полуширинная катакана
        )
    })
}

/// Японское написание для запроса к `source`, если сам запрос не японский: ищем у резолвера, из его первых результатов берём **самое короткое** японское
/// название (у продолжений оно длиннее названия первого сезона и начинается с него, а источник ищет по вхождению: короткое находит все сезоны).
/// Нет резолвера (не допущен политикой или это сам источник), он недоступен, ничего не нашёл или японского названия нет — запрос остаётся прежним.
/// Резолвер идёт обычным путём поиска: кеш, квота пользователя, объединение одинаковых запросов, скрытие 18+.
async fn japanese_query(state: &AppState, user_id: i64, source: &str, query: &str) -> String {
    if source == RESOLVER || looks_japanese(query) {
        return query.to_string();
    }
    let cfg = state.providers.config();
    if !cfg.searchable().iter().any(|s| s.code == RESOLVER) {
        return query.to_string();
    }
    // рекурсия через search: Box::pin разрывает бесконечный тип будущего
    let found = Box::pin(search(
        state,
        user_id,
        Request {
            source: RESOLVER,
            query,
            page: Some(1),
            limit: Some(RESOLVE_TOP as i64),
            group_franchises: false,
        },
    ))
    .await;
    let Ok(page) = found else {
        return query.to_string();
    };
    if page.status != SearchStatus::Ok {
        return query.to_string();
    }
    let best = page
        .items
        .iter()
        .take(RESOLVE_TOP)
        .flat_map(|h| h.names.iter())
        .map(|n| n.name.trim())
        .filter(|n| !n.is_empty() && looks_japanese(n))
        .min_by_key(|n| n.chars().count());
    match best {
        Some(ja) => {
            tracing::debug!(
                source,
                resolved = ja,
                "cross search: japanese title from {RESOLVER}"
            );
            ja.to_string()
        }
        None => query.to_string(),
    }
}

// ---------- поиск ----------

pub struct Request<'a> {
    pub source: &'a str,
    pub query: &'a str,
    pub page: Option<i64>,
    pub limit: Option<i64>,
    /// Режим «по франшизам»: у источника, не называющего франшизу в результатах поиска, строки одной франшизы склеиваются, узнав её состав
    /// (не больше [`RESOLVE_LOOKUPS`] запросов состава на страницу, кеш Redis).
    pub group_franchises: bool,
}

/// Сколько составов франшиз узнаётся на странице результатов в режиме «по франшизам»: оставшиеся строки остаются отдельными (открывают состав по нажатию).
const RESOLVE_LOOKUPS: usize = 4;

/// Склеивает результаты одной франшизы у источников без ключа франшизы в поиске: для первого неразобранного результата узнаётся состав его франшизы,
/// результаты, входящие в него, получают общий `group_key` (`<источник>:<ключ франшизы>`). Так два сезона в выдаче AniLiberty становятся одной строкой «по франшизам».
async fn resolve_lookup_groups(state: &AppState, source: &str, hits: &mut [SourceHit]) {
    let mut lookups = 0;
    for i in 0..hits.len() {
        if hits[i].group_key.is_some() {
            continue;
        }
        if lookups >= RESOLVE_LOOKUPS {
            break;
        }
        lookups += 1;
        let Some((key, ids)) =
            super::franchise::composition(state, source, &hits[i].external_id).await
        else {
            continue;
        };
        let group_key = format!("{source}:{key}");
        for h in hits.iter_mut() {
            if h.group_key.is_none() && ids.contains(&h.external_id) {
                h.group_key = Some(group_key.clone());
            }
        }
    }
}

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
    let settings = cfg
        .searchable()
        .into_iter()
        .find(|s| s.code == req.source)
        .ok_or_else(|| ApiError::NotFound(format!("source {} is not available", req.source)))?;
    let provider = state
        .providers
        .get(settings.code)
        .filter(|p| p.capabilities().search)
        .ok_or_else(|| ApiError::NotFound(format!("source {} is not available", req.source)))?;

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

pub(super) async fn user_language(db: &PgPool, user_id: i64) -> String {
    sqlx::query_scalar::<_, String>("select language from hub.users where id = $1")
        .bind(user_id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Собственный и перекрёстные идентификаторы записи: пары (источник, id) для сопоставления с каталогом.
fn identity_pairs(t: &SourceTitle) -> Vec<(String, String)> {
    let mut pairs = vec![(t.provider.clone(), t.external_id.clone())];
    for c in &t.cross_ids {
        let p = (c.provider.clone(), c.id.clone());
        if !pairs.contains(&p) {
            pairs.push(p);
        }
    }
    pairs
}

#[derive(sqlx::FromRow)]
struct Mapped {
    provider: String,
    external_id: String,
    title_id: i64,
    is_adult: bool,
    is_hidden: bool,
    verified: bool,
    has_dub: bool,
    status: Option<Status>,
}

/// Результаты → единый формат: скрытие 18+, сопоставление с каталогом и дневником, `can_add`, название для показа.
pub(super) async fn decorate(
    state: &AppState,
    cfg: &ProvidersConfig,
    settings: &ProviderSettings,
    user_id: i64,
    lang: &str,
    items: Vec<SourceTitle>,
) -> Result<Vec<SourceHit>, ApiError> {
    let items: Vec<SourceTitle> = items
        .into_iter()
        .filter(|t| !t.names.is_empty() && !merge::hidden_in_live_search(t, cfg))
        .collect();
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let pairs: Vec<(String, String)> = items.iter().flat_map(identity_pairs).collect();
    let (providers, ids): (Vec<String>, Vec<String>) = pairs.into_iter().unzip();
    let mapped: Vec<Mapped> = sqlx::query_as(
        "select e.provider, e.external_id, e.title_id, t.is_adult, t.is_hidden, (t.synced_at is not null) as verified,
                exists (select 1 from catalog.title_external_ids a where a.title_id = e.title_id and a.provider = 'anilibria') as has_dub,
                d.status
         from catalog.title_external_ids e
         join catalog.titles t on t.id = e.title_id
         left join diary.entries d on d.user_id = $3 and d.title_id = e.title_id
         where e.media_type = 'anime'
           and (e.provider, e.external_id) in (select * from unnest($1::text[], $2::text[]))",
    )
    .bind(&providers)
    .bind(&ids)
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;

    let mut out = Vec::with_capacity(items.len());
    for t in items {
        let pairs = identity_pairs(&t);
        // свой идентификатор важнее перекрёстного; порядок пар уже такой
        let found = pairs.iter().find_map(|(p, id)| {
            mapped
                .iter()
                .find(|m| &m.provider == p && &m.external_id == id)
        });
        // тайтл каталога 18+ или скрыт: в результатах его нет
        if found.is_some_and(|m| m.is_adult || m.is_hidden) {
            continue;
        }
        let known = found.filter(|m| m.verified);
        let (can_add, reason) = can_add(state, settings, &t, known.is_some());
        let names: Vec<HitName> = t
            .names
            .iter()
            .map(|n: &NameEntry| HitName {
                name: n.name.clone(),
                lang: n.lang.clone(),
                kind: n.kind.as_str().to_string(),
            })
            .collect();
        let shown = display_name(&t.names, lang).unwrap_or_default().to_string();
        out.push(SourceHit {
            source: t.provider.clone(),
            external_id: t.external_id.clone(),
            display_name: shown,
            names,
            kind: t.kind.clone(),
            year: t.aired_on.map(|d| chrono::Datelike::year(&d)).or(t.year),
            episodes_total: t.episodes_total,
            age_rating: t.age_rating.clone(),
            image_url: (settings.images == ImagePolicy::Hotlink)
                .then(|| t.poster_url.clone())
                .flatten(),
            title_id: found.map(|m| m.title_id).filter(|_| known.is_some()),
            in_diary: found.and_then(|m| m.status),
            can_add,
            can_add_reason: reason.map(str::to_string),
            dub_subscription_available: dub_available(
                cfg,
                &t.provider,
                known.is_some_and(|m| m.has_dub),
            ),
            group_key: t.franchise.as_ref().map(|f| format!("{}:{f}", t.provider)),
            side_story: false,
        });
    }
    Ok(out)
}

/// Можно ли добавить результат в дневник и если нет — почему. Тайтл, который уже есть в каталоге, добавляется всегда.
pub(super) fn can_add(
    state: &AppState,
    settings: &ProviderSettings,
    t: &SourceTitle,
    in_catalog: bool,
) -> (bool, Option<&'static str>) {
    if in_catalog {
        return (true, None);
    }
    if !settings.store_on_add {
        return (false, Some("store_on_add_disabled"));
    }
    if settings.can_create_titles {
        return (true, None);
    }
    // источник сам тайтлы не создаёт: нужен перекрёстный идентификатор у источника, которому можно и который доступен
    let cfg = state.providers.config();
    let resolvable = creation_candidates(t).iter().any(|(provider, _)| {
        cfg.settings(provider)
            .is_some_and(|s| s.enabled && s.can_create_titles && s.store_on_add)
            && state.providers.get(provider).is_some()
    });
    if resolvable {
        (true, None)
    } else {
        (false, Some("no_creatable_id"))
    }
}

/// Подписка на озвучку предлагается, только если функция включена, источник расписания озвучки (AniLiberty) допущен и он знает этот тайтл.
fn dub_available(cfg: &ProvidersConfig, source: &str, mapped_has_dub: bool) -> bool {
    cfg.dub_subscriptions
        && cfg.settings("anilibria").is_some_and(|s| s.enabled)
        && (source == "anilibria" || mapped_has_dub)
}

// ---------- записи источника по одной: карточка и добавление ----------

fn record_key(prefix: &str, source: &str, external_id: &str) -> String {
    format!("{prefix}srcrec:{source}:{external_id}")
}

pub(super) async fn cache_record(state: &AppState, settings: &ProviderSettings, t: &SourceTitle) {
    if settings.cache_ttl.is_zero() {
        return;
    }
    if let Ok(raw) = serde_json::to_string(t) {
        let mut conn = state.redis.clone();
        let key = record_key(&state.config.rate.prefix, settings.code, &t.external_id);
        let _: Result<(), _> = conn
            .set_ex::<_, _, ()>(&key, raw, settings.cache_ttl.as_secs().max(1))
            .await;
    }
}

fn provider_error(err: &ProviderError) -> ApiError {
    match err {
        ProviderError::NotFound => ApiError::NotFound("title not found at the source".into()),
        ProviderError::RateLimited(d) => ApiError::RateLimited {
            retry_after_secs: d.as_secs().max(1),
        },
        ProviderError::Busy(_) => ApiError::RateLimited {
            retry_after_secs: 2,
        },
        other => ApiError::SourceUnavailable(format!("source is unavailable: {}", short(other))),
    }
}

fn short(err: &ProviderError) -> &'static str {
    match err {
        ProviderError::BreakerOpen(_) => "temporarily switched off after repeated failures",
        ProviderError::Unavailable(_) => "no valid response",
        ProviderError::BadResponse(_) => "unexpected response",
        _ => "request failed",
    }
}

/// Запись тайтла у источника: из кеша (его наполняет поиск) или запросом по идентификатору. Запрос в источник тратит квоту пользователя.
pub(super) async fn load_record(
    state: &AppState,
    user_id: i64,
    settings: &ProviderSettings,
    external_id: &str,
) -> Result<SourceTitle, ApiError> {
    let ext = external_id.trim();
    if ext.is_empty() || ext.len() > 64 {
        return Err(ApiError::invalid(
            "external_id is required (1..64 characters)",
        ));
    }
    if !settings.cache_ttl.is_zero() {
        let mut conn = state.redis.clone();
        let key = record_key(&state.config.rate.prefix, settings.code, ext);
        let raw: Option<String> = conn.get(&key).await.ok().flatten();
        if let Some(t) = raw.and_then(|r| serde_json::from_str::<SourceTitle>(&r).ok()) {
            return Ok(t);
        }
    }
    let provider = state
        .providers
        .get(settings.code)
        .filter(|p| p.capabilities().batch_get)
        .ok_or_else(|| ApiError::NotFound(format!("source {} is not available", settings.code)))?;
    if let Err(wait) = take_quota(
        state,
        user_id,
        state.providers.config().search_quota_per_min,
    )
    .await
    {
        return Err(ApiError::RateLimited {
            retry_after_secs: wait,
        });
    }
    let page = provider
        .get_many(Call::api(), &[ext.to_string()])
        .await
        .map_err(|e| provider_error(&e))?;
    let mut items = page.items;
    verify_adult(state, &mut items).await;
    let record = items
        .into_iter()
        .find(|t| t.external_id == ext)
        .ok_or_else(|| ApiError::NotFound("title not found at the source".into()))?;
    cache_record(state, settings, &record).await;
    Ok(record)
}

/// Идентификаторы, по которым тайтл можно создать другим источником: перекрёстные id записи и id Shikimori, равный id MyAnimeList.
pub(super) fn creation_candidates(t: &SourceTitle) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = t
        .cross_ids
        .iter()
        .map(|c| (c.provider.clone(), c.id.clone()))
        .collect();
    if let Some(mal) = t.cross_id("mal")
        && !out.iter().any(|(p, _)| p == "shikimori")
    {
        out.push(("shikimori".into(), mal.to_string()));
    }
    out
}

/// Источник без флага 18+ (Annict) надёжного ответа не даёт. Осторожное правило скрывает такие записи, если их «не 18+» нельзя подтвердить:
/// по идентификатору MyAnimeList запись сверяется с каталогом (тайтл не 18+) или, если каталог его не знает, одним пакетным запросом с источником,
/// у которого флаг есть (Shikimori, его id равны id MAL). Подтверждено «не 18+» — `adult = Some(false)`, 18+ — `Some(true)`, не подтвердилось — остаётся `None`
/// (скрыто). Вердикт попадает в кеш вместе с записью, поэтому повторные показы источник не трогают.
pub(super) async fn verify_adult(state: &AppState, items: &mut [SourceTitle]) {
    let cfg = state.providers.config();
    let needs = |t: &SourceTitle| {
        t.adult.is_none()
            && state
                .providers
                .get(&t.provider)
                .is_some_and(|p| !p.capabilities().adult_flag)
    };
    let mut mal_ids: Vec<String> = items
        .iter()
        .filter(|t| needs(t))
        .filter_map(|t| t.cross_id("mal").map(str::to_string))
        .collect();
    mal_ids.sort();
    mal_ids.dedup();
    if mal_ids.is_empty() {
        return;
    }
    let mut verdict: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    // 1. каталог уже знает тайтл
    if let Ok(rows) = sqlx::query_as::<_, (String, bool)>(
        "select e.external_id, (t.is_adult or t.is_hidden) from catalog.title_external_ids e join catalog.titles t on t.id = e.title_id
         where e.provider = 'mal' and e.media_type = 'anime' and e.external_id = any($1)",
    )
    .bind(&mal_ids)
    .fetch_all(&state.db)
    .await
    {
        verdict.extend(rows);
    }
    // 2. остальное — одним запросом к источнику с флагом
    let rest: Vec<String> = mal_ids
        .iter()
        .filter(|m| !verdict.contains_key(*m))
        .cloned()
        .collect();
    if !rest.is_empty()
        && let Some(checker) = state
            .providers
            .get("shikimori")
            .filter(|p| p.capabilities().batch_get && p.capabilities().adult_flag)
    {
        match checker.get_many(Call::api(), &rest).await {
            Ok(page) => {
                for r in page.items {
                    let adult = merge::adult_vote(&r, cfg);
                    if adult || r.adult == Some(false) {
                        verdict.insert(r.external_id, adult);
                    }
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "cannot verify the age flag, records stay hidden")
            }
        }
    }
    for t in items.iter_mut().filter(|t| needs(t)) {
        if let Some(adult) = t.cross_id("mal").and_then(|m| verdict.get(m)) {
            t.adult = Some(*adult);
        }
    }
}
