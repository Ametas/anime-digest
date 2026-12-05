//! Вход администратора: виджет Telegram Login бота модерации + членство в чате модерации → админская сессия (`__Host-admin`).
//! Telegram (`getMe`, `getChatMember`) заменён сервером-заглушкой. Запуск: `make test-db`.

mod common;

use axum::http::{HeaderMap, Method, StatusCode};
use common::mock::{Mock, Reply};
use common::*;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

const MOD_TOKEN: &str = "888:MOD-test-token";
const BOT_NAME: &str = "anime_moderation_bot";
const CHAT: &str = "-1001234567890";
const ADMIN_HOST: &str = "admin.example";
const ADMIN_TG: i64 = 4242;

/// Подпись виджета по описанию Telegram: пользователю отдаётся строка запроса вместе с `hash`.
fn signed_query(token: &str, state: &str, tg_id: i64, auth_date: i64) -> String {
    let mut fields = [
        ("auth_date".to_string(), auth_date.to_string()),
        ("first_name".to_string(), "Аня".to_string()),
        ("id".to_string(), tg_id.to_string()),
        ("username".to_string(), "anya".to_string()),
    ];
    fields.sort();
    let check = fields
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut mac = Hmac::<Sha256>::new_from_slice(&Sha256::digest(token.as_bytes())).unwrap();
    mac.update(check.as_bytes());
    let hash: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut query: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("{k}={}", urlencode(v)))
        .collect();
    query.push(format!("hash={hash}"));
    query.push(format!("state={state}"));
    query.join("&")
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Значение cookie из заголовков ответа (`Set-Cookie`); `None`, если такой cookie не ставили.
fn set_cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|c| c.starts_with(&format!("{name}=")))
}

fn cookie_token(headers: &HeaderMap, name: &str) -> Option<String> {
    set_cookie(headers, name)
        .and_then(|c| c.split(';').next())
        .and_then(|kv| kv.split_once('='))
        .map(|(_, v)| v.to_string())
        .filter(|v| !v.is_empty())
}

fn location(resp: &Resp) -> &str {
    resp.headers
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

fn member(status: &str) -> Reply {
    Reply::json(&format!(
        r#"{{"ok":true,"result":{{"status":"{status}"}}}}"#
    ))
}

async fn app_with_telegram(pool: PgPool, status: &str) -> (TestApp, Mock) {
    let tg = Mock::start().await;
    tg.on(
        &format!("/bot{MOD_TOKEN}/getMe"),
        vec![Reply::json(&format!(
            r#"{{"ok":true,"result":{{"username":"{BOT_NAME}"}}}}"#
        ))],
    );
    tg.on(
        &format!("/bot{MOD_TOKEN}/getChatMember"),
        vec![member(status)],
    );
    let app = TestApp::with_vars(
        pool,
        &[
            ("BOT_MODERATION_TOKEN", MOD_TOKEN),
            ("MODERATION_CHAT_ID", CHAT),
            ("TELEGRAM_API_URL", &tg.url),
        ],
    )
    .await;
    (app, tg)
}

fn marker() -> [(&'static str, &'static str); 3] {
    [
        ("x-requested-with", "anime-hub"),
        ("origin", "https://admin.example"),
        ("host", ADMIN_HOST),
    ]
}

impl TestApp {
    async fn web(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        extra: &[(&str, &str)],
        body: Option<Value>,
    ) -> Resp {
        let mut headers: Vec<(&str, &str)> = extra.to_vec();
        let cookie_line;
        if let Some(c) = cookie {
            cookie_line = c.to_string();
            headers.push(("cookie", &cookie_line));
        }
        self.call_with(method, path, None, None, body, &headers)
            .await
    }

    async fn begin_login(&self) -> String {
        let r = self
            .web(Method::GET, "/v1/auth/admin/widget", None, &[], None)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["state"].as_str().unwrap().to_string()
    }

    async fn callback(
        &self,
        state: &str,
        login_cookie: Option<&str>,
        tg_id: i64,
        auth_date: i64,
    ) -> Resp {
        let query = signed_query(MOD_TOKEN, state, tg_id, auth_date);
        let cookie = login_cookie.map(|v| format!("__Host-admin-login={v}"));
        self.web(
            Method::GET,
            &format!("/v1/auth/admin/callback?{query}"),
            cookie.as_deref(),
            &[("x-forwarded-for", "203.0.113.5")],
            None,
        )
        .await
    }

    /// Полный вход: cookie админской сессии `__Host-admin=<токен>`.
    async fn admin_sign_in(&self, tg_id: i64) -> String {
        let state = self.begin_login().await;
        let r = self.callback(&state, Some(&state), tg_id, now()).await;
        assert_eq!(
            r.status,
            StatusCode::OK,
            "вход не удался: {} {:?}",
            location(&r),
            r.body
        );
        format!(
            "__Host-admin={}",
            cookie_token(&r.headers, "__Host-admin").expect("сессия админки выдана")
        )
    }

    async fn verify(&self, cookie: Option<&str>) -> StatusCode {
        self.web(Method::GET, "/v1/auth/admin/verify", cookie, &[], None)
            .await
            .status
    }
}

// ---------- виджет ----------

#[sqlx::test]
async fn widget_config_gives_the_moderation_bot_and_an_admin_state_cookie(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let r = app
        .web(Method::GET, "/v1/auth/admin/widget", None, &[], None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["bot_username"], BOT_NAME);
    let state = r.body["state"].as_str().unwrap();
    assert_eq!(state.len(), 43);
    let cookie = set_cookie(&r.headers, "__Host-admin-login").unwrap();
    for part in ["Secure", "HttpOnly", "SameSite=Lax", "Path=/"] {
        assert!(cookie.contains(part), "{cookie}");
    }
}

#[sqlx::test]
async fn admin_login_is_off_without_the_moderation_token_or_the_chat(pool: PgPool) {
    let app = TestApp::with_vars(pool.clone(), &[("BOT_MODERATION_TOKEN", MOD_TOKEN)]).await;
    assert_eq!(
        app.web(Method::GET, "/v1/auth/admin/widget", None, &[], None)
            .await
            .status,
        StatusCode::NOT_FOUND,
        "нет чата модерации"
    );
    let app = TestApp::with_vars(pool, &[("MODERATION_CHAT_ID", CHAT)]).await;
    assert_eq!(
        app.web(Method::GET, "/v1/auth/admin/widget", None, &[], None)
            .await
            .status,
        StatusCode::NOT_FOUND,
        "нет токена бота модерации"
    );
}

// ---------- вход ----------

#[sqlx::test]
async fn a_chat_administrator_gets_a_strict_short_session_and_a_working_verify(pool: PgPool) {
    let (app, tg) = app_with_telegram(pool, "administrator").await;
    let state = app.begin_login().await;
    let r = app.callback(&state, Some(&state), ADMIN_TG, now()).await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "успех — страница с переходом, а не 303 (строгий SameSite)"
    );
    assert!(location(&r).is_empty());
    let cookie = set_cookie(&r.headers, "__Host-admin").expect("cookie админки");
    for part in [
        "Secure",
        "HttpOnly",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=28800",
    ] {
        assert!(cookie.contains(part), "{cookie} без {part}");
    }
    assert!(!cookie.contains("Domain"));
    assert!(
        set_cookie(&r.headers, "__Host-session").is_none(),
        "сессия сайта не выдаётся"
    );
    assert_eq!(
        r.headers.get("content-security-policy").unwrap(),
        "default-src 'none'"
    );
    assert_eq!(tg.count("/getChatMember"), 1);
    let session = format!(
        "__Host-admin={}",
        cookie_token(&r.headers, "__Host-admin").unwrap()
    );
    let v = app
        .web(
            Method::GET,
            "/v1/auth/admin/verify",
            Some(&session),
            &[],
            None,
        )
        .await;
    assert_eq!(v.status, StatusCode::NO_CONTENT);
    assert_eq!(v.headers.get("x-admin-id").unwrap(), &ADMIN_TG.to_string());
    // отдельного пользователя сайта вход админа не заводит
    assert_eq!(app.count("select count(*) from hub.users").await, 0);
}

#[sqlx::test]
async fn the_creator_of_the_chat_is_an_administrator_too(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "creator").await;
    app.admin_sign_in(ADMIN_TG).await;
}

#[sqlx::test]
async fn a_member_who_is_not_an_administrator_is_refused_like_a_forged_signature(pool: PgPool) {
    for status in ["member", "restricted", "left", "kicked"] {
        let (app, _tg) = app_with_telegram(pool.clone(), status).await;
        let state = app.begin_login().await;
        let r = app.callback(&state, Some(&state), 777, now()).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{status}");
        assert_eq!(location(&r), "/login/?error=signature", "{status}");
        assert!(set_cookie(&r.headers, "__Host-admin").is_none(), "{status}");
    }
}

#[sqlx::test]
async fn a_telegram_failure_or_an_error_reply_means_no_admin(pool: PgPool) {
    let tg = Mock::start().await;
    tg.on(
        &format!("/bot{MOD_TOKEN}/getMe"),
        vec![Reply::json(&format!(
            r#"{{"ok":true,"result":{{"username":"{BOT_NAME}"}}}}"#
        ))],
    );
    tg.on(
        &format!("/bot{MOD_TOKEN}/getChatMember"),
        vec![Reply::status(500)],
    );
    let app = TestApp::with_vars(
        pool.clone(),
        &[
            ("BOT_MODERATION_TOKEN", MOD_TOKEN),
            ("MODERATION_CHAT_ID", CHAT),
            ("TELEGRAM_API_URL", &tg.url),
        ],
    )
    .await;
    let state = app.begin_login().await;
    assert_eq!(
        location(&app.callback(&state, Some(&state), ADMIN_TG, now()).await),
        "/login/?error=signature"
    );
    let tg2 = Mock::start().await;
    tg2.on(
        &format!("/bot{MOD_TOKEN}/getMe"),
        vec![Reply::json(&format!(
            r#"{{"ok":true,"result":{{"username":"{BOT_NAME}"}}}}"#
        ))],
    );
    tg2.on(
        &format!("/bot{MOD_TOKEN}/getChatMember"),
        vec![Reply::json(
            r#"{"ok":false,"description":"user not found"}"#,
        )],
    );
    let app2 = TestApp::with_vars(
        pool,
        &[
            ("BOT_MODERATION_TOKEN", MOD_TOKEN),
            ("MODERATION_CHAT_ID", CHAT),
            ("TELEGRAM_API_URL", &tg2.url),
        ],
    )
    .await;
    let state = app2.begin_login().await;
    assert_eq!(
        location(&app2.callback(&state, Some(&state), ADMIN_TG, now()).await),
        "/login/?error=signature"
    );
}

#[sqlx::test]
async fn forged_expired_foreign_and_replayed_admin_logins_are_rejected(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    // подпись чужим токеном (например, бота хаба)
    let state = app.begin_login().await;
    let query = signed_query("777:HUB-test-token", &state, ADMIN_TG, now());
    let r = app
        .web(
            Method::GET,
            &format!("/v1/auth/admin/callback?{query}"),
            Some(&format!("__Host-admin-login={state}")),
            &[],
            None,
        )
        .await;
    assert_eq!(location(&r), "/login/?error=signature");
    // устаревшая подпись
    let state = app.begin_login().await;
    assert_eq!(
        location(
            &app.callback(&state, Some(&state), ADMIN_TG, now() - 3600)
                .await
        ),
        "/login/?error=expired"
    );
    // метка не совпала с cookie этого браузера
    let state = app.begin_login().await;
    assert_eq!(
        location(&app.callback(&state, Some("другая"), ADMIN_TG, now()).await),
        "/login/?error=state"
    );
    assert_eq!(
        location(&app.callback(&state, None, ADMIN_TG, now()).await),
        "/login/?error=state"
    );
    // повтор той же подписи
    let state = app.begin_login().await;
    let auth_date = now();
    assert_eq!(
        app.callback(&state, Some(&state), ADMIN_TG, auth_date)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        location(
            &app.callback(&state, Some(&state), ADMIN_TG, auth_date)
                .await
        ),
        "/login/?error=replay"
    );
}

// ---------- сессия ----------

#[sqlx::test]
async fn verify_says_404_to_everyone_without_a_live_admin_session(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    assert_eq!(app.verify(None).await, StatusCode::NOT_FOUND);
    assert_eq!(
        app.verify(Some("__Host-admin=garbage")).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.verify(Some(&format!("__Host-admin={}", "a".repeat(43))))
            .await,
        StatusCode::NOT_FOUND
    );
    // сессия обычного пользователя сайта — не админская
    let web_cookie = "__Host-session=".to_string() + &"b".repeat(43);
    assert_eq!(app.verify(Some(&web_cookie)).await, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn the_admin_session_is_short_and_lives_in_its_own_redis_space(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let cookie = app.admin_sign_in(ADMIN_TG).await;
    let token = cookie.trim_start_matches("__Host-admin=");
    let hash = anime_api::auth::session::token_hash(token);
    let mut redis = app.redis.clone();
    let prefix = &app.config.rate.prefix;
    let key = format!("{prefix}admin:s:{hash}");
    let ttl: i64 = redis::cmd("TTL")
        .arg(&key)
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!(
        (1700..=1800).contains(&ttl),
        "простой — 30 минут, а не {ttl} с"
    );
    let web_key = format!("{prefix}web:s:{hash}");
    let exists: bool = redis::cmd("EXISTS")
        .arg(&web_key)
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!(!exists, "в пространстве сайта админской сессии нет");
}

#[sqlx::test]
async fn logout_revokes_the_admin_session_and_needs_the_csrf_marker(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let cookie = app.admin_sign_in(ADMIN_TG).await;
    let blocked = app
        .web(
            Method::POST,
            "/v1/auth/admin/logout",
            Some(&cookie),
            &[("host", ADMIN_HOST)],
            None,
        )
        .await;
    assert_eq!(blocked.status, StatusCode::FORBIDDEN);
    assert_eq!(
        app.verify(Some(&cookie)).await,
        StatusCode::NO_CONTENT,
        "без метки сессия жива"
    );
    let r = app
        .web(
            Method::POST,
            "/v1/auth/admin/logout",
            Some(&cookie),
            &marker(),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let cleared = set_cookie(&r.headers, "__Host-admin").unwrap();
    assert!(cleared.contains("Max-Age=0") && cleared.contains("SameSite=Strict"));
    assert_eq!(app.verify(Some(&cookie)).await, StatusCode::NOT_FOUND);
}

// ---------- права ----------

#[sqlx::test]
async fn an_admin_session_reaches_only_admin_routes_and_a_site_session_never_does(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let admin = app.admin_sign_in(ADMIN_TG).await;
    let me = app
        .web(Method::GET, "/v1/admin/me", Some(&admin), &[], None)
        .await;
    assert_eq!(me.status, StatusCode::OK, "{:?}", me.body);
    assert_eq!(
        me.body,
        json!({"name": format!("admin:tg{ADMIN_TG}"), "telegram_id": ADMIN_TG})
    );
    // пользовательские, платёжные и модерационные маршруты админской сессии недоступны
    for (method, path) in [
        (Method::GET, "/v1/me"),
        (Method::GET, "/v1/me/diary/entries"),
        (Method::GET, "/v1/payments/subscription"),
        (Method::GET, "/v1/plans"),
    ] {
        let r = app.web(method.clone(), path, Some(&admin), &[], None).await;
        assert_eq!(
            r.status,
            StatusCode::FORBIDDEN,
            "{method} {path}: {:?}",
            r.body
        );
    }
    // сессия обычного пользователя сайта — на админские маршруты 403
    let user = app
        .call(Method::GET, "/v1/admin/me", None, None, None)
        .await;
    assert_eq!(user.status, StatusCode::UNAUTHORIZED);
    let site_cookie = "__Host-session=".to_string() + &"c".repeat(43);
    assert_eq!(
        app.web(Method::GET, "/v1/admin/me", Some(&site_cookie), &[], None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test]
async fn unsafe_admin_requests_need_the_csrf_marker_and_a_matching_origin(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let admin = app.admin_sign_in(ADMIN_TG).await;
    let body = json!({"holiday": "off", "season": "auto", "fx": true});
    let no_marker = app
        .web(
            Method::PUT,
            "/v1/admin/site/appearance",
            Some(&admin),
            &[("host", ADMIN_HOST)],
            Some(body.clone()),
        )
        .await;
    assert_eq!(no_marker.status, StatusCode::FORBIDDEN);
    let foreign = app
        .web(
            Method::PUT,
            "/v1/admin/site/appearance",
            Some(&admin),
            &[
                ("x-requested-with", "anime-hub"),
                ("origin", "https://evil.example"),
                ("host", ADMIN_HOST),
            ],
            Some(body.clone()),
        )
        .await;
    assert_eq!(foreign.status, StatusCode::FORBIDDEN);
    let ok = app
        .web(
            Method::PUT,
            "/v1/admin/site/appearance",
            Some(&admin),
            &marker(),
            Some(body),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
}

#[sqlx::test]
async fn an_admin_action_is_audited_with_who_where_and_the_request_id(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let admin = app.admin_sign_in(ADMIN_TG).await;
    let mut extra = marker().to_vec();
    extra.push(("x-forwarded-for", "198.51.100.9"));
    extra.push(("x-request-id", "req-admin-1"));
    let r = app
        .web(
            Method::PUT,
            "/v1/admin/site/appearance",
            Some(&admin),
            &extra,
            Some(json!({"holiday": "newyear", "season": "winter", "fx": false})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let (actor_id, ip, request_id): (String, Option<String>, Option<String>) = sqlx::query_as(
        "select actor_id, ip, request_id from hub.audit_log where action = 'site.appearance.put'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(actor_id, format!("admin:tg{ADMIN_TG}"));
    assert_eq!(ip.as_deref(), Some("198.51.100.9"));
    assert_eq!(request_id.as_deref(), Some("req-admin-1"));
}

#[sqlx::test]
async fn a_service_token_still_wins_over_an_admin_cookie(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let admin = app.admin_sign_in(ADMIN_TG).await;
    let r = app
        .web(
            Method::GET,
            "/v1/admin/me",
            Some(&admin),
            &[("x-service-token", TOK_ADMIN)],
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.body["telegram_id"],
        Value::Null,
        "принципал — токен, а не сессия"
    );
}
