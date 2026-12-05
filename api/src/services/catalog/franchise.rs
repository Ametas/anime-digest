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
    admission::{Need, admit},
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
    /// Название франшизы: своё у источника (AniLiberty, Annict), иначе основной тайтл (первый ТВ-сериал).
    pub name: Option<String>,
    /// Сколько участников в составе (без скрытых 18+; при `main_only` — только основная история).
    pub total: i64,
    /// Применён фильтр «только основная история» (запрос `main_only` или настройка пользователя `main_story_only`).
    pub main_only: bool,
    /// Сколько в составе побочных историй (спешлы, пересказы, клипы, спин-оффы…) независимо от фильтра: при `main_only` они скрыты.
    pub side_total: i64,
    /// Сколько участников состава (с учётом фильтра) уже в дневнике пользователя.
    pub in_diary: i64,
    /// Годы первого и последнего выхода среди участников состава (с учётом фильтра), если известны.
    pub year_from: Option<i32>,
    pub year_to: Option<i32>,
    /// Участники состава (с учётом фильтра) по видам, по убыванию числа.
    pub kinds: Vec<KindCount>,
    pub page: i64,
    pub has_more: bool,
    pub attribution: Option<Attribution>,
    /// Участники страницы в порядке выхода, в том же формате, что и результаты поиска.
    pub items: Vec<SourceHit>,
}

/// Сколько участников состава данного вида.
#[derive(Debug, Serialize, ToSchema)]
pub struct KindCount {
    pub kind: Option<String>,
    pub count: i64,
}

#[derive(Serialize, Deserialize)]
struct Cached {
    /// Полные записи участников в порядке выхода.
    items: Vec<SourceTitle>,
    /// Идентификаторы основной истории, если источник отдал связи (иначе основной считается тайтл вида ТВ-сериал или фильм).
    #[serde(default)]
    main: Option<Vec<String>>,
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
    /// Только основная история; `None` — как в настройке пользователя `main_story_only`.
    pub main_only: Option<bool>,
}

/// Настройка пользователя «только основная история во франшизах».
pub async fn main_story_only(state: &AppState, user_id: i64) -> bool {
    sqlx::query_scalar::<_, bool>("select main_story_only from diary.settings where user_id = $1")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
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
        main_only: false,
        side_total: 0,
        in_diary: 0,
        year_from: None,
        year_to: None,
        kinds: Vec::new(),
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
    let (settings, provider) = admit(state, cfg, req.source, Need::Franchises)?;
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
    let cached =
        match load_composition(state, user_id, settings, provider.as_ref(), ext, page).await {
            Ok(c) => c,
            Err(problem) => return Ok(problem), // квота, сбой источника или «франшизы нет»: готовая страница-ответ
        };
    let main_only = match req.main_only {
        Some(v) => v,
        None => main_story_only(state, user_id).await,
    };
    assemble(state, user_id, settings, cached, main_only, page, limit).await
}

/// Состав франшизы: из кеша, а при промахе — у источника под квотой пользователя (одинаковые одновременные запросы ждут один ответ).
/// `Err` — готовая страница с причиной (квота, сбой источника, франшизы нет).
async fn load_composition(
    state: &AppState,
    user_id: i64,
    settings: &ProviderSettings,
    provider: &dyn crate::services::providers::Provider,
    ext: &str,
    page: i64,
) -> Result<Cached, FranchisePage> {
    let cfg = state.providers.config();
    let ttl = settings.cache_ttl;
    let k = key(&state.config.rate.prefix, settings.code, ext);
    let mut found = if ttl.is_zero() {
        None
    } else {
        read(state, &k).await
    };
    if let Some(c) = found {
        return Ok(c);
    }
    if let Err(wait) = take_quota(state, user_id, cfg.search_quota_per_min).await {
        return Err(problem_page(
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
    if let Some(c) = found {
        return Ok(c);
    }
    let fetched = fetch(state, provider, ext).await;
    if locked {
        let _: Result<(), _> = conn.del::<_, ()>(&lock_key).await;
    }
    match fetched {
        Ok(c) => {
            // У источника со связями `main = None` значит «связи получить не удалось»: такой состав кешируем ненадолго, иначе
            // временный сбой на весь TTL оставил бы приблизительную основную историю.
            let cache_for = if c.main.is_none() && has_story_relations(settings.code) {
                ttl.min(RELATIONS_RETRY_TTL)
            } else {
                ttl
            };
            if !ttl.is_zero()
                && let Ok(raw) = serde_json::to_string(&c)
            {
                let _: Result<(), _> = conn
                    .set_ex::<_, _, ()>(&k, raw, cache_for.as_secs().max(1))
                    .await;
                for t in &c.items {
                    cache_record(state, settings, t).await;
                }
            }
            Ok(c)
        }
        Err(Fetch::Provider(err)) => {
            tracing::warn!(source = settings.code, error = %err, "franchise lookup failed");
            let (status, retryable, retry_after) = map_error(&err);
            Err(problem_page(settings, page, status, retryable, retry_after))
        }
        Err(Fetch::Empty) => Err(problem_page(
            settings,
            page,
            SearchStatus::Empty,
            false,
            None,
        )),
    }
}

/// Страница ответа по составу: сопоставление с каталогом и дневником, побочные истории, сводка (виды, годы), срез страницы.
async fn assemble(
    state: &AppState,
    user_id: i64,
    settings: &ProviderSettings,
    cached: Cached,
    main_only: bool,
    page: i64,
    limit: i64,
) -> Result<FranchisePage, ApiError> {
    let cfg = state.providers.config();
    let Cached {
        items,
        name,
        main: main_ids,
        ..
    } = cached;
    let lang = user_language(&state.db, user_id).await;
    let mut hits = decorate(state, cfg, settings, user_id, &lang, items).await?;
    // побочные истории: по связям источника, а без них — по виду (основной — ТВ-сериал или фильм)
    for h in &mut hits {
        h.side_story = match &main_ids {
            Some(ids) => !ids.contains(&h.external_id),
            None => !crate::services::providers::story::is_main_kind(h.kind.as_deref()),
        };
    }
    // Признак по связям источника запоминаем в каталоге: экраны чтения (франшиза в дневнике) фильтруют по нему без обращения к источнику.
    // Догадку по виду (связей нет) не сохраняем: она не должна затирать данные источника со связями.
    if main_ids.is_some() {
        store_side_flags(state, &hits).await;
    }
    let side_total = hits.iter().filter(|h| h.side_story).count() as i64;
    if main_only {
        hits.retain(|h| !h.side_story);
    }
    let name = name.or_else(|| primary_name(&hits));
    let total = hits.len() as i64;
    let in_diary = hits.iter().filter(|h| h.in_diary.is_some()).count() as i64;
    let years: Vec<i32> = hits.iter().filter_map(|h| h.year).collect();
    let kinds = kind_counts(&hits);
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
        main_only,
        side_total,
        in_diary,
        year_from: years.iter().min().copied(),
        year_to: years.iter().max().copied(),
        kinds,
        page,
        has_more,
        attribution: settings.attribution.clone(),
        items: slice,
    })
}

/// Название франшизы без своего у источника: основной тайтл (первый ТВ-сериал; клип или саундтрек, вышедший раньше, имени не даёт).
fn primary_name(hits: &[SourceHit]) -> Option<String> {
    (0..hits.len())
        .min_by_key(|i| {
            (
                crate::services::diary::groups::primary_rank(hits[*i].kind.as_deref()),
                *i,
            )
        })
        .map(|i| hits[i].display_name.clone())
}

/// Участники по видам, по убыванию числа.
fn kind_counts(hits: &[SourceHit]) -> Vec<KindCount> {
    let mut kinds: Vec<KindCount> = Vec::new();
    for h in hits {
        match kinds.iter_mut().find(|k| k.kind == h.kind) {
            Some(k) => k.count += 1,
            None => kinds.push(KindCount {
                kind: h.kind.clone(),
                count: 1,
            }),
        }
    }
    kinds.sort_by_key(|k| std::cmp::Reverse(k.count));
    kinds
}

/// Через сколько повторить запрос связей, если он не удался (составу без связей долгий TTL не даём).
const RELATIONS_RETRY_TTL: Duration = Duration::from_secs(60);

/// Источники, у которых тайтлы связаны между собой (`main = None` у них — сбой, а не отсутствие связей).
fn has_story_relations(source: &str) -> bool {
    matches!(source, "shikimori" | "anilist" | "mal")
}

/// Запомнить в каталоге, какие тайтлы франшизы побочные (только известные каталогу участники; ошибка записи не мешает ответу).
async fn store_side_flags(state: &AppState, hits: &[SourceHit]) {
    let (ids, flags): (Vec<i64>, Vec<bool>) = hits
        .iter()
        .filter_map(|h| h.title_id.map(|id| (id, h.side_story)))
        .unzip();
    if ids.is_empty() {
        return;
    }
    if let Err(err) = sqlx::query(
        "update catalog.franchise_titles ft set side_story = v.side
         from unnest($1::bigint[], $2::boolean[]) as v(title_id, side)
         where ft.title_id = v.title_id and ft.side_story is distinct from v.side",
    )
    .bind(&ids)
    .bind(&flags)
    .execute(&state.db)
    .await
    {
        tracing::warn!(error = %err, "story flags were not stored");
    }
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
        main: fr.main,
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
    let Some(settings) = cfg.settings(source).filter(|s| s.enabled.get()) else {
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
