//! Каталог тайтлов: поиск и карточка по локальной канонической модели. Приём данных источников — в [`ingest`], слияние — в [`merge`],
//! синхронизация — в `jobs::catalog` (воркер).
//!
//! Какие тайтлы можно показывать, решает только [`visibility`] (SQL-предикат `visible!`): 18+, скрытые и непроверенные
//! тайтлы не попадают ни в поиск, ни в карточку, ни в дневник.

pub mod adaptation;
pub mod admin;
pub mod admin_coverage;
pub mod admission;
pub mod brief;
pub mod card;
pub mod chapters;
pub mod characters;
pub mod discover;
pub mod excerpt;
pub mod franchise;
pub mod franchise_add;
pub mod franchise_link;
pub mod ingest;
pub mod language;
pub mod merge;
pub mod numbering;
pub mod other_names;
pub mod personal;
pub mod public;
pub mod season;
pub mod side_flags;
pub mod similar;
pub mod slug;
pub mod source_add;
pub mod source_search;
pub mod title_source;
pub mod upcoming;
pub mod vibix;
pub mod visibility;

pub use card::{TitleCard, TitleDetails, TitleLink, card};

use std::time::Duration;

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    diary::Status,
    providers::{Call, MediaType, text::normalize},
};
use crate::{error::ApiError, state::AppState};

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
    /// Глав и томов (только манга).
    pub chapters_total: Option<i32>,
    pub volumes_total: Option<i32>,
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

/// SQL поиска: `$1` — нормализованный запрос, `$2` — пользователь (для `in_diary`), `$3` — limit, `$4` — offset, `$5` — вид (`anime` или `manga`).
/// Публичная константа нужна тесту плана запроса (`EXPLAIN`): индекс триграмм обязан использоваться.
pub const SEARCH_SQL: &str = concat!(
        "select t.id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind,
                extract(year from t.aired_on)::int as year, t.release_status, t.episodes_total, t.episodes_aired,
                t.chapters_total, t.volumes_total, t.score::float8 as score, t.poster_url, e.status as in_diary
         from (
             select n.title_id, max(greatest(similarity(n.name_norm, $1), 0.8 * word_similarity($1, n.name_norm))) as sim
             from catalog.title_names n
             where n.name_norm % $1 or $1 <% n.name_norm
             group by n.title_id
         ) m
         join catalog.titles t on t.id = m.title_id and ",
        visible_media!("t", "$5"),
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
pub async fn local_search(
    db: &PgPool,
    user_id: i64,
    media: MediaType,
    norm: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<SearchItem>, ApiError> {
    let mut tx = db.begin().await?;
    apply_search_settings(&mut tx, norm.chars().count()).await?;
    let mut items = sqlx::query_as::<_, SearchItem>(SEARCH_SQL)
        .bind(norm)
        .bind(user_id)
        .bind(limit)
        .bind(offset)
        .bind(media.as_str())
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let lang = language::of_user(db, user_id).await?;
    let ids: Vec<i64> = items.iter().map(|i| i.id).collect();
    let mut texts = language::texts(db, &lang, &ids).await?;
    for i in &mut items {
        if let Some(t) = texts.remove(&i.id) {
            i.name = t.name;
        }
    }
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
    media: MediaType,
    query: &str,
    limit: i64,
) -> Result<Vec<SearchItem>, ApiError> {
    let norm = normalize(query);
    if !(MIN_QUERY_CHARS..=MAX_QUERY_CHARS).contains(&norm.chars().count()) {
        return Err(ApiError::invalid(format!(
            "query must be {MIN_QUERY_CHARS}..{MAX_QUERY_CHARS} characters"
        )));
    }
    let mut items = local_search(db, 0, media, &norm, limit, 0).await?;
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
    media: MediaType,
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
    let mut items = local_search(&state.db, user_id, media, &norm, limit + 1, offset).await?;
    let mut from_remote = false;
    // Первая страница не заполнена до конца (нет «следующей»): локальный каталог мог не знать часть тайтлов, спрашиваем источники.
    if state.providers.config().remote_fill
        && media.is_anime()
        && offset == 0
        && items.len() as i64 <= limit
        && chars >= 3
        && remote_fill(state, query, &norm).await
    {
        from_remote = true;
        items = local_search(&state.db, user_id, media, &norm, limit + 1, offset).await?;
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
