//! Авторизация.
//!
//! * сервис → API: заголовок `X-Service-Token`, у каждого бота свой токен ([`service_auth`]);
//! * пользователь передаётся как `telegram_id` в заголовке `X-Telegram-Id` ([`TelegramUser`]);
//! * вход пользователя с сайта — заглушка в [`web`].

pub mod web;

use std::sync::Arc;

use axum::{
    extract::{FromRequestParts, Request, State},
    http::request::Parts,
    middleware::Next,
    response::Response,
};
use subtle::ConstantTimeEq;

use crate::error::ApiError;

pub const SERVICE_TOKEN_HEADER: &str = "x-service-token";
pub const TELEGRAM_ID_HEADER: &str = "x-telegram-id";

/// Реестр токенов: имя сервиса (нижний регистр) → токен.
#[derive(Debug, Clone)]
pub struct ServiceTokens(Arc<Vec<(String, String)>>);

impl ServiceTokens {
    pub fn new(tokens: Vec<(String, String)>) -> Self {
        Self(Arc::new(tokens))
    }

    /// Имя сервиса по токену. Сравнение за постоянное время, без раннего выхода.
    pub fn authenticate(&self, token: &str) -> Option<&str> {
        let mut found = None;
        for (name, expected) in self.0.iter() {
            if bool::from(expected.as_bytes().ct_eq(token.as_bytes())) {
                found = Some(name.as_str());
            }
        }
        found
    }
}

/// Вызывающий сервис, положенный middleware в extensions запроса.
#[derive(Debug, Clone)]
pub struct Caller(pub String);

impl<S: Send + Sync> FromRequestParts<S> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Caller>()
            .cloned()
            .ok_or(ApiError::Unauthorized)
    }
}

/// Middleware: пропускает запрос только с валидным `X-Service-Token`.
pub async fn service_auth(
    State(tokens): State<ServiceTokens>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = req
        .headers()
        .get(SERVICE_TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or(ApiError::Unauthorized)?;
    let service = tokens
        .authenticate(token)
        .ok_or(ApiError::Unauthorized)?
        .to_string();
    tracing::Span::current().record("service", service.as_str());
    tracing::Span::current().record("service", service.as_str());
    req.extensions_mut().insert(Caller(service));
    Ok(next.run(req).await)
}

/// Пользователь Telegram из заголовка `X-Telegram-Id` (его проставляет бот).
#[derive(Debug, Clone, Copy)]
pub struct TelegramUser(pub i64);

impl<S: Send + Sync> FromRequestParts<S> for TelegramUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .headers
            .get(TELEGRAM_ID_HEADER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<i64>().ok())
            .map(TelegramUser)
            .ok_or_else(|| ApiError::BadRequest(format!("header {TELEGRAM_ID_HEADER} is required")))
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        body::Body,
        http::{Request, StatusCode},
        middleware,
        routing::get,
    };
    use tower::ServiceExt;

    use super::*;

    fn app() -> Router {
        let tokens = ServiceTokens::new(vec![
            ("announcer".into(), "secret-a".into()),
            ("subs".into(), "secret-b".into()),
        ]);
        Router::new()
            .route("/who", get(|Caller(name): Caller| async move { name }))
            .layer(middleware::from_fn_with_state(tokens, service_auth))
    }

    async fn call(token: Option<&str>) -> (StatusCode, String) {
        let mut req = Request::builder().uri("/who");
        if let Some(t) = token {
            req = req.header(SERVICE_TOKEN_HEADER, t);
        }
        let resp = app()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        let body = http_body_util::BodyExt::collect(resp.into_body())
            .await
            .unwrap()
            .to_bytes();
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    #[tokio::test]
    async fn valid_token_identifies_service() {
        assert_eq!(
            call(Some("secret-b")).await,
            (StatusCode::OK, "subs".to_string())
        );
    }

    #[tokio::test]
    async fn missing_or_wrong_token_is_rejected() {
        assert_eq!(call(None).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(call(Some("nope")).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(call(Some("")).await.0, StatusCode::UNAUTHORIZED);
    }
}
