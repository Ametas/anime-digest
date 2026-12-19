//! Подтверждение опасных действий сайта в боте хаба (S2, `services::confirm`).
//! Читать запрос может его владелец откуда угодно (сайт ждёт решения, бот показывает сообщение); решать — только бот хаба.

use axum::{Json, extract::State};

use crate::{
    auth::{AuthContext, Origin},
    config::HUB_BOT_CODE,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::confirm::{self, Confirmation, DecideConfirmation},
    state::AppState,
};

/// Запрос подтверждения: действие, IP и устройство, решение и сколько осталось. Чужой, истёкший и использованный — `404`.
#[utoipa::path(
    get,
    path = "/v1/me/confirmations/{id}",
    operation_id = "get_confirmation",
    tag = "me",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = String, Path, description = "Код подтверждения")),
    responses(
        (status = 200, body = Confirmation),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<String>,
) -> Result<Json<Confirmation>, ApiError> {
    Ok(Json(confirm::get(&state, ctx.user_id, &id).await?))
}

/// Решение по запросу: «Подтвердить» или «Отклонить». Только бот хаба от имени владельца запроса: сайт (и скрипт в его странице) сам
/// себе подтвердить не может — `403`. Решённый запрос не меняется, повтор возвращает принятое решение.
#[utoipa::path(
    post,
    path = "/v1/me/confirmations/{id}/decision",
    operation_id = "decide_confirmation",
    tag = "me",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = String, Path, description = "Код подтверждения")),
    request_body = DecideConfirmation,
    responses(
        (status = 200, body = Confirmation),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn decide(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<String>,
    ApiJson(req): ApiJson<DecideConfirmation>,
) -> Result<Json<Confirmation>, ApiError> {
    if !matches!(&ctx.origin, Origin::Bot { code } if code == HUB_BOT_CODE) {
        return Err(ApiError::Forbidden(
            "only the hub bot can decide confirmations".into(),
        ));
    }
    Ok(Json(
        confirm::decide(&state, ctx.user_id, &id, req.approve).await?,
    ))
}
