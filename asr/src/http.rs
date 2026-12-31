use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequest, Query, Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tokio::{sync::Semaphore, time::timeout};

pub const LANGUAGES: [&str; 3] = ["ru", "en", "uk"];
const MAX_BYTES: usize = 30 * 16000 * 2;
type Recognize = dyn Fn(&str, &[u8]) -> String + Send + Sync;

#[derive(Clone)]
struct Engine {
    run: Arc<Recognize>,
    slots: Arc<Semaphore>,
    active: Arc<Semaphore>,
}

#[derive(Deserialize)]
struct Params {
    lang: String,
}

#[derive(Serialize)]
struct Transcript {
    text: String,
}

pub fn router(run: Arc<Recognize>) -> Router {
    Router::new()
        .route("/ready", get(|| async { "ok" }))
        .route("/transcribe", post(transcribe))
        .layer(DefaultBodyLimit::max(MAX_BYTES))
        .layer(middleware::from_fn(deadline))
        .with_state(Engine {
            run,
            slots: Arc::new(Semaphore::new(2)),
            active: Arc::new(Semaphore::new(1)),
        })
}

async fn deadline(req: Request, next: Next) -> Response {
    let mut response = timeout(Duration::from_secs(14), next.run(req))
        .await
        .unwrap_or_else(|_| StatusCode::SERVICE_UNAVAILABLE.into_response());
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

async fn transcribe(
    State(engine): State<Engine>,
    Query(p): Query<Params>,
    request: Request,
) -> Result<Json<Transcript>, StatusCode> {
    if !LANGUAGES.contains(&p.lang.as_str())
        || request
            .headers()
            .get(header::CONTENT_TYPE)
            .is_none_or(|v| v != "application/octet-stream")
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Ограничиваем число буферов ещё до чтения тела.
    let slot = engine
        .slots
        .try_acquire_owned()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let bytes = Bytes::from_request(request, &())
        .await
        .map_err(|e| e.status())?;
    if bytes.is_empty() || !bytes.len().is_multiple_of(2) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let active = engine
        .active
        .acquire_owned()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    // При отмене HTTP-запроса вычисление продолжает удерживать оба разрешения.
    let text = tokio::task::spawn_blocking(move || {
        let _permits = (slot, active);
        (engine.run)(&p.lang, &bytes)
    })
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(Transcript { text }))
}

#[cfg(test)]
mod tests;
