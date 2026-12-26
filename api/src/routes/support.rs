//! Эндпоинты поддержки (scope `support`, только бот-хаб). Текст сообщений сюда не передаётся.

use axum::{Json, extract::State, http::StatusCode};

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::support::{
        self, PutSupportStatus, PutSupportTopic, SupportAnswer, SupportPost, SupportRecipient,
        SupportThread,
    },
    state::AppState,
};

/// Человек пишет в поддержку: состояние разговора, его топик и сведения для карточки. Вызывается на каждое сообщение, здесь же лимит на их число.
#[utoipa::path(
    post,
    path = "/v1/support/messages",
    operation_id = "support_message",
    tag = "support",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = SupportThread),
        (status = 403, description = "Нужен scope support", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn message(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<SupportThread>, ApiError> {
    Ok(Json(
        support::incoming(&state.db, &state.config, ctx.user_id).await?,
    ))
}

/// Запомнить топик, созданный для человека.
#[utoipa::path(
    put,
    path = "/v1/support/topic",
    operation_id = "put_support_topic",
    tag = "support",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PutSupportTopic,
    responses(
        (status = 204, description = "Сохранено"),
        (status = 403, description = "Нужен scope support", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),

    )
)]
pub async fn put_topic(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<PutSupportTopic>,
) -> Result<StatusCode, ApiError> {
    support::put_topic(&state.db, &state.config, ctx.user_id, body.topic_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Запомнить копию сообщения человека в топике: ответ на неё вернётся человеку цитатой.
#[utoipa::path(
    post,
    path = "/v1/support/posts",
    operation_id = "add_support_post",
    tag = "support",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = SupportPost,
    responses(
        (status = 204, description = "Сохранено"),
        (status = 403, description = "Нужен scope support", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),

    )
)]
pub async fn add_post(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<SupportPost>,
) -> Result<StatusCode, ApiError> {
    support::add_post(&state.db, &state.config, ctx.user_id, body).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Кому передать сообщение команды: по топику, а без него — по сообщению, на которое ответили.
#[utoipa::path(
    post,
    path = "/v1/support/answers",
    operation_id = "support_recipient",
    tag = "support",
    security(("service_token" = [])),
    request_body = SupportAnswer,
    responses(
        (status = 200, body = SupportRecipient),
        (status = 403, description = "Нужен scope support", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),

    )
)]
pub async fn recipient(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<SupportAnswer>,
) -> Result<Json<SupportRecipient>, ApiError> {
    Ok(Json(
        support::recipient(&state.db, &state.config, body).await?,
    ))
}

/// Закрыть разговор, отметить человека как спам или вернуть его.
#[utoipa::path(
    put,
    path = "/v1/support/topics/{topic_id}/status",
    operation_id = "put_support_status",
    tag = "support",
    security(("service_token" = [])),
    params(("topic_id" = i64, Path, description = "Топик человека")),
    request_body = PutSupportStatus,
    responses(
        (status = 204, description = "Сохранено"),
        (status = 403, description = "Нужен scope support", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),

    )
)]
pub async fn put_status(
    State(state): State<AppState>,
    ApiPath(topic_id): ApiPath<i64>,
    ApiJson(body): ApiJson<PutSupportStatus>,
) -> Result<StatusCode, ApiError> {
    support::put_status(&state.db, &state.config, topic_id, body.status).await?;
    Ok(StatusCode::NO_CONTENT)
}
