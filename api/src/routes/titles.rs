//! Каталог: поиск и карточка тайтла. Хендлеры только разбирают запрос; правила — в `services::catalog`.

use axum::{Json, extract::State};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiPath, ApiQuery},
    routes::public::SelectionQuery,
    services::catalog::{
        self, SearchPage, TitleCard,
        franchise::{self, FranchisePage},
        public::{self, shelf::CatalogShelf},
        similar::SimilarTitles,
        source_add::{self, SourceCard},
        source_search::{self, SourceList, SourceSearchPage},
    },
    services::providers::MediaType,
    state::AppState,
};

/// Раздел: аниме или манга.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MediaParams {
    /// `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ).
    #[serde(default)]
    #[param(inline)]
    pub media: MediaType,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchParams {
    /// Строка поиска, 2..100 символов. Регистр и `ё/е` не важны, опечатки терпимы.
    pub q: String,
    /// Размер страницы, 1..20 (по умолчанию 8).
    pub limit: Option<i64>,
    /// Смещение, 0..1000.
    pub offset: Option<i64>,
}

/// Поиск только по каталогу; экранам сайта и ботов нужен `source-search`: он ищет в каталоге и источниках в одном формате.
/// Поиск тайтлов по названию (основное, оригинальное, синонимы). 18+ и скрытые тайтлы не возвращаются никогда.
/// Если локальных результатов мало, один раз (на запрос за 10 минут) подтягивается Shikimori с жёстким потолком по времени;
/// недоступность Shikimori на ответ не влияет.
#[utoipa::path(
    get,
    path = "/v1/catalog/search",
    operation_id = "search_catalog",
    tag = "catalog",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(SearchParams),
    responses(
        (status = 200, body = SearchPage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn search(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<SearchParams>,
) -> Result<Json<SearchPage>, ApiError> {
    Ok(Json(
        catalog::search(
            &state,
            ctx.user_id,
            MediaType::Anime,
            &p.q,
            p.limit,
            p.offset,
        )
        .await?,
    ))
}

/// Каталог вошедшего: подборка по жанрам и периоду выхода со статусами дневника. Порядок и условия — как у `/v1/public/selection`.
#[utoipa::path(
    get,
    path = "/v1/catalog/selection",
    operation_id = "get_catalog_selection",
    tag = "catalog",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(SelectionQuery),
    responses(
        (status = 200, body = CatalogShelf),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn selection(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(q): ApiQuery<SelectionQuery>,
) -> Result<Json<CatalogShelf>, ApiError> {
    Ok(Json(
        public::selection_of(&state, ctx.user_id, q.media, &q.genres, &q.period, q.offset).await?,
    ))
}

/// Карточка тайтла и запись дневника пользователя по нему (одним запросом).
#[utoipa::path(
    get,
    path = "/v1/catalog/titles/{id}",
    operation_id = "get_title",
    tag = "catalog",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "id тайтла в каталоге")),
    responses(
        (status = 200, body = TitleCard),
        (status = 404, description = "Нет такого тайтла (или он скрыт, или 18+)", body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn title(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<TitleCard>, ApiError> {
    Ok(Json(
        catalog::card(&state.db, state.providers.config(), ctx.user_id, id).await?,
    ))
}

/// «С этим смотрят»: похожие тайтлы по спискам Shikimori, только видимые в каталоге, в порядке списка (до 12). Пусто, пока список не загружен.
#[utoipa::path(
    get,
    path = "/v1/catalog/titles/{id}/similar",
    operation_id = "get_title_similar",
    tag = "catalog",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "id тайтла в каталоге")),
    responses(
        (status = 200, body = SimilarTitles),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn similar(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<SimilarTitles>, ApiError> {
    Ok(Json(
        catalog::similar::of_title(&state.db, state.providers.config(), ctx.user_id, id).await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SourceSearchParams {
    /// Код источника из `GET /v1/catalog/sources` или `catalog` — свой каталог. Не указан — решает API: каталог, а если в нём пусто, источник
    /// из настроек пользователя (не выбран — общий); следующие страницы просят с `source` из ответа. `all` зарезервирован и пока отвечает 400.
    pub source: Option<String>,
    /// Строка поиска, 2..100 символов; русский, английский, ромадзи, японский.
    pub q: String,
    /// Страница с 1 (по умолчанию 1, не больше 10).
    pub page: Option<i64>,
    /// Размер страницы, 1..20 (по умолчанию 8).
    pub limit: Option<i64>,
    /// Режим «по франшизам»: у источников, которые не называют франшизу в результатах (AniLiberty, Annict…), строки одной франшизы склеиваются
    /// (для этого узнаётся состав, до 4 запросов на страницу; результат кешируется). По умолчанию выключено.
    pub group: Option<bool>,
    /// Раздел: `anime` (по умолчанию) или `manga` (манга, манхва, маньхуа, ранобэ). Пока манга выключена, отвечает 404.
    #[serde(default)]
    #[param(inline)]
    pub media: MediaType,
}

/// Источники, доступные пользователю для живого поиска: только допущенные политикой (`confirmed`, `owner_accepted`) и включённые.
/// Список пуст, если живого поиска нет; тогда остаётся поиск по каталогу (`/v1/catalog/search`).
#[utoipa::path(
    get,
    path = "/v1/catalog/sources",
    operation_id = "list_search_sources",
    tag = "catalog",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = SourceList),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn sources(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<SourceList>, ApiError> {
    Ok(Json(source_search::sources(&state, ctx.user_id).await?))
}

/// Поиск для сайта и ботов: по каталогу и живой, в источнике. Живой запрос уходит в источник сразу и **не пополняет каталог**; кеш — только Redis с коротким сроком.
/// Ответ `200` приходит и при сбое источника: итог в `status` (`ok`, `empty`, `unavailable`, `rate_limited`) с признаком повтора.
/// `404` — источник не допущен, выключен или неизвестен; `400` — плохой запрос или `source=all`. 18+ не возвращается никогда.
#[utoipa::path(
    get,
    path = "/v1/catalog/source-search",
    operation_id = "search_source",
    tag = "catalog",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(SourceSearchParams),
    responses(
        (status = 200, body = SourceSearchPage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn source_search(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<SourceSearchParams>,
) -> Result<Json<SourceSearchPage>, ApiError> {
    Ok(Json(
        source_search::search(
            &state,
            ctx.user_id,
            source_search::Request {
                source: p.source.as_deref(),
                query: &p.q,
                page: p.page,
                limit: p.limit,
                group_franchises: p.group.unwrap_or(false),
                media: p.media,
            },
        )
        .await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SourceFranchiseParams {
    /// Код источника из `GET /v1/catalog/sources`; франшизы отдают не все (сейчас Shikimori).
    pub source: String,
    /// Идентификатор любого тайтла франшизы у источника.
    pub external_id: String,
    /// Страница с 1 (по умолчанию 1, не больше 10).
    pub page: Option<i64>,
    /// Размер страницы, 1..20 (по умолчанию 8).
    pub limit: Option<i64>,
    /// Только основная история (ТВ-сериалы и фильмы цепочки продолжений, без побочных историй, спешлов, пересказов, клипов); по умолчанию — как в
    /// настройке пользователя `main_story_only`.
    pub main_only: Option<bool>,
}

/// Состав франшизы тайтла источника: сезоны, фильмы и спешлы в порядке выхода, в формате результатов поиска. Как и поиск, ничего не пишет в БД.
/// Ответ `200` приходит и при сбое источника: итог в `status`. `404` — источник не допущен или не отдаёт франшизы; `400` — плохой запрос. 18+ не возвращается никогда.
#[utoipa::path(
    get,
    path = "/v1/catalog/source-franchise",
    operation_id = "get_source_franchise",
    tag = "catalog",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(SourceFranchiseParams),
    responses(
        (status = 200, body = FranchisePage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn source_franchise(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<SourceFranchiseParams>,
) -> Result<Json<FranchisePage>, ApiError> {
    Ok(Json(
        franchise::franchise(
            &state,
            ctx.user_id,
            franchise::Request {
                source: &p.source,
                external_id: &p.external_id,
                page: p.page,
                limit: p.limit,
                main_only: p.main_only,
            },
        )
        .await?,
    ))
}

/// Карточка результата живого поиска: данные берутся из кеша поиска или запросом к источнику по идентификатору; в БД ничего не пишется.
/// `404` — источник не допущен, тайтла нет у источника, он скрыт или 18+; `429` — квота запросов к источникам; `503` — источник недоступен.
#[utoipa::path(
    get,
    path = "/v1/catalog/source-titles/{source}/{external_id}",
    operation_id = "get_source_title",
    tag = "catalog",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(
        ("source" = String, Path, description = "код источника из `GET /v1/catalog/sources`"),
        ("external_id" = String, Path, description = "идентификатор тайтла у источника"),
        MediaParams,
    ),
    responses(
        (status = 200, body = SourceCard),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
        (status = 503, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn source_title(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath((source, external_id)): ApiPath<(String, String)>,
    ApiQuery(p): ApiQuery<MediaParams>,
) -> Result<Json<SourceCard>, ApiError> {
    Ok(Json(
        source_add::card(&state, ctx.user_id, &source, p.media, &external_id).await?,
    ))
}
