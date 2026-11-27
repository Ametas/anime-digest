//! Каталог: поиск и карточка тайтла. Хендлеры только разбирают запрос; правила — в `services::catalog`.

use axum::{Json, extract::State};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiPath, ApiQuery},
    services::catalog::{self, SearchPage, TitleCard},
    state::AppState,
};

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
        catalog::search(&state, ctx.user_id, &p.q, p.limit, p.offset).await?,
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
