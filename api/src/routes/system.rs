//! Служебные эндпоинты: живость, готовность, спецификация, проверка связи, тестовое событие.

use axum::{Extension, Json, extract::State, http::StatusCode, response::IntoResponse};
use serde::{Deserialize, Serialize};
use utoipa::{OpenApi, ToSchema};

use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    events,
    http::extract::ApiJson,
    openapi::ApiDoc,
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    /// Всегда `ok`: процесс жив.
    pub status: String,
}

/// Живость: процесс отвечает. Зависимости не проверяются (для этого `/ready`).
#[utoipa::path(get, path = "/health", tag = "system", responses((status = 200, body = Health)))]
pub async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".into(),
    })
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Ready {
    /// `ok` или `degraded`.
    pub status: String,
    pub database: bool,
    pub redis: bool,
}

/// Готовность: база и Redis отвечают.
#[utoipa::path(
    get,
    path = "/ready",
    tag = "system",
    responses((status = 200, description = "Готов", body = Ready), (status = 503, description = "Зависимость недоступна", body = Ready))
)]
pub async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    let database = sqlx::query("SELECT 1").execute(&state.db).await.is_ok();
    let redis = {
        let mut conn = state.redis.clone();
        redis::cmd("PING")
            .query_async::<String>(&mut conn)
            .await
            .is_ok()
    };
    let ok = database && redis;
    let body = Ready {
        status: if ok { "ok" } else { "degraded" }.to_string(),
        database,
        redis,
    };
    (
        if ok {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        },
        Json(body),
    )
}

pub async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Pong {
    pub pong: bool,
    /// Имя сервиса по `X-Service-Token`.
    pub service: String,
    /// Права токена: `bot`, `payments`, `admin`.
    pub scopes: Vec<String>,
}

/// Проверка связи бота с API (без пользователя).
#[utoipa::path(
    get,
    path = "/v1/ping",
    tag = "system",
    security(("service_token" = [])),
    responses(
        (status = 200, body = Pong),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn ping(Extension(principal): Extension<Principal>) -> Json<Pong> {
    Json(Pong {
        pong: true,
        scopes: principal
            .scopes
            .iter()
            .map(|s| s.as_str().to_string())
            .collect(),
        service: principal.name,
    })
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TestEventRequest {
    /// Имя бота-получателя (`announcer`, `subs`, ...) или `*` для всех.
    pub target: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TestEventAccepted {
    /// id записи в Redis Stream.
    pub id: String,
}

/// Кладёт тестовое событие в адресный Redis Stream `events` (проверка цепочки API → бот).
#[utoipa::path(
    post,
    path = "/v1/events/test",
    tag = "system",
    security(("service_token" = [])),
    request_body = TestEventRequest,
    responses(
        (status = 200, body = TestEventAccepted),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn test_event(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiJson(req): ApiJson<TestEventRequest>,
) -> Result<Json<TestEventAccepted>, ApiError> {
    let mut redis = state.redis.clone();
    let payload = serde_json::json!({ "from": principal.name, "text": "hello from api" });
    let id = events::publish(
        &mut redis,
        &state.config.events_stream,
        &req.target,
        "test.ping",
        &payload,
    )
    .await
    .map_err(ApiError::internal)?;
    tracing::info!(service = %principal.name, target = %req.target, %id, "test event published");
    Ok(Json(TestEventAccepted { id }))
}
