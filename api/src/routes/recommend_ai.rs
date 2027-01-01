//! ИИ-чат маскота на сайте (R16): состояние (доступен ли, характеры, остаток ходов) и вопрос. За той же функцией `recommendations`,
//! что и подбор; доступ и лимит — фича тарифа `recommend.ai_turns_day`.

use axum::{
    Json,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use uuid::Uuid;

use super::recommend::ensure_enabled;
use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::recommend::{
        ai_chat::{self, AiAsk, AiStatus},
        ai_jobs::{self, AiAnswer},
    },
    state::AppState,
};

/// Доступен ли ИИ-подбор пользователю, какие характеры маскота есть и сколько ходов осталось сегодня.
#[utoipa::path(get, path = "/v1/me/recommendations/ai", operation_id = "get_ai_chat", tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = AiStatus),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn status(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<AiStatus>, ApiError> {
    ensure_enabled(&state)?;
    Ok(Json(
        ai_chat::status(&state.db, &state.models().await?, ctx.user_id).await?,
    ))
}

/// Готовый JSON состояния вопроса. Хранить его нельзя: через секунду он другой.
fn respond(code: StatusCode, body: String) -> Response {
    let headers = [
        (header::CONTENT_TYPE, "application/json"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (code, headers, body).into_response()
}

/// Вопрос маскоту по дневнику пользователя. Принимается сразу, ответ забирают по номеру: `GET /v1/me/recommendations/ai/{id}`. Ход тратит дневной
/// лимит; если модель не ответила, ход возвращается. Повтор с тем же номером отдаёт состояние начатого вопроса и ход не тратит, а неудавшийся
/// задаёт заново. Вопрос не по теме получает отказ (`refused`) и тоже тратит ход.
#[utoipa::path(post, path = "/v1/me/recommendations/ai", operation_id = "ask_ai_chat", tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = AiAsk,
    responses(
        (status = 202, body = AiAnswer),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет в тарифе", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Не подключена ни одна модель", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Исчерпан дневной лимит", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn ask(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<AiAsk>,
) -> Result<Response, ApiError> {
    ensure_enabled(&state)?;
    let answer = ai_jobs::ask(&state, ctx.user_id, body).await?;
    Ok(respond(StatusCode::ACCEPTED, answer))
}

/// Ответ маскота по номеру вопроса: ещё думает, готов или не ответил. Ответ хранится час.
#[utoipa::path(get, path = "/v1/me/recommendations/ai/{id}", operation_id = "get_ai_answer", tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = Uuid, Path, description = "номер вопроса")),
    responses(
        (status = 200, body = AiAnswer),
        (status = 404, description = "Нет такого вопроса, или ответ уже не хранится", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn answer(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Response, ApiError> {
    let answer = ai_jobs::get(&state, ctx.user_id, id).await?;
    Ok(respond(StatusCode::OK, answer))
}
