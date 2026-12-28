//! Реестр ботов и тарифы (витрина).

use axum::{Extension, Json, extract::State};

use crate::{
    auth::{Principal, WebUser},
    error::{ApiError, Problem},
    http::extract::ApiJson,
    services::{
        billing::{self, PlanInfo},
        bots::{self, BotInfo, RegisterSelf},
        dubs,
    },
    state::AppState,
};

/// Боты экосистемы, которых показываем людям: название, описание, ссылка. Служебных ботов здесь нет.
#[utoipa::path(
    get,
    path = "/v1/bots",
    tag = "bots",
    security(("service_token" = [])),
    responses(
        (status = 200, body = Vec<BotInfo>),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_bots(State(state): State<AppState>) -> Result<Json<Vec<BotInfo>>, ApiError> {
    Ok(Json(bots::list_visible(&state.db).await?))
}

/// Бот сообщает свой Telegram username (результат getMe), чтобы остальные могли строить ссылки на него.
/// Меняется только собственная строка бота (код берётся из токена).
#[utoipa::path(
    put,
    path = "/v1/bots/self",
    tag = "bots",
    security(("service_token" = [])),
    request_body = RegisterSelf,
    responses(
        (status = 200, body = BotInfo),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Бота нет в реестре", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn register_self(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<RegisterSelf>,
) -> Result<Json<BotInfo>, ApiError> {
    Ok(Json(
        bots::register_self(&state.db, &principal.name, body).await?,
    ))
}

/// Активные тарифы с ценами и значениями фич: для витрины в боте-хабе.
#[utoipa::path(
    get,
    path = "/v1/plans",
    tag = "billing",
    security(("service_token" = [])),
    responses(
        (status = 200, body = Vec<PlanInfo>),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_plans(
    State(state): State<AppState>,
    web: Option<Extension<WebUser>>,
) -> Result<Json<Vec<PlanInfo>>, ApiError> {
    // бот спрашивает тарифы ни для кого, сайт — для вошедшего
    let ru_dubs = match web {
        Some(Extension(user)) => dubs::wanted(&state.db, user.user_id).await?,
        None => true,
    };
    Ok(Json(
        billing::list_plans(
            &state.db,
            &crate::services::diary::hidden_features(state.providers.config(), ru_dubs),
        )
        .await?,
    ))
}
