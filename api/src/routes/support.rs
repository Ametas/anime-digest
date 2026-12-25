//! Эндпоинты поддержки (scope `support`, только бот-хаб). Текст сообщений сюда не передаётся.

use axum::{Json, extract::State, http::StatusCode};

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::support::{
        self, OpenSupportTicket, SupportPost, SupportRecipient, SupportReplyTo, SupportTicket,
    },
    state::AppState,
};

/// Открытое обращение пользователя: прежнее или новое. Вызывается на каждое сообщение, здесь же лимит на их число.
#[utoipa::path(
    post,
    path = "/v1/support/tickets",
    operation_id = "open_support_ticket",
    tag = "support",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = OpenSupportTicket,
    responses(
        (status = 200, body = SupportTicket),
        (status = 403, description = "Нужен scope support", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Поддержка не настроена", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn open(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<OpenSupportTicket>,
) -> Result<Json<SupportTicket>, ApiError> {
    Ok(Json(
        support::open(&state.db, &state.config, ctx.user_id, body.topic).await?,
    ))
}

/// Запомнить пост канала поддержки: шапку обращения или копию сообщения человека.
#[utoipa::path(
    post,
    path = "/v1/support/tickets/{id}/posts",
    operation_id = "add_support_post",
    tag = "support",
    security(("service_token" = [])),
    params(("id" = i64, Path, description = "Номер обращения")),
    request_body = SupportPost,
    responses(
        (status = 204, description = "Сохранено"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn add_post(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<SupportPost>,
) -> Result<StatusCode, ApiError> {
    support::add_post(&state.db, &state.config, id, body).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Кому передать ответ команды: человек, чьё обращение стоит за постом канала.
#[utoipa::path(
    post,
    path = "/v1/support/replies",
    operation_id = "support_recipient",
    tag = "support",
    security(("service_token" = [])),
    request_body = SupportReplyTo,
    responses(
        (status = 200, body = SupportRecipient),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Пост не относится к обращениям", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn recipient(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<SupportReplyTo>,
) -> Result<Json<SupportRecipient>, ApiError> {
    Ok(Json(
        support::recipient(&state.db, &state.config, body.message_id).await?,
    ))
}

/// Закрыть обращение.
#[utoipa::path(
    post,
    path = "/v1/support/tickets/{id}/close",
    operation_id = "close_support_ticket",
    tag = "support",
    security(("service_token" = [])),
    params(("id" = i64, Path, description = "Номер обращения")),
    responses(
        (status = 204, description = "Закрыто (или уже было закрыто)"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn close(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    support::close(&state.db, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
