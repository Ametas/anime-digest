//! Каталог тайтлов: поиск и карточка по локальной канонической модели. Приём данных источников — в [`ingest`], слияние — в [`merge`],
//! синхронизация — в `jobs::catalog` (воркер).
//!
//! Какие тайтлы можно показывать, решает только [`visibility`] (SQL-предикат `visible!`): 18+, скрытые и непроверенные
//! тайтлы не попадают ни в поиск, ни в карточку, ни в дневник.

pub mod admin;
pub mod admin_coverage;
pub mod admission;
pub mod brief;
pub mod franchise;
pub mod franchise_add;
pub mod franchise_link;
pub mod ingest;
pub mod merge;
pub mod personal;
pub mod side_flags;
pub mod source_add;
pub mod source_search;
pub mod title_source;
pub mod upcoming;
pub mod visibility;

use std::time::Duration;

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    diary::{EntryData, Status},
    providers::{Call, ProvidersConfig, text::normalize},
};
use crate::{error::ApiError, services::recommend::tag_filters::TagBadge, state::AppState};

pub const MIN_QUERY_CHARS: usize = 2;
pub const MAX_QUERY_CHARS: usize = 100;
pub const MAX_PAGE_SIZE: i64 = 20;
const MAX_OFFSET: i64 = 1000;
/// Жёсткий потолок на весь запасной поиск (все источники параллельно).
const REMOTE_BUDGET: Duration = Duration::from_secs(4);
/// Сколько ждём слот лимитера в интерактивном запросе: дольше пользователь ждать не станет.
const REMOTE_SLOT_WAIT: Duration = Duration::from_millis(1500);
/// После удачного запроса к источникам тот же запрос не повторяем столько секунд (пагинация, повторный ввод).
const REMOTE_QUERY_TTL_SECS: u64 = 1800;
/// Пока запрос в полёте или завершился неудачей, повторяем не чаще, чем раз в столько секунд.
const REMOTE_RETRY_SECS: u64 = 30;

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct SearchItem {
    pub id: i64,
    /// Русское название, а если его нет — оригинальное.
    pub name: String,
    pub name_orig: String,
    pub kind: Option<String>,
    pub year: Option<i32>,
    /// `anons`, `ongoing`, `released`.
    pub release_status: String,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    pub score: Option<f64>,
    /// Ссылка на постер; бот обязан уметь показать карточку без картинки.
    pub poster_url: Option<String>,
    /// Статус записи пользователя по этому тайтлу, если она есть.
    pub in_diary: Option<Status>,
    /// Франшиза каталога, в которой не меньше двух видимых тайтлов (иначе `null`): по ней сайт склеивает выдачу и открывает состав.
    /// Заполняется при выдаче, не в запросе поиска.
    #[sqlx(skip)]
    pub franchise_id: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SearchPage {
    pub items: Vec<SearchItem>,
    pub has_more: bool,
    /// Смещение следующей страницы.
    pub next_offset: Option<i64>,
    /// Результаты пополнены запросом к внешним источникам.
    pub from_remote: bool,
    /// Устарело: то же значение, что `from_remote` (поле осталось для совместимости со старыми клиентами).
    pub from_shikimori: bool,
}

/// SQL поиска: `$1` — нормализованный запрос, `$2` — пользователь (для `in_diary`), `$3` — limit, `$4` — offset.
/// Публичная константа нужна тесту плана запроса (`EXPLAIN`): индекс триграмм обязан использоваться.
pub const SEARCH_SQL: &str = concat!(
        "select t.id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind,
                extract(year from t.aired_on)::int as year, t.release_status, t.episodes_total, t.episodes_aired,
                t.score::float8 as score, t.poster_url, e.status as in_diary
         from (
             select n.title_id, max(greatest(similarity(n.name_norm, $1), 0.8 * word_similarity($1, n.name_norm))) as sim
             from catalog.title_names n
             where n.name_norm % $1 or $1 <% n.name_norm
             group by n.title_id
         ) m
         join catalog.titles t on t.id = m.title_id and ",
        visible!("t"),
        "
         left join diary.entries e on e.user_id = $2 and e.title_id = t.id
         order by (m.sim + 0.1 * least(1.0, ln(1 + t.members) / ln(1 + 1000000.0))) desc, t.id
         limit $3 offset $4"
    );

/// Порог сходства `%` зависит от длины запроса. У длинного запроса при низком пороге достаточно совпасть общим триграммам
/// («тайтл », «the », «no »), и индекс отдаёт десятки тысяч кандидатов ради нескольких настоящих; у короткого триграмм мало,
/// и порог должен быть мягче. Опечатка в одну букву длинного запроса остаётся выше порога с запасом.
fn similarity_threshold(chars: usize) -> f64 {
    match chars {
        0..=6 => 0.3,
        7..=10 => 0.4,
        _ => 0.5,
    }
}

/// Настройки транзакции поиска (действуют только в ней): пороги триграмм, запрет seq scan (планировщик не знает порога и
/// при общих триграммах ошибочно выбирает полный перебор, который в разы медленнее индекса) и потолок времени.
pub async fn apply_search_settings(
    conn: &mut sqlx::PgConnection,
    chars: usize,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "select set_config('pg_trgm.similarity_threshold', $1, true),
                set_config('pg_trgm.word_similarity_threshold', '0.5', true),
                set_config('enable_seqscan', 'off', true),
                set_config('statement_timeout', '5000', true)",
    )
    .bind(similarity_threshold(chars).to_string())
    .execute(conn)
    .await?;
    Ok(())
}

/// Поиск: триграммное сходство по названиям (основное, оригинальное, синонимы), регистр и `ё/е` не важны.
/// Ранг — наибольшая похожесть среди названий тайтла плюс небольшой бонус за популярность. Страница читается как `limit + 1`
/// строк (без `count(*)`): лишняя строка говорит, что есть следующая.
async fn local_search(
    db: &PgPool,
    user_id: i64,
    norm: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<SearchItem>, ApiError> {
    let mut tx = db.begin().await?;
    apply_search_settings(&mut tx, norm.chars().count()).await?;
    let items = sqlx::query_as::<_, SearchItem>(SEARCH_SQL)
        .bind(norm)
        .bind(user_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(items)
}

/// Запасной поиск во внешних источниках: все включённые провайдеры с поиском опрашиваются параллельно в общем потолке по времени, найденное
/// принимается тем же приёмом, что и синхронизация (сопоставление по перекрёстным id, слияние, 18+ по голосу любого источника). Любая ошибка
/// (в том числе 429, таймаут, разомкнутый выключатель) молча проглатывается: локальный поиск от неё не страдает.
///
/// Защита от повторов: на строку запроса не чаще раза в 30 секунд, а после **удачного** ответа — не чаще раза в 30 минут. Неудача
/// не запирает запрос на долгий срок: пользователь, повторивший поиск через полминуты, получит новую попытку.
async fn remote_fill(state: &AppState, raw_query: &str, norm: &str) -> bool {
    use sha2::{Digest, Sha256};
    let providers = state.providers.with(|c| c.search);
    if providers.is_empty() {
        return false;
    }
    let digest = Sha256::digest(norm.as_bytes());
    let key = format!(
        "{}catalog:remote:{}",
        state.config.rate.prefix,
        digest[..12]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    let mut conn = state.redis.clone();
    let first: redis::RedisResult<Option<String>> = redis::cmd("SET")
        .arg(&key)
        .arg(1)
        .arg("NX")
        .arg("EX")
        .arg(REMOTE_RETRY_SECS)
        .query_async(&mut conn)
        .await;
    if !matches!(first, Ok(Some(_))) {
        return false;
    }
    let call = Call {
        class: super::providers::Class::Api,
        wait: REMOTE_SLOT_WAIT,
    };
    let mut set = tokio::task::JoinSet::new();
    for p in providers {
        let q = raw_query.trim().to_string();
        set.spawn(async move {
            let code = p.code();
            (code, p.search(call, &q, 10).await)
        });
    }
    let mut pages = Vec::new();
    let deadline = tokio::time::Instant::now() + REMOTE_BUDGET;
    loop {
        match tokio::time::timeout_at(deadline, set.join_next()).await {
            Ok(Some(Ok((code, Ok(page))))) => pages.push((code, page)),
            Ok(Some(Ok((code, Err(err))))) => {
                tracing::warn!(provider = code, error = %err, "fallback search failed, using the other sources and local results")
            }
            Ok(Some(Err(err))) => tracing::warn!(error = %err, "fallback search task failed"),
            Ok(None) => break,
            Err(_) => {
                tracing::warn!("fallback search timed out, using what has arrived");
                set.abort_all();
                break;
            }
        }
    }
    if pages.is_empty() {
        return false;
    }
    // Удача: тот же запрос в сеть не повторяем 30 минут.
    let _: redis::RedisResult<()> = redis::cmd("SET")
        .arg(&key)
        .arg(1)
        .arg("EX")
        .arg(REMOTE_QUERY_TTL_SECS)
        .query_async(&mut conn)
        .await;
    let enabled = |p: &str| state.providers.is_enabled(p);
    let mut saved = 0;
    for (code, page) in &pages {
        for rec in &page.items {
            match ingest::ingest_title(&state.db, state.providers.config(), &enabled, rec).await {
                Ok(outcome) => saved += usize::from(outcome.title_id().is_some()),
                Err(err) => {
                    tracing::warn!(provider = code, error = %err, "cannot save a title found by the fallback search")
                }
            }
        }
        for bad in &page.bad {
            let _ = ingest::ingest_bad(&state.db, code, bad).await;
        }
    }
    saved > 0
}

/// Поиск по каталогу для админки (подбор тайтлов в правила наград): только локальный каталог, без пользователя и без запроса к источникам.
pub async fn admin_search(
    db: &PgPool,
    query: &str,
    limit: i64,
) -> Result<Vec<SearchItem>, ApiError> {
    let norm = normalize(query);
    if !(MIN_QUERY_CHARS..=MAX_QUERY_CHARS).contains(&norm.chars().count()) {
        return Err(ApiError::invalid(format!(
            "query must be {MIN_QUERY_CHARS}..{MAX_QUERY_CHARS} characters"
        )));
    }
    let mut items = local_search(db, 0, &norm, limit, 0).await?;
    let ids: Vec<i64> = items.iter().map(|i| i.id).collect();
    let franchises = personal::franchise_ids(db, &ids).await?;
    for item in &mut items {
        item.franchise_id = franchises.get(&item.id).copied();
    }
    Ok(items)
}

pub async fn search(
    state: &AppState,
    user_id: i64,
    query: &str,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<SearchPage, ApiError> {
    let norm = normalize(query);
    let chars = norm.chars().count();
    if !(MIN_QUERY_CHARS..=MAX_QUERY_CHARS).contains(&chars) {
        return Err(ApiError::invalid(format!(
            "query must be {MIN_QUERY_CHARS}..{MAX_QUERY_CHARS} characters"
        )));
    }
    let limit = limit.unwrap_or(8);
    let offset = offset.unwrap_or(0);
    if !(1..=MAX_PAGE_SIZE).contains(&limit) || !(0..=MAX_OFFSET).contains(&offset) {
        return Err(ApiError::invalid(format!(
            "limit must be 1..{MAX_PAGE_SIZE} and offset 0..{MAX_OFFSET}"
        )));
    }
    let mut items = local_search(&state.db, user_id, &norm, limit + 1, offset).await?;
    let mut from_remote = false;
    // Первая страница не заполнена до конца (нет «следующей»): локальный каталог мог не знать часть тайтлов, спрашиваем источники.
    if state.providers.config().remote_fill
        && offset == 0
        && items.len() as i64 <= limit
        && chars >= 3
        && remote_fill(state, query, &norm).await
    {
        from_remote = true;
        items = local_search(&state.db, user_id, &norm, limit + 1, offset).await?;
    }
    let has_more = items.len() as i64 > limit;
    items.truncate(limit as usize);
    let ids: Vec<i64> = items.iter().map(|i| i.id).collect();
    let franchises = personal::franchise_ids(&state.db, &ids).await?;
    for item in &mut items {
        item.franchise_id = franchises.get(&item.id).copied();
    }
    Ok(SearchPage {
        next_offset: has_more.then_some(offset + limit),
        has_more,
        items,
        from_remote,
        from_shikimori: from_remote,
    })
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TitleDetails {
    pub id: i64,
    pub name: String,
    pub name_orig: String,
    pub kind: Option<String>,
    pub year: Option<i32>,
    pub release_status: String,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    /// Длительность серии, минут.
    pub duration_min: Option<i32>,
    pub score: Option<f64>,
    pub poster_url: Option<String>,
    pub description: Option<String>,
    /// Возрастной рейтинг Shikimori (`g`, `pg`, `pg_13`, `r`, `r_plus`; `rx` сюда не попадает).
    pub age_rating: Option<String>,
    pub aired_on: Option<NaiveDate>,
    /// Когда выйдет следующая серия (только у идущих).
    pub next_episode_at: Option<DateTime<Utc>>,
    /// Расписание выходов вперёд: ближайшая серия точная (дата Shikimori), следующие — прогноз по неделе (`estimated`). Пусто, если даты нет.
    pub upcoming: Vec<upcoming::UpcomingEpisode>,
    pub genres: Vec<String>,
    /// Ссылки на страницы тайтла у источников в порядке предпочтения (`CATALOG_LINK_PRIORITY`, исключения `CATALOG_LINK_EXCLUDE`).
    pub links: Vec<TitleLink>,
    /// Предпочтительная ссылка для сообщений пользователю; `null`, если ссылок нет или все источники исключены.
    pub url: Option<String>,
    /// Допущенные источники, давшие данные тайтла (в порядке приоритета).
    pub sources: Vec<personal::TitleSource>,
    /// Франшиза каталога, в которой не меньше двух видимых тайтлов (иначе `null`): по ней открывается экран франшизы.
    pub franchise_id: Option<i64>,
    /// Источник данных, выбранный для этого тайтла: его собственный выбор, иначе общий из настроек; `null` — общий приоритет каталога
    /// (заполняется при выдаче карточки пользователю).
    pub chosen_source: Option<String>,
}

/// Ссылка на тайтл у источника.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TitleLink {
    pub provider: String,
    pub url: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TitleCard {
    pub title: TitleDetails,
    /// Запись дневника пользователя по этому тайтлу; `null`, если тайтла в дневнике нет.
    pub entry: Option<EntryData>,
    /// Есть ли смысл предлагать подписку на выход русской озвучки: функция включена, источник расписания допущен и он знает этот тайтл.
    pub dub_subscription_available: bool,
    /// Пользователь уже подписан на озвучку этого тайтла.
    pub dub_subscribed: bool,
    /// Наша разметка тегов (R10): флаги и уровни 0–3 в порядке словаря; пусто — тайтл не размечен (клиент тогда не показывает блок).
    pub tags: Vec<TagBadge>,
    pub levels: Vec<TagBadge>,
}

#[derive(FromRow)]
struct CardRow {
    id: i64,
    name: String,
    name_orig: String,
    kind: Option<String>,
    year: Option<i32>,
    release_status: String,
    episodes_total: Option<i32>,
    episodes_aired: i32,
    duration_min: Option<i32>,
    score: Option<f64>,
    poster_url: Option<String>,
    description: Option<String>,
    age_rating: Option<String>,
    aired_on: Option<NaiveDate>,
    next_episode_at: Option<DateTime<Utc>>,
    genres: Vec<String>,
    e_status: Option<Status>,
    e_progress: Option<i32>,
    e_rating: Option<i16>,
    e_note: Option<String>,
    e_started_at: Option<DateTime<Utc>>,
    e_finished_at: Option<DateTime<Utc>>,
    e_updated_at: Option<DateTime<Utc>>,
}

/// Карточка тайтла и запись пользователя одним запросом. Невидимый тайтл — `404`.
pub async fn card(
    db: &PgPool,
    providers: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
) -> Result<TitleCard, ApiError> {
    let r = sqlx::query_as::<_, CardRow>(concat!(
        "select t.id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind,
                extract(year from t.aired_on)::int as year, t.release_status, t.episodes_total, t.episodes_aired,
                t.duration_min, t.score::float8 as score, t.poster_url, t.description, t.age_rating, t.aired_on,
                t.next_episode_at,
                coalesce((select array_agg(g.name_ru order by g.name_ru)
                          from catalog.title_genres tg join catalog.genres g on g.id = tg.genre_id
                          where tg.title_id = t.id and not g.is_adult), '{}') as genres,
                e.status as e_status, e.progress as e_progress, e.rating as e_rating, e.note as e_note,
                e.started_at as e_started_at, e.finished_at as e_finished_at, e.updated_at as e_updated_at
         from catalog.titles t
         left join diary.entries e on e.user_id = $2 and e.title_id = t.id
         where t.id = $1 and ",
        visible!("t")
    ))
    .bind(title_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("title not found".into()))?;
    let entry = match (r.e_status, r.e_progress, r.e_updated_at) {
        (Some(status), Some(progress), Some(updated_at)) => Some(EntryData {
            status,
            progress,
            rating: r.e_rating,
            note: r.e_note,
            started_at: r.e_started_at,
            finished_at: r.e_finished_at,
            updated_at,
        }),
        _ => None,
    };
    let mut links: Vec<TitleLink> = sqlx::query_as::<_, (String, String)>(
        "select provider, url from catalog.title_external_ids where title_id = $1 and url is not null",
    )
    .bind(title_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .filter(|(p, _)| !providers.link_exclude.contains(p))
    .map(|(provider, url)| TitleLink { provider, url })
    .collect();
    links.sort_by_key(|l| {
        providers
            .link_priority
            .iter()
            .position(|p| *p == l.provider)
            .unwrap_or(usize::MAX)
    });
    let url = links.first().map(|l| l.url.clone());
    let (dub_subscription_available, dub_subscribed) =
        if crate::services::diary::dub::is_enabled(providers) {
            let available = crate::services::diary::dub::title_has_dub(db, r.id).await?;
            let subscribed =
                available && crate::services::diary::dub::is_subscribed(db, user_id, r.id).await?;
            (available, subscribed)
        } else {
            (false, false)
        };
    let r_id = r.id;
    let mut card = TitleCard {
        title: TitleDetails {
            id: r.id,
            name: r.name,
            name_orig: r.name_orig,
            kind: r.kind,
            year: r.year,
            release_status: r.release_status,
            episodes_total: r.episodes_total,
            episodes_aired: r.episodes_aired,
            duration_min: r.duration_min,
            score: r.score,
            poster_url: r.poster_url,
            description: r.description,
            age_rating: r.age_rating,
            aired_on: r.aired_on,
            next_episode_at: r.next_episode_at,
            upcoming: Vec::new(),
            genres: r.genres,
            links,
            url,
            sources: Vec::new(),
            franchise_id: None,
            chosen_source: None,
        },
        entry,
        dub_subscription_available,
        dub_subscribed,
        tags: Vec::new(),
        levels: Vec::new(),
    };
    let marked = crate::services::recommend::tag_filters::of_title(db, r_id).await?;
    (card.tags, card.levels) = (marked.tags, marked.levels);
    personal::decorate_card(db, providers, user_id, &mut card.title).await?;
    let t = &card.title;
    card.title.upcoming = upcoming::upcoming(
        &t.release_status,
        t.episodes_aired,
        t.episodes_total,
        t.next_episode_at,
    );
    Ok(card)
}
