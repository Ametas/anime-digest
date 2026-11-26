use axum::{
    extract::Request,
    http::{HeaderName, HeaderValue},
    middleware::Next,
    response::Response,
};
use uuid::Uuid;

use crate::error::REQUEST_ID;

pub const REQUEST_ID_HEADER: &str = "x-request-id";

/// Принимаем идентификатор от вызывающего, если он безопасен для логов, иначе выдаём свой.
fn acceptable(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Внешний слой: кладёт `X-Request-Id` в заголовки запроса (его увидит трассировка), в task-local (его увидят ошибки)
/// и в ответ.
pub async fn request_id(mut req: Request, next: Next) -> Response {
    let id = req
        .headers()
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|v| acceptable(v))
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().simple().to_string());
    let value = HeaderValue::from_str(&id).expect("validated request id");
    req.headers_mut()
        .insert(HeaderName::from_static(REQUEST_ID_HEADER), value.clone());
    let mut response = REQUEST_ID.scope(id, next.run(req)).await;
    response
        .headers_mut()
        .insert(HeaderName::from_static(REQUEST_ID_HEADER), value);
    response
}
