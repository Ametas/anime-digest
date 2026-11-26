use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;
use utoipa::{OpenApi, ToSchema};

use crate::{
    auth::{Caller, TelegramUser, service_auth},
    error::{ApiError, ErrorBody},
    events,
    openapi::ApiDoc,
    state::AppState,
};

pub fn router(state: AppState) -> Router {
    let v1 = Router::new()
        .route("/ping", get(ping))
        .route("/events/test", post(test_event))
        .layer(middleware::from_fn_with_state(
            state.service_tokens.clone(),
            service_auth,
        ));

    Router::new()
        .route("/health", get(health))
        .route("/openapi.json", get(openapi_json))
        .nest("/v1", v1)
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|req: &axum::http::Request<_>| {
                    tracing::info_span!(
                        "http",
                        method = %req.method(),
                        path = %req.uri().path(),
                        service = tracing::field::Empty,
                    )
                })
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .with_state(state)
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthStatus {
    /// `ok` или `degraded`.
    pub status: String,
    pub database: bool,
    pub redis: bool,
}

/// Liveness + readiness: приложение живо, база и Redis отвечают.
#[utoipa::path(
    get,
    path = "/health",
    tag = "system",
    responses(
        (status = 200, description = "Всё в порядке", body = HealthStatus),
        (status = 503, description = "Зависимость недоступна", body = HealthStatus),
    )
)]
pub async fn health(State(state): State<AppState>) -> Response {
    let database = sqlx::query("SELECT 1").execute(&state.db).await.is_ok();
    let redis = {
        let mut conn = state.redis.clone();
        redis::cmd("PING")
            .query_async::<String>(&mut conn)
            .await
            .is_ok()
    };
    let ok = database && redis;
    let body = HealthStatus {
        status: if ok { "ok" } else { "degraded" }.to_string(),
        database,
        redis,
    };
    let status = if ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(body)).into_response()
}

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Pong {
    pub pong: bool,
    /// Имя сервиса, определённое по `X-Service-Token`.
    pub service: String,
    /// id пользователя в БД (заглушка для проверки цепочки api → postgres).
    pub user_id: i64,
}

/// Сквозная проверка бот → API → БД. Создаёт пользователя по `X-Telegram-Id`, если его ещё нет.
#[utoipa::path(
    get,
    path = "/v1/ping",
    tag = "system",
    security(("service_token" = [])),
    params(
        ("X-Telegram-Id" = i64, Header, description = "telegram_id пользователя"),
    ),
    responses(
        (status = 200, description = "pong", body = Pong),
        (status = 400, description = "Нет X-Telegram-Id", body = ErrorBody),
        (status = 401, description = "Нет или неверный X-Service-Token", body = ErrorBody),
    )
)]
pub async fn ping(
    State(state): State<AppState>,
    Caller(service): Caller,
    TelegramUser(telegram_id): TelegramUser,
) -> Result<Json<Pong>, ApiError> {
    let user_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (telegram_id) VALUES ($1)
         ON CONFLICT (telegram_id) DO UPDATE SET telegram_id = EXCLUDED.telegram_id
         RETURNING id",
    )
    .bind(telegram_id)
    .fetch_one(&state.db)
    .await
    .map_err(ApiError::internal)?;
    tracing::info!(%service, telegram_id, user_id, "ping");
    Ok(Json(Pong {
        pong: true,
        service,
        user_id,
    }))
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

/// Кладёт тестовое событие в Redis Stream для указанного бота.
#[utoipa::path(
    post,
    path = "/v1/events/test",
    tag = "system",
    security(("service_token" = [])),
    request_body = TestEventRequest,
    responses(
        (status = 200, description = "Событие опубликовано", body = TestEventAccepted),
        (status = 401, description = "Нет или неверный X-Service-Token", body = ErrorBody),
    )
)]
pub async fn test_event(
    State(state): State<AppState>,
    Caller(service): Caller,
    Json(req): Json<TestEventRequest>,
) -> Result<Json<TestEventAccepted>, ApiError> {
    let mut redis = state.redis.clone();
    let payload = serde_json::json!({ "from": service, "text": "hello from api" });
    let id = events::publish(
        &mut redis,
        &state.events_stream,
        &req.target,
        "test.ping",
        &payload,
    )
    .await
    .map_err(ApiError::internal)?;
    tracing::info!(%service, target = %req.target, %id, "test event published");
    Ok(Json(TestEventAccepted { id }))
}
