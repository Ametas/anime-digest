//! Достижения пользователя (правила и расчёт — `services::diary::achievements`).
use axum::{Json, extract::State};

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::ApiQuery,
    services::diary::achievements::{self, AchievementQuery, Achievements},
    state::AppState,
};

/// Прогресс по текущему дневнику. За календарный год учитываются только события активности без импорта.
#[utoipa::path(
    get,
    path = "/v1/me/achievements",
    tag = "achievements",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(AchievementQuery),
    responses((status = 200, body = Achievements),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn my_achievements(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(q): ApiQuery<AchievementQuery>,
) -> Result<Json<Achievements>, ApiError> {
    Ok(Json(achievements::get(&state.db, ctx.user_id, q).await?))
}
