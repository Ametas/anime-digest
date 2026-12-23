//! Блоки главной сайта: популярное сегодня и случайные тайтлы. Правила — в `services::catalog::discover`.

use axum::{Json, extract::State};

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    services::catalog::discover::{self, PopularToday, RandomTitles},
    state::AppState,
};

/// Популярное сегодня: что за сутки смотрели у нас (если зрителей достаточно), дальше — выходящее сейчас по числу зрителей в каталоге.
#[utoipa::path(
    get,
    path = "/v1/site/popular",
    operation_id = "site_popular",
    tag = "site",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = PopularToday), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn popular(
    State(s): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<PopularToday>, ApiError> {
    let cfg = s.providers.config();
    Ok(Json(discover::popular(&s.db, cfg, ctx.user_id).await?))
}

/// Случайные тайтлы не из дневника; каждый запрос — новые.
#[utoipa::path(
    get,
    path = "/v1/site/random",
    operation_id = "site_random",
    tag = "site",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = RandomTitles), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn random(
    State(s): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<RandomTitles>, ApiError> {
    let cfg = s.providers.config();
    Ok(Json(discover::random(&s.db, cfg, ctx.user_id).await?))
}
