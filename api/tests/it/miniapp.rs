//! Вход из миниаппа Telegram: подписанная строка запуска → та же сессия сайта.

use crate::{
    common::*,
    web_login::{HUB_TOKEN, app_with_telegram, cookie_token, now},
};
use axum::http::{Method, StatusCode};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::Sha256;
use sqlx::PgPool;

const HEADERS: [(&str, &str); 3] = [
    ("x-requested-with", "anime-hub"),
    ("origin", "https://site.example"),
    ("host", "site.example"),
];

/// Строка запуска, как её собирает и подписывает Telegram.
fn launch(token: &str, telegram_id: i64, auth_date: i64) -> String {
    let user = json!({"id": telegram_id, "first_name": "Аня"}).to_string();
    let mac = |key: &[u8], text: &[u8]| {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).unwrap();
        mac.update(text);
        mac.finalize().into_bytes()
    };
    let key = mac(b"WebAppData", token.as_bytes());
    let check = format!("auth_date={auth_date}\nquery_id=q\nuser={user}");
    let hash: String = mac(&key, check.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    url::form_urlencoded::Serializer::new(String::new())
        .append_pair("query_id", "q")
        .append_pair("user", &user)
        .append_pair("auth_date", &auth_date.to_string())
        .append_pair("hash", &hash)
        .finish()
}

impl TestApp {
    async fn launch(&self, cookie: Option<&str>, data: &str) -> Resp {
        let body = json!({ "init_data": data });
        let path = "/v1/auth/telegram/miniapp";
        self.web(Method::POST, path, cookie, &HEADERS, Some(body))
            .await
    }

    async fn whose(&self, cookie: &str) -> i64 {
        let r = self
            .web(Method::GET, "/v1/me", Some(cookie), &[], None)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["user_id"].as_i64().unwrap()
    }
}

fn session(r: &Resp) -> Option<String> {
    cookie_token(&r.headers, "__Host-session").map(|t| format!("__Host-session={t}"))
}

#[sqlx::test]
async fn opening_the_app_signs_in_and_reopening_keeps_the_session(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let first = launch(HUB_TOKEN, 700, now());
    let r = app.launch(None, &first).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let cookie = session(&r).expect("сессия");
    let me = app.whose(&cookie).await;
    assert_eq!(app.user_id(700).await, me);

    // обновление страницы: те же данные, сессия остаётся прежней
    let r = app.launch(Some(&cookie), &first).await;
    assert_eq!((r.status, session(&r)), (StatusCode::NO_CONTENT, None));
    // те же данные без сессии: кто-то их перехватил
    let r = app.launch(None, &first).await;
    assert_eq!(r.body["extra"]["reason"], "replay", "{:?}", r.body);
}

#[sqlx::test]
async fn another_telegram_account_on_the_same_phone_gets_its_own_diary(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let first = app.launch(None, &launch(HUB_TOKEN, 701, now())).await;
    let cookie = session(&first).unwrap();
    let second = app
        .launch(Some(&cookie), &launch(HUB_TOKEN, 702, now()))
        .await;
    let other = session(&second).expect("сессия второго аккаунта");
    assert_ne!(app.whose(&cookie).await, app.whose(&other).await);
}

#[sqlx::test]
async fn forged_stale_and_foreign_launches_are_refused(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    for (data, reason) in [
        (launch("999:other-bot", 703, now()), "signature"),
        (launch(HUB_TOKEN, 703, now() - 3600), "expired"),
        (launch(HUB_TOKEN, 0, now()), "malformed"),
        ("user=1".into(), "malformed"),
    ] {
        let r = app.launch(None, &data).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{reason}");
        assert_eq!(r.body["extra"]["reason"], reason);
        assert!(session(&r).is_none());
    }
    // форма с чужого сайта
    let body = json!({ "init_data": launch(HUB_TOKEN, 703, now()) });
    let headers = [("origin", "https://evil.example"), ("host", "site.example")];
    let path = "/v1/auth/telegram/miniapp";
    let r = app
        .web(Method::POST, path, None, &headers, Some(body))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}
