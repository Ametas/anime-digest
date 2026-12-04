//! Внешний вид сайта: чтение для сайта и ботов, запись — админская ручка.

use axum::{Extension, Json, extract::State};

use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::ApiJson,
    services::site::{self, Appearance, PutAppearance},
    state::AppState,
};

/// Внешний вид сайта, который выбрал администратор: праздник, сезон и разрешены ли сезонные эффекты. Применяет сайт; личный выбор пользователя
/// (тема, свой сезон, свои эффекты) хранится на его устройстве и сильнее сезона, но не сильнее запрета эффектов.
#[utoipa::path(
    get,
    path = "/v1/site/appearance",
    tag = "site",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = Appearance), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get(State(state): State<AppState>) -> Result<Json<Appearance>, ApiError> {
    Ok(Json(site::get(&state.db).await?))
}

/// Текущий выбор администратора (то же, что видит сайт).
#[utoipa::path(
    get,
    path = "/v1/admin/site/appearance",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = Appearance), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn admin_get(State(state): State<AppState>) -> Result<Json<Appearance>, ApiError> {
    Ok(Json(site::get(&state.db).await?))
}

/// Задать внешний вид сайта для всех (все три значения целиком; повтор безопасен). Изменение пишется в аудит.
#[utoipa::path(
    put,
    path = "/v1/admin/site/appearance",
    tag = "admin",
    security(("service_token" = [])),
    request_body = PutAppearance,
    responses(
        (status = 200, body = Appearance),
        (status = 400, description = "Неизвестный праздник или сезон", body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn admin_put(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<PutAppearance>,
) -> Result<Json<Appearance>, ApiError> {
    Ok(Json(site::put(&state.db, &principal.name, body).await?))
}
