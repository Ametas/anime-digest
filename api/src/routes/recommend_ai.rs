//! ИИ-чат маскота на сайте (R16): состояние (доступен ли, характеры, остаток ходов) и вопрос. За той же функцией `recommendations`,
//! что и подбор; доступ и лимит — фича тарифа `recommend.ai_turns_day`.

use axum::{Json, extract::State};

use super::recommend::ensure_enabled;
use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::ApiJson,
    services::recommend::ai_chat::{self, AiAsk, AiReply, AiStatus},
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

/// Вопрос маскоту: ответ выбранного характера по дневнику пользователя и карточки названных тайтлов из каталога. Ход тратит дневной лимит;
/// если модель не ответила, ход возвращается. Вопрос не по теме получает отказ (`refused`) и тоже тратит ход.
#[utoipa::path(post, path = "/v1/me/recommendations/ai", operation_id = "ask_ai_chat", tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = AiAsk,
    responses(
        (status = 200, body = AiReply),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет в тарифе", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Не подключена ни одна модель", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Исчерпан дневной лимит", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Модель не ответила", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn ask(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<AiAsk>,
) -> Result<Json<AiReply>, ApiError> {
    ensure_enabled(&state)?;
    Ok(Json(
        ai_chat::ask(
            &state.db,
            &state.models().await?,
            &state.config.payload_secret,
            ctx.user_id,
            &body,
        )
        .await?,
    ))
}
