//! Отчёты CSP (S1, `services::csp`): приём без входа, шум расширений не сохраняется, сводка по сигнатурам, уведомление модерации
//! о новой сигнатуре с ограничением частоты, потолок тела. Запуск: `make test-db`.

use crate::common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

impl TestApp {
    async fn report(&self, content_type: &str, body: String) -> StatusCode {
        let request = Request::builder()
            .method(Method::POST)
            .uri("/v1/public/csp-report")
            .header("content-type", content_type)
            .header("x-forwarded-for", "203.0.113.9")
            .body(Body::from(body))
            .unwrap();
        self.router.clone().oneshot(request).await.unwrap().status()
    }

    async fn csp_list(&self) -> Value {
        let r = self
            .call(
                Method::GET,
                "/v1/admin/csp-reports",
                Some(TOK_ADMIN),
                None,
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["items"].clone()
    }
}

fn legacy(blocked: &str, page: &str) -> String {
    json!({ "csp-report": {
        "document-uri": format!("https://hub.example{page}?secret=1"),
        "effective-directive": "script-src-elem",
        "blocked-uri": blocked,
        "script-sample": "alert(document.cookie)"
    }})
    .to_string()
}

#[sqlx::test]
async fn violations_are_summed_by_signature_and_new_ones_reach_moderation(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for _ in 0..3 {
        assert_eq!(
            app.report(
                "application/csp-report",
                legacy("inline", "/anime/5-steins-gate")
            )
            .await,
            StatusCode::NO_CONTENT
        );
    }
    let modern = json!([
        { "type": "csp-violation", "body": { "documentURL": "https://hub.example/diary", "effectiveDirective": "script-src-elem", "blockedURL": "https://evil.example/x.js?t=1" } },
        { "type": "csp-violation", "body": { "documentURL": "https://hub.example/diary", "effectiveDirective": "script-src-elem", "blockedURL": "chrome-extension://abc/inject.js" } }
    ]);
    assert_eq!(
        app.report("application/reports+json", modern.to_string())
            .await,
        StatusCode::NO_CONTENT
    );

    let items = app.csp_list().await;
    assert_eq!(
        items.as_array().unwrap().len(),
        2,
        "расширение не сохраняется: {items}"
    );
    let inline = items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["blocked"] == "inline")
        .unwrap();
    assert_eq!(inline["count"], 3);
    assert_eq!(inline["section"], "/anime");
    assert_eq!(inline["sample"], "alert(document.cookie)");
    let foreign = items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["blocked"] != "inline")
        .unwrap();
    assert_eq!(
        foreign["blocked"], "https://evil.example",
        "только origin, без пути и запроса"
    );
    // по одному сообщению модерации на новую сигнатуру, повторы не шумят
    assert_eq!(app.events("moderation.csp_violation").await, 2);
}

#[sqlx::test]
async fn garbage_and_oversized_reports_are_dropped_and_notices_are_capped(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert_eq!(
        app.report("application/json", "not json".into()).await,
        StatusCode::NO_CONTENT
    );
    let huge = legacy(&format!("https://x.example/{}", "a".repeat(20_000)), "/");
    assert_eq!(
        app.report("application/csp-report", huge).await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(app.csp_list().await, json!([]));

    // перебор сигнатур: сохраняются, но в чат модерации уходит не больше 20 в час
    for i in 0..25 {
        app.report(
            "application/csp-report",
            legacy(&format!("https://evil{i}.example/x.js"), "/"),
        )
        .await;
    }
    assert_eq!(app.csp_list().await.as_array().unwrap().len(), 25);
    assert_eq!(app.events("moderation.csp_violation").await, 20);
}

#[sqlx::test]
async fn the_summary_is_admin_only(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for token in [None, Some(TOK_HUB)] {
        let r = app
            .call(Method::GET, "/v1/admin/csp-reports", token, None, None)
            .await;
        assert!(
            matches!(r.status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN),
            "{token:?}: {}",
            r.status
        );
    }
}
