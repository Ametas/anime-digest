//! Публичные страницы тайтлов (W22): чтение каталога без входа. Только база и кеш в памяти (`services::catalog::public`), лимит по IP.
//! Ответы можно хранить общим кешам (CDN, прокси) несколько минут: в них нет ничего личного.

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Response},
};
use chrono::NaiveDate;
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::web,
    error::{ApiError, Problem},
    http::extract::{ApiPath, ApiQuery},
    services::{
        billing::PlanInfo,
        catalog::{
            TitleCard,
            characters::{CharacterCard, TitleCharacters},
            language::Lang,
            public,
            public::answers::TitleAnswers,
            public::listed::Section,
            public::popular::PopularTitles,
            public::search::FoundTitles,
            public::shelf::{CatalogShelf, Shelves},
            public::sources::PublicSource,
            public::week::PublicWeek,
            similar::SimilarTitles,
        },
        diary::groups::FranchiseView,
        providers::MediaType,
        site::Appearance,
    },
    state::AppState,
};

/// Сколько секунд общим кешам можно хранить публичный ответ.
const SHARED_CACHE_SECS: u32 = 300;

async fn limit(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    state
        .limiter
        .check(
            "public",
            &web::client_ip(headers),
            state.config.rate.public_per_min,
        )
        .await
}

fn respond(body: Arc<str>, content_type: &'static str) -> Response {
    let cache =
        HeaderValue::from_str(&format!("public, max-age={SHARED_CACHE_SECS}")).expect("ascii");
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
            (header::CACHE_CONTROL, cache),
        ],
        body.to_string(),
    )
        .into_response()
}

/// Карточка тайтла без входа: каталог и наша разметка, без записи дневника и личных настроек (`entry` всегда `null`).
#[utoipa::path(
    get,
    path = "/v1/public/titles/{id}",
    operation_id = "get_public_title",
    tag = "public",
    params(("id" = i64, Path, description = "id тайтла в каталоге"), PageLang),
    responses(
        (status = 200, body = TitleCard),
        (status = 404, description = "Нет такого тайтла (или он скрыт, или 18+)", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn title(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::card_json(&state, id, l.lang).await?,
        "application/json",
    ))
}

/// «С этим смотрят» без входа.
#[utoipa::path(
    get,
    path = "/v1/public/titles/{id}/similar",
    operation_id = "get_public_title_similar",
    tag = "public",
    params(("id" = i64, Path, description = "id тайтла в каталоге"), PageLang),
    responses(
        (status = 200, body = SimilarTitles),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn similar(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::similar_json(&state, id, l.lang).await?,
        "application/json",
    ))
}

/// Главные герои аниме с именами и сэйю. Личного здесь нет, поэтому ручка одна и для вошедших. Пусто, пока список не загружен.
#[utoipa::path(
    get,
    path = "/v1/public/titles/{id}/characters",
    operation_id = "get_public_title_characters",
    tag = "public",
    params(("id" = i64, Path, description = "id тайтла в каталоге"), PageLang),
    responses(
        (status = 200, body = TitleCharacters),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn title_characters(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::characters_json(&state, id, l.lang).await?,
        "application/json",
    ))
}

/// Персонаж: имена, описание и сэйю с другими ролями из каталога.
#[utoipa::path(
    get,
    path = "/v1/public/characters/{id}",
    operation_id = "get_public_character",
    tag = "public",
    params(("id" = i64, Path, description = "id персонажа в каталоге"), PageLang),
    responses(
        (status = 200, body = CharacterCard),
        (status = 404, description = "Нет такого персонажа (или все его тайтлы скрыты)", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn character(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::character_json(&state, id, l.lang).await?,
        "application/json",
    ))
}

/// Короткие ответы о тайтле: сколько серий и сезонов, когда продолжение, с чего начать. Только по данным каталога; чего не знаем, о том так и говорим или
/// вопроса нет.
#[utoipa::path(
    get,
    path = "/v1/public/titles/{id}/answers",
    operation_id = "get_public_title_answers",
    tag = "public",
    params(("id" = i64, Path, description = "id тайтла в каталоге"), PageLang),
    responses(
        (status = 200, body = TitleAnswers),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn answers(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::answers::json(&state, id, l.lang).await?,
        "application/json",
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PublicFranchiseParams {
    /// Только основная история (по умолчанию да): по признаку из каталога, источник не спрашиваем.
    pub main_only: Option<bool>,
}

/// Состав франшизы без входа: тайтлы каталога в порядке выхода, без отметок дневника.
#[utoipa::path(
    get,
    path = "/v1/public/franchises/{id}",
    operation_id = "get_public_franchise",
    tag = "public",
    params(("id" = i64, Path, description = "идентификатор франшизы каталога"), PublicFranchiseParams, PageLang),
    responses(
        (status = 200, body = FranchiseView),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn franchise(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(p): ApiQuery<PublicFranchiseParams>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::franchise_json(&state, id, p.main_only.unwrap_or(true), l.lang).await?,
        "application/json",
    ))
}

/// HTML страницы тайтла для оболочки сайта (Caddy `/anime/*` и `/manga/*`): `<head>`-часть, тело и разметка schema.org через `<!--body-->`. Нет тайтла — пустой ответ
/// (Caddy тогда отвечает 404): ошибка подзапроса сломала бы шаблон.
#[utoipa::path(
    get,
    path = "/v1/public/pages/{media}/{id}",
    operation_id = "get_public_title_page",
    tag = "public",
    params(
        ("media" = inline(MediaType), Path, description = "Раздел адреса; тайтл другого раздела — как отсутствующий"),
        ("id" = i64, Path, description = "id тайтла в каталоге"),
        PageLang,
    ),
    responses(
        (status = 200, description = "HTML-фрагмент или пустая строка", content_type = "text/html"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn page(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath((media, id)): ApiPath<(MediaType, i64)>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    let body = public::page_html(&state, media, id, l.lang)
        .await?
        .unwrap_or_else(|| Arc::from(""));
    Ok(respond(body, "text/html; charset=utf-8"))
}

/// HTML страницы персонажа для оболочки сайта (Caddy, `/character/*`): те же части, что у тайтла. Нет такого — пустой ответ.
#[utoipa::path(
    get,
    path = "/v1/public/pages/character/{id}",
    operation_id = "get_public_character_page",
    tag = "public",
    params(("id" = i64, Path, description = "id персонажа в каталоге"), PageLang),
    responses(
        (status = 200, description = "HTML-фрагмент или пустая строка", content_type = "text/html"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn character_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    let body = public::character_html(&state, id, l.lang)
        .await?
        .unwrap_or_else(|| Arc::from(""));
    Ok(respond(body, "text/html; charset=utf-8"))
}

/// HTML гостевой главной для оболочки сайта (Caddy, `/` без сессии): канонический адрес, превью и ссылки на популярные тайтлы. Части — через `<!--body-->`.
#[utoipa::path(
    get,
    path = "/v1/public/pages/home",
    operation_id = "get_public_home_page",
    tag = "public",
    params(PageLang),
    responses(
        (status = 200, description = "HTML-фрагмент", content_type = "text/html"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn home(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::home_html(&state, l.lang).await?,
        "text/html; charset=utf-8",
    ))
}

/// Ключ IndexNow (`/indexnow.txt` на сайте): поисковик проверяет, что адреса прислал сам сайт.
#[utoipa::path(
    get,
    path = "/v1/public/indexnow.txt",
    operation_id = "get_index_now_key",
    tag = "public",
    responses(
        (status = 200, description = "Ключ", content_type = "text/plain"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn index_now_key(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    let key = public::index_now_key(&state.db).await?;
    Ok(respond(key.into(), "text/plain; charset=utf-8"))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ShelvesQuery {
    pub media: MediaType,
}

/// Полки раздела каталога без входа: сезоны и жанры со своими страницами.
#[utoipa::path(
    get,
    path = "/v1/public/shelves",
    operation_id = "get_public_shelves",
    tag = "public",
    params(ShelvesQuery, PageLang),
    responses(
        (status = 200, body = Shelves),
        (status = 404, description = "Манга выключена", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn shelves(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(q): ApiQuery<ShelvesQuery>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::shelves_json(&state, q.media, l.lang).await?,
        "application/json",
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ShelfQuery {
    /// Адрес страницы на сайте без первой черты: `anime`, `anime/season/winter-2027`, `manga/genre/fantasy`.
    pub address: String,
}

/// Язык открытых страниц.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageLang {
    /// `en` — английские названия, описания и слова; по умолчанию русские.
    #[serde(default)]
    pub lang: Lang,
}

/// Полка каталога без входа: заголовок, вступление и тайтлы раздела, сезона или жанра.
#[utoipa::path(
    get,
    path = "/v1/public/shelf",
    operation_id = "get_public_shelf",
    tag = "public",
    params(ShelfQuery, PageLang),
    responses(
        (status = 200, body = CatalogShelf),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn shelf(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(q): ApiQuery<ShelfQuery>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::shelf_json(&state, &q.address, l.lang).await?,
        "application/json",
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SelectionQuery {
    #[serde(default)]
    pub media: MediaType,
    /// Слова жанров через запятую (`fantasy,romance`), до шести; тайтл подходит, если есть все.
    #[serde(default)]
    pub genres: String,
    /// Период выхода: два месяца включительно, `2020-01..2022-12`. Целые кварталы считаются сезонами.
    #[serde(default)]
    pub period: String,
    /// С какого места продолжить список.
    #[serde(default)]
    pub offset: i64,
}

/// Подборка каталога без входа по жанрам и периоду выхода. По одним жанрам — лучшие по оценке, иначе — самые отслеживаемые; списком по 60.
#[utoipa::path(
    get,
    path = "/v1/public/selection",
    operation_id = "get_public_selection",
    tag = "public",
    params(SelectionQuery, PageLang),
    responses(
        (status = 200, body = CatalogShelf),
        (status = 400, description = "Незнакомый жанр, слишком много жанров или непонятный период", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn selection(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(q): ApiQuery<SelectionQuery>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::selection_json(&state, q.media, &q.genres, &q.period, q.offset, l.lang).await?,
        "application/json",
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct WeekQuery {
    /// Любой день нужной недели (`YYYY-MM-DD`); по умолчанию — текущая. Открыты восемь недель назад и четыре вперёд.
    pub from: Option<NaiveDate>,
}

/// Неделя расписания по всему каталогу без входа, с понедельника: по московскому времени, на английском — по UTC.
#[utoipa::path(
    get,
    path = "/v1/public/schedule",
    operation_id = "get_public_schedule",
    tag = "public",
    params(WeekQuery, PageLang),
    responses(
        (status = 200, body = PublicWeek),
        (status = 400, description = "Неделя за пределами открытых", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn week(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(q): ApiQuery<WeekQuery>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::week_json(&state, q.from, l.lang).await?,
        "application/json",
    ))
}

/// HTML полки каталога и расписания для оболочки сайта (Caddy): части — через `<!--body-->`. Нет такой полки — пустой ответ, как у страницы тайтла.
#[utoipa::path(
    get,
    path = "/v1/public/pages/shelf",
    operation_id = "get_public_shelf_page",
    tag = "public",
    params(ShelfQuery, PageLang),
    responses(
        (status = 200, description = "HTML-фрагмент или пустая строка", content_type = "text/html"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn shelf_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(q): ApiQuery<ShelfQuery>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    let body = public::shelf_html(&state, &q.address, l.lang)
        .await?
        .unwrap_or_else(|| Arc::from(""));
    Ok(respond(body, "text/html; charset=utf-8"))
}

/// Популярные тайтлы каталога для гостевой главной (до 12, по числу отслеживающих).
#[utoipa::path(
    get,
    path = "/v1/public/titles/popular",
    operation_id = "get_public_popular",
    tag = "public",
    params(PageLang),
    responses(
        (status = 200, body = PopularTitles),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn popular(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::popular_json(&state, l.lang).await?,
        "application/json",
    ))
}

/// Сколько поисков в минуту с одного IP: поиск тяжелее чтения страницы, поэтому лимит строже общего публичного.
const SEARCH_PER_MIN: u32 = 30;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PublicSearchQuery {
    /// Строка поиска: 2..100 знаков.
    pub q: String,
    /// Раздел, в котором ищем.
    #[serde(default)]
    pub media: MediaType,
}

/// Поиск по разделу каталога без входа: до 48 видимых тайтлов, только по базе — без обращений к внешним источникам.
/// Лимит — 30 поисков в минуту с IP; одинаковые запросы отдаются из кеша.
#[utoipa::path(
    get,
    path = "/v1/public/titles/search",
    operation_id = "search_public_titles",
    tag = "public",
    params(PublicSearchQuery, PageLang),
    responses(
        (status = 200, body = FoundTitles),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn search(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(q): ApiQuery<PublicSearchQuery>,
    ApiQuery(l): ApiQuery<PageLang>,
) -> Result<Response, ApiError> {
    state
        .limiter
        .check("public-search", &web::client_ip(&headers), SEARCH_PER_MIN)
        .await?;
    let norm = public::search::normalized(&q.q)?;
    Ok(respond(
        public::search_json(&state, q.media, &norm, l.lang).await?,
        "application/json",
    ))
}

/// Тарифы витрины без входа: цены, срок и значения фич (те же, что `/v1/plans`).
#[utoipa::path(
    get,
    path = "/v1/public/plans",
    operation_id = "get_public_plans",
    tag = "public",
    responses(
        (status = 200, body = Vec<PlanInfo>),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn plans(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::plans_json(&state).await?,
        "application/json",
    ))
}

/// Внешний вид сайта без входа (то же, что `/v1/site/appearance`): страница входа оформлена так же, как сайт.
#[utoipa::path(
    get,
    path = "/v1/public/appearance",
    operation_id = "get_public_appearance",
    tag = "public",
    responses(
        (status = 200, body = Appearance),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn appearance(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(
        public::appearance_json(&state).await?,
        "application/json",
    ))
}

/// Откуда у сайта данные: включённые сейчас источники с адресами. Для страницы «Источники данных».
#[utoipa::path(
    get,
    path = "/v1/public/sources",
    operation_id = "get_public_sources",
    tag = "public",
    responses(
        (status = 200, body = Vec<PublicSource>),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn sources(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    Ok(respond(public::sources_json(&state)?, "application/json"))
}

/// Адрес сайта из заголовка `Host` (его передаёт Caddy): только буквы, цифры, точка, дефис и порт — иначе в карту не пустим.
fn origin(headers: &HeaderMap) -> Option<String> {
    let host = headers
        .get(header::HOST)?
        .to_str()
        .ok()?
        .to_ascii_lowercase();
    let ok = !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'));
    if !ok {
        return None;
    }
    let local = host.starts_with("localhost") || host.starts_with("127.");
    Some(format!("{}://{host}", if local { "http" } else { "https" }))
}

/// Карта сайта: список её файлов (`/sitemap-{section}-{number}.xml` на сайте).
#[utoipa::path(
    get,
    path = "/v1/public/sitemap.xml",
    operation_id = "get_public_sitemap",
    tag = "public",
    responses(
        (status = 200, description = "XML карты сайта", content_type = "application/xml"),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn sitemap(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    let origin = origin(&headers).ok_or_else(|| ApiError::invalid("bad host"))?;
    Ok(respond(
        public::sitemap_xml(&state, &origin, None).await?,
        "application/xml; charset=utf-8",
    ))
}

/// Файл карты сайта: страницы одного раздела.
#[utoipa::path(
    get,
    path = "/v1/public/sitemap/{section}/{number}",
    operation_id = "get_public_sitemap_file",
    tag = "public",
    params(
        ("section" = Section, Path, description = "Раздел"),
        ("number" = u16, Path, description = "Номер файла раздела, с единицы"),
    ),
    responses(
        (status = 200, description = "XML карты сайта", content_type = "application/xml"),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn sitemap_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath((section, number)): ApiPath<(Section, u16)>,
) -> Result<Response, ApiError> {
    limit(&state, &headers).await?;
    let origin = origin(&headers).ok_or_else(|| ApiError::invalid("bad host"))?;
    Ok(respond(
        public::sitemap_xml(&state, &origin, Some((section, number.into()))).await?,
        "application/xml; charset=utf-8",
    ))
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue, header};

    fn with_host(h: &str) -> HeaderMap {
        let mut m = HeaderMap::new();
        m.insert(header::HOST, HeaderValue::from_str(h).unwrap());
        m
    }

    #[test]
    fn the_sitemap_origin_comes_only_from_a_plain_host() {
        assert_eq!(
            super::origin(&with_host("Anime.Example.com")).as_deref(),
            Some("https://anime.example.com")
        );
        assert_eq!(
            super::origin(&with_host("localhost:8080")).as_deref(),
            Some("http://localhost:8080")
        );
        assert_eq!(super::origin(&with_host("evil.com/<x>")), None);
    }
}
