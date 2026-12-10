//! Персональные рекомендации для сайта. Хендлеры тонкие, правила — в `services::recommend`. Пока функция выключена (`recommendations`
//! в админке), все ручки отвечают `404`, как у остальных функций за флагом.

use axum::{Json, extract::State};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::ApiQuery,
    services::recommend::continuations::{self, Continuations},
    state::AppState,
};

fn ensure_enabled(state: &AppState) -> Result<(), ApiError> {
    if state.providers.config().recommendations.get() {
        Ok(())
    } else {
        Err(ApiError::NotFound("not found".into()))
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ContinuationsParams {
    /// Сколько продолжений вернуть, 1–50 (по умолчанию 20).
    pub limit: Option<i64>,
}

/// Продолжения: тайтлы, которые продолжают то, что вы смотрите или досмотрели (и которых нет в дневнике), с пометкой, продолжением чего они
/// являются. Побочные истории и приквелы сюда не входят; предыдущая часть брошена или не понравилась — продолжения нет.
#[utoipa::path(
    get,
    path = "/v1/me/recommendations/continuations",
    operation_id = "get_continuations",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(ContinuationsParams),
    responses(
        (status = 200, body = Continuations),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn continuations(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<ContinuationsParams>,
) -> Result<Json<Continuations>, ApiError> {
    ensure_enabled(&state)?;
    Ok(Json(
        continuations::list(
            &state.db,
            state.providers.config(),
            ctx.user_id,
            p.limit.unwrap_or(continuations::DEFAULT_LIMIT),
        )
        .await?,
    ))
}
