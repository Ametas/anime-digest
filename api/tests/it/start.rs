//! Первый экран сайта одним запросом: `GET /v1/me?start=true`. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::admin_session::*;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const USER_TG: i64 = 4343;

async fn read(app: &TestApp, path: &str, site: &str) -> Resp {
    app.session_call(Method::GET, path, Some(site), &[], None)
        .await
}

async fn start(app: &TestApp, site: &str) -> Value {
    let r = read(app, "/v1/me?start=true", site).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["start"].clone()
}

#[sqlx::test]
async fn start_repeats_what_the_separate_requests_answer(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "member").await;
    let site = app.site_sign_in(USER_TG).await;
    let got = start(&app, &site).await;
    for (part, path) in [
        ("entitlements", "/v1/me/entitlements"),
        ("appearance", "/v1/site/appearance"),
        ("diary_settings", "/v1/me/diary/settings"),
        ("list_view", "/v1/me/diary/list-view"),
    ] {
        let one = read(&app, path, &site).await;
        assert_eq!(one.status, StatusCode::OK, "{path}");
        assert_eq!(got[part], one.body, "{part}");
    }
    // без флага ответ прежний: ботам и настройкам лишнее не считаем
    let plain = read(&app, "/v1/me", &site).await;
    assert_eq!(plain.body.get("start"), None);
    // без сессии отвечает как обычно
    let r = app
        .session_call(Method::GET, "/v1/me?start=true", None, &[], None)
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

/// Профиля ждёт весь экран, поэтому про админа отвечаем, только если ответ уже есть: Telegram ради него не спрашиваем.
#[sqlx::test]
async fn start_tells_about_admin_access_only_when_the_answer_is_at_hand(pool: PgPool) {
    for (status, want) in [
        ("administrator", json!({ "passkeys": 0, "elevated": false })),
        ("member", Value::Null),
    ] {
        let (app, _tg) = app_with_telegram(pool.clone(), status).await;
        let site = app.site_sign_in(USER_TG).await;
        assert_eq!(start(&app, &site).await.get("access"), None, "{status}");
        read(&app, "/v1/auth/access/status", &site).await;
        assert_eq!(
            start(&app, &site).await.get("access"),
            Some(&want),
            "{status}"
        );
    }
    // админка не настроена: админов нет ни у кого
    let app = TestApp::with_vars(pool, &[("BOT_HUB_TOKEN", HUB_TOKEN)]).await;
    let site = app.site_sign_in(USER_TG).await;
    assert_eq!(start(&app, &site).await.get("access"), Some(&Value::Null));
}

/// JIT на наших запросах только вредит (подбор: 2,6 с компиляции при 0,3 с работы), поэтому соединения приложения его выключают.
#[sqlx::test]
async fn application_connections_run_without_jit(_pool: PgPool) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let db = anime_api::db::connect(&url, 1).await.unwrap();
    let jit: String = sqlx::query_scalar("show jit").fetch_one(&db).await.unwrap();
    assert_eq!(jit, "off");
}
