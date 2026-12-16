//! Заголовки безопасности ответов API: на успехе, на ошибке, на 404 и на служебных путях. Запуск: `make test-db`.

use crate::common;

use axum::http::{Method, StatusCode};
use common::*;
use sqlx::PgPool;

fn assert_hardened(r: &Resp, what: &str) {
    let h = |name: &str| {
        r.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    assert_eq!(h("x-content-type-options"), "nosniff", "{what}");
    assert_eq!(
        h("content-security-policy"),
        "default-src 'none'; frame-ancestors 'none'",
        "{what}"
    );
    assert_eq!(h("x-frame-options"), "DENY", "{what}");
    assert_eq!(h("referrer-policy"), "no-referrer", "{what}");
    assert_eq!(h("cross-origin-resource-policy"), "same-origin", "{what}");
}

#[sqlx::test]
async fn every_api_response_carries_the_hardening_headers(pool: PgPool) {
    let app = TestApp::new(pool).await;
    // успех
    let r = app.call(Method::GET, "/health", None, None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_hardened(&r, "/health");
    // ответ с телом и с ошибкой авторизации
    let r = app
        .call(Method::GET, "/v1/ping", Some(TOK_DIARY), None, None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_hardened(&r, "/v1/ping");
    let r = app.call(Method::GET, "/v1/me", None, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_hardened(&r, "401");
    // несуществующий путь и спецификация
    let r = app
        .call(Method::GET, "/v1/nothing-here", None, None, None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_hardened(&r, "404");
    let r = app
        .call(Method::GET, "/openapi.json", None, None, None)
        .await;
    assert_hardened(&r, "/openapi.json");
}

#[sqlx::test]
async fn error_bodies_are_json_and_never_html(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app.call(Method::GET, "/v1/me", None, None, None).await;
    let ct = r
        .headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        ct.starts_with("application/problem+json") || ct.starts_with("application/json"),
        "{ct}"
    );
    // чужой текст в пути не отражается в ответе: нет «отражённого» содержимого
    let r = app
        .call(
            Method::GET,
            "/v1/%3Cscript%3Ealert(1)%3C/script%3E",
            None,
            None,
            None,
        )
        .await;
    assert!(!r.body.to_string().contains("<script>"), "{:?}", r.body);
}
