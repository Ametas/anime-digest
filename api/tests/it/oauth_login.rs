//! Вход через Google и Discord и привязка способов входа (`docs/logins.md`). Сервисы заменяет заглушка: обмен кода и профиль.

use std::sync::Mutex;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    common::{
        mock::{Mock, Reply},
        *,
    },
    web_login::{HUB_TOKEN, assert_rejected, cookie_token, now, signed_fields},
};

pub const MARK: (&str, &str) = ("x-requested-with", "anime-hub");

pub async fn rig(pool: PgPool) -> (TestApp, Mock) {
    let mock = Mock::start().await;
    let app = TestApp::with_vars(
        pool,
        &[
            ("BOT_HUB_TOKEN", HUB_TOKEN),
            ("SITE_PUBLIC_URL", "https://site.example"),
            ("OAUTH_BASE_URL", &mock.url),
            ("OAUTH_GOOGLE_CLIENT_ID", "google-id"),
            ("OAUTH_GOOGLE_CLIENT_SECRET", "google-secret"),
            ("OAUTH_DISCORD_CLIENT_ID", "discord-id"),
            ("OAUTH_DISCORD_CLIENT_SECRET", "discord-secret"),
        ],
    )
    .await;
    (app, mock)
}

/// Google подтвердит, что это человек с номером `sub`.
pub fn google_is(mock: &Mock, sub: &str) {
    mock.inner.routes.lock().unwrap().clear();
    mock.on(
        "POST /token",
        vec![Reply::json(
            r#"{"access_token":"at","token_type":"Bearer"}"#,
        )],
    );
    let person = json!({ "sub": sub, "given_name": "Anna", "family_name": "Hidden" });
    mock.on("GET /v1/userinfo", vec![Reply::json(&person.to_string())]);
}

fn query(url: &str, key: &str) -> String {
    reqwest::Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}

struct Started {
    url: String,
    state: String,
}

async fn start(app: &TestApp, provider: &str, session: Option<&str>) -> Started {
    let cookie = session.map(|s| format!("__Host-session={s}"));
    let body = json!({ "language": "en", "link": session.is_some() });
    let path = format!("/v1/auth/oauth/{provider}/start");
    let r = app
        .web(Method::POST, &path, cookie.as_deref(), &[MARK], Some(body))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let url = r.body["url"].as_str().unwrap().to_string();
    let state = query(&url, "state");
    assert_eq!(
        cookie_token(&r.headers, "__Host-oauth").as_deref(),
        Some(state.as_str())
    );
    Started { url, state }
}

async fn finish(app: &TestApp, state: &str, label: &str, session: Option<&str>) -> Resp {
    let mut cookie = format!("__Host-oauth={label}");
    if let Some(s) = session {
        cookie.push_str(&format!("; __Host-session={s}"));
    }
    let body = json!({ "state": state, "code": "one-time-code" });
    app.web(
        Method::POST,
        "/v1/auth/oauth/finish",
        Some(&cookie),
        &[MARK],
        Some(body),
    )
    .await
}

/// Вход через Google целиком; возвращает сессию.
pub async fn google_login(app: &TestApp, mock: &Mock, sub: &str) -> String {
    google_is(mock, sub);
    let s = start(app, "google", None).await;
    let r = finish(app, &s.state, &s.state, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    cookie_token(&r.headers, "__Host-session").unwrap()
}

pub async fn link_google(app: &TestApp, session: &str) -> Resp {
    let s = start(app, "google", Some(session)).await;
    finish(app, &s.state, &s.state, Some(session)).await
}

pub async fn telegram(app: &TestApp, path: &str, tg_id: i64, session: Option<&str>) -> Resp {
    let state = app.begin_login().await;
    let mut cookie = format!("__Host-login={state}");
    if let Some(s) = session {
        cookie.push_str(&format!("; __Host-session={s}"));
    }
    // у каждого входа своё время, иначе подпись совпадёт с уже использованной. Разницы с часами мало: между двумя входами может начаться новая секунда
    static USED: Mutex<i64> = Mutex::new(i64::MAX);
    let at = {
        let mut last = USED.lock().unwrap();
        *last = now().min(*last - 1);
        *last
    };
    let body = json!({ "state": state, "fields": signed_fields(HUB_TOKEN, tg_id, at) });
    app.web(Method::POST, path, Some(&cookie), &[MARK], Some(body))
        .await
}

pub async fn telegram_login(app: &TestApp, tg_id: i64) -> String {
    let r = telegram(app, "/v1/auth/telegram/login", tg_id, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    cookie_token(&r.headers, "__Host-session").unwrap()
}

pub async fn get(app: &TestApp, path: &str, session: &str) -> Resp {
    let cookie = format!("__Host-session={session}");
    app.web(Method::GET, path, Some(&cookie), &[], None).await
}

pub async fn me(app: &TestApp, session: &str) -> Value {
    let r = get(app, "/v1/me", session).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

pub async fn providers_of(app: &TestApp, session: &str) -> Vec<(String, bool)> {
    let r = get(app, "/v1/me/logins", session).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["provider"].as_str().unwrap().to_string(),
                l["removable"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn google_opens_an_account_and_the_next_login_finds_it(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    google_is(&mock, "108");
    let s = start(&app, "google", None).await;
    assert!(s.url.starts_with("https://accounts.google.com/"));
    assert_eq!(
        query(&s.url, "redirect_uri"),
        "https://site.example/login.html"
    );
    let r = finish(&app, &s.state, &s.state, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let first = cookie_token(&r.headers, "__Host-session").unwrap();

    let profile = me(&app, &first).await;
    assert_eq!(profile["display_name"], "Anna", "фамилию не показываем");
    assert_eq!(profile["language"], "en", "язык страницы входа");
    // обмен кода несёт секрет PKCE, а не его отпечаток из адреса
    let exchange = mock.seen().into_iter().find(|s| s.path == "/token");
    let exchange = exchange.unwrap().body;
    assert!(exchange.contains("code=one-time-code") && exchange.contains("code_verifier="));
    assert!(!exchange.contains(&query(&s.url, "code_challenge")));

    let again = google_login(&app, &mock, "108").await;
    assert_eq!(me(&app, &again).await["user_id"], profile["user_id"]);
    let other = google_login(&app, &mock, "109").await;
    assert_ne!(me(&app, &other).await["user_id"], profile["user_id"]);
    assert_eq!(
        providers_of(&app, &first).await,
        [("google".to_string(), false)]
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn a_return_works_once_and_only_in_the_browser_that_started_it(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    google_is(&mock, "108");
    let s = start(&app, "google", None).await;
    let foreign = start(&app, "google", None).await;
    assert_rejected(&finish(&app, &s.state, &foreign.state, None).await, "state");
    assert_eq!(mock.count("/token"), 0, "чужую метку сервису не носим");
    assert_eq!(
        finish(&app, &s.state, &s.state, None).await.status,
        StatusCode::NO_CONTENT
    );
    assert_rejected(&finish(&app, &s.state, &s.state, None).await, "state");
}

#[sqlx::test(migrations = "./migrations")]
async fn refusals_of_the_service_are_told_apart(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    let refused = Reply {
        body: br#"{"error":"invalid_grant"}"#.to_vec(),
        ..Reply::status(400)
    };
    mock.on("POST /token", vec![refused, Reply::status(503)]);
    for reason in ["expired", "provider"] {
        let s = start(&app, "google", None).await;
        assert_rejected(&finish(&app, &s.state, &s.state, None).await, reason);
    }
    let users: i64 = sqlx::query_scalar("select count(*) from hub.users")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(users, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_linked_google_opens_the_telegram_account(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    let telegram = telegram_login(&app, 42).await;
    let user = me(&app, &telegram).await["user_id"].clone();
    google_is(&mock, "108");
    let r = link_google(&app, &telegram).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let through_google = google_login(&app, &mock, "108").await;
    assert_eq!(me(&app, &through_google).await["user_id"], user);
    let linked = [
        ("telegram".to_string(), false),
        ("google".to_string(), true),
    ];
    assert_eq!(providers_of(&app, &telegram).await, linked);

    // второй Google к тому же аккаунту не привязать
    google_is(&mock, "109");
    assert_rejected(&link_google(&app, &telegram).await, "another");

    let cookie = format!("__Host-session={telegram}");
    let remove = async |provider: &str| {
        let path = format!("/v1/me/logins/{provider}");
        app.web(Method::DELETE, &path, Some(&cookie), &[MARK], None)
            .await
            .status
    };
    assert_eq!(remove("telegram").await, StatusCode::CONFLICT);
    assert_eq!(remove("google").await, StatusCode::OK);
    assert_eq!(remove("google").await, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "./migrations")]
async fn linking_telegram_gives_the_bot_the_same_diary(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    let google = google_login(&app, &mock, "108").await;
    let user = me(&app, &google).await["user_id"].clone();
    let reach = async |session: &str| {
        get(&app, "/v1/me/notify/settings", session).await.body["bot_reachable"].clone()
    };
    assert_eq!(reach(&google).await, "not_linked");
    let r = telegram(&app, "/v1/auth/telegram/link", 42, Some(&google)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let fresh = cookie_token(&r.headers, "__Host-session").unwrap();
    assert_eq!(me(&app, &fresh).await["user_id"], user);
    assert_eq!(reach(&fresh).await, "never_started");
    assert_eq!(
        get(&app, "/v1/me", &google).await.status,
        StatusCode::UNAUTHORIZED,
        "прежняя сессия отозвана"
    );
    // бот приходит с Telegram id и попадает в тот же аккаунт
    let bot = app
        .call(Method::GET, "/v1/me", Some(TOK_DIARY), Some(42), None)
        .await;
    assert_eq!(bot.body["user_id"], user);
}

#[sqlx::test(migrations = "./migrations")]
async fn someone_elses_login_is_not_taken_over(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    let google = google_login(&app, &mock, "108").await;
    let telegram_user = telegram_login(&app, 42).await;
    // сама привязка чужого не отнимает: только предлагает слить аккаунты (`account_merge`)
    assert_rejected(&link_google(&app, &telegram_user).await, "merge");
    let r = telegram(&app, "/v1/auth/telegram/link", 42, Some(&google)).await;
    assert_rejected(&r, "merge");
    assert_eq!(providers_of(&app, &google).await.len(), 1);
    assert_eq!(providers_of(&app, &telegram_user).await.len(), 1);

    // привязку начал один, а закончить пытается другой человек в том же браузере
    google_is(&mock, "200");
    let s = start(&app, "google", Some(&telegram_user)).await;
    let r = finish(&app, &s.state, &s.state, Some(&google)).await;
    assert_rejected(&r, "session");
    assert_rejected(&finish(&app, &s.state, &s.state, None).await, "state");
    let r = telegram(&app, "/v1/auth/telegram/link", 43, None).await;
    assert_rejected(&r, "session");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_blocked_person_cannot_enter_through_another_service(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    google_login(&app, &mock, "108").await;
    sqlx::query("update hub.users set status = 'blocked'")
        .execute(&app.pool)
        .await
        .unwrap();
    let s = start(&app, "google", None).await;
    assert_rejected(&finish(&app, &s.state, &s.state, None).await, "disabled");
}

#[sqlx::test(migrations = "./migrations")]
async fn an_account_without_telegram_has_no_admin_access(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    let google = google_login(&app, &mock, "108").await;
    let status = get(&app, "/v1/auth/access/status", &google).await.status;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let first_screen = get(&app, "/v1/me?start=true", &google).await;
    assert_eq!(first_screen.status, StatusCode::OK);
    assert_eq!(first_screen.body["start"]["access"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn only_configured_services_are_offered(pool: PgPool) {
    let list = async |app: &TestApp| {
        app.web(Method::GET, "/v1/auth/providers", None, &[], None)
            .await
            .body["items"]
            .clone()
    };
    let (app, _mock) = rig(pool.clone()).await;
    assert_eq!(list(&app).await, json!(["google", "discord"]));
    // ключи есть, а адреса сайта нет: возвращать человека некуда
    let keys = [
        ("OAUTH_GOOGLE_CLIENT_ID", "a"),
        ("OAUTH_GOOGLE_CLIENT_SECRET", "b"),
    ];
    let app = TestApp::with_vars(pool, &keys).await;
    assert_eq!(list(&app).await, json!([]));
    let r = app
        .web(
            Method::POST,
            "/v1/auth/oauth/google/start",
            None,
            &[MARK],
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

/// В админке человек без Telegram виден, и с ним можно всё то же: карточка, подписка, награды, блокировка.
#[sqlx::test]
async fn the_admin_panel_works_with_an_account_without_telegram(pool: PgPool) {
    let (app, mock) = rig(pool).await;
    let session = google_login(&app, &mock, "g-admin").await;
    me(&app, &session).await;
    let uid: i64 =
        sqlx::query_scalar("select user_id from hub.identities where external_id = 'g-admin'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let key = -uid;
    let admin = |method: Method, path: String, body: Option<Value>| {
        let app = &app;
        async move { app.call(method, &path, Some(TOK_ADMIN), None, body).await }
    };

    let list = admin(Method::GET, "/v1/admin/users?q=anna".into(), None).await;
    let row = &list.body["items"][0];
    assert_eq!(
        (&row["key"], &row["telegram_id"]),
        (&json!(key), &json!(null))
    );
    assert_eq!(list.body["counts"]["all"], 1);

    let card = format!("/v1/admin/users/{key}");
    let r = admin(Method::GET, card.clone(), None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["user_id"], uid);
    assert_eq!(r.body["logins"], json!(["google"]));

    let grant = json!({ "plan_code": "pro", "days": 30, "reason": "подарок" });
    let r = admin(
        Method::POST,
        format!("{card}/subscriptions"),
        Some(grant.clone()),
    )
    .await;
    assert!(r.status.is_success(), "{:?}", r.body);
    let r = admin(Method::GET, card.clone(), None).await;
    assert_eq!(r.body["plan"]["code"], "pro");
    let awards = format!("{card}/achievements?today=2027-01-01");
    let r = admin(Method::GET, awards, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);

    let reason = json!({ "reason": "спам" });
    let r = admin(Method::POST, format!("{card}/block"), Some(reason.clone())).await;
    assert_eq!(r.body["status"], "blocked", "{:?}", r.body);
    assert_eq!(
        get(&app, "/v1/me", &session).await.status,
        StatusCode::UNAUTHORIZED
    );

    // у аккаунта с Telegram один ключ — Telegram id; несуществующий номер никого не создаёт
    let with_telegram = app.user_id(9201).await;
    for key in [-with_telegram, -999_999] {
        let path = format!("/v1/admin/users/{key}/subscriptions");
        let r = admin(Method::POST, path, Some(grant.clone())).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    }
}
