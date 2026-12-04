//! Вход пользователя на сайт: виджет Telegram Login → серверная сессия (cookie `__Host-session`).
//! Запуск: `make test-db` (нужны Postgres и Redis). Telegram (`getMe`) заменён сервером-заглушкой.

mod common;

use axum::http::{HeaderMap, Method, StatusCode};
use common::mock::{Mock, Reply};
use common::*;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

const HUB_TOKEN: &str = "777:HUB-test-token";
const BOT_NAME: &str = "anime_hub_bot";
const SITE: &str = "site.example";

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

async fn app_with_telegram(pool: PgPool) -> (TestApp, Mock) {
    let tg = Mock::start().await;
    tg.on(
        &format!("/bot{HUB_TOKEN}/getMe"),
        vec![Reply::json(&format!(
            r#"{{"ok":true,"result":{{"username":"{BOT_NAME}"}}}}"#
        ))],
    );
    let app = TestApp::with_vars(
        pool,
        &[("BOT_HUB_TOKEN", HUB_TOKEN), ("TELEGRAM_API_URL", &tg.url)],
    )
    .await;
    (app, tg)
}

impl TestApp {
    /// Запрос браузера: без токена сервиса, с cookie и заголовками сайта.
    async fn web(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        extra: &[(&str, &str)],
        body: Option<serde_json::Value>,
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

    /// Начатый вход: метка из `/widget` (она же в cookie `__Host-login`).
    async fn begin_login(&self) -> String {
        let r = self
            .web(Method::GET, "/v1/auth/telegram/widget", None, &[], None)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["state"].as_str().unwrap().to_string()
    }

    /// Возврат из Telegram с подписью `tg_id`, меткой `state` и cookie `login_cookie`.
    async fn callback(
        &self,
        state: &str,
        login_cookie: Option<&str>,
        tg_id: i64,
        auth_date: i64,
    ) -> Resp {
        let query = signed_query(HUB_TOKEN, state, tg_id, auth_date);
        let cookie = login_cookie.map(|v| format!("__Host-login={v}"));
        self.web(
            Method::GET,
            &format!("/v1/auth/telegram/callback?{query}"),
            cookie.as_deref(),
            &[("x-forwarded-for", "203.0.113.5")],
            None,
        )
        .await
    }

    /// Полный вход: возвращает cookie сессии в виде `__Host-session=<токен>`.
    async fn sign_in(&self, tg_id: i64, auth_date: i64) -> String {
        let state = self.begin_login().await;
        let r = self.callback(&state, Some(&state), tg_id, auth_date).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{:?}", r.body);
        assert_eq!(location(&r), "/", "вход не удался: {}", location(&r));
        format!(
            "__Host-session={}",
            cookie_token(&r.headers, "__Host-session").expect("сессия выдана")
        )
    }
}

fn marker() -> [(&'static str, &'static str); 3] {
    [
        ("x-requested-with", "anime-hub"),
        ("origin", "https://site.example"),
        ("host", SITE),
    ]
}

// ---------- виджет ----------

#[sqlx::test]
async fn widget_config_gives_the_bot_name_and_a_login_state_cookie(pool: PgPool) {
    let (app, tg) = app_with_telegram(pool).await;
    let r = app
        .web(Method::GET, "/v1/auth/telegram/widget", None, &[], None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["bot_username"], BOT_NAME);
    let state = r.body["state"].as_str().unwrap();
    assert!(state.len() >= 40, "метка должна быть длинной и случайной");
    let cookie = set_cookie(&r.headers, "__Host-login").expect("cookie метки");
    for part in [
        state,
        "Secure",
        "HttpOnly",
        "SameSite=Lax",
        "Path=/",
        "Max-Age=600",
    ] {
        assert!(cookie.contains(part), "{cookie} без {part}");
    }
    assert_eq!(
        r.headers.get("cache-control").unwrap(),
        "no-store",
        "конфиг не кешируется"
    );
    // токен бота не утекает в ответ
    assert!(!r.body.to_string().contains(HUB_TOKEN));

    // имя бота берём у Telegram один раз, дальше из Redis
    let again = app
        .web(Method::GET, "/v1/auth/telegram/widget", None, &[], None)
        .await;
    assert_eq!(again.status, StatusCode::OK);
    assert_ne!(
        again.body["state"], r.body["state"],
        "метка у каждого входа своя"
    );
    assert_eq!(tg.count("getMe"), 1);
}

#[sqlx::test]
async fn web_login_is_off_without_the_hub_bot_token(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app
        .web(Method::GET, "/v1/auth/telegram/widget", None, &[], None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = app.callback("s", Some("s"), 42, now()).await;
    assert_eq!(location(&r), "/login.html?error=disabled");
    assert!(set_cookie(&r.headers, "__Host-session").is_none());
}

#[sqlx::test]
async fn a_telegram_outage_gives_503_without_leaking_the_token(pool: PgPool) {
    let tg = Mock::start().await;
    tg.on("/getMe", vec![Reply::status(502)]);
    let app = TestApp::with_vars(
        pool,
        &[("BOT_HUB_TOKEN", HUB_TOKEN), ("TELEGRAM_API_URL", &tg.url)],
    )
    .await;
    let r = app
        .web(Method::GET, "/v1/auth/telegram/widget", None, &[], None)
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.code(), "source_unavailable");
    assert!(!r.body.to_string().contains(HUB_TOKEN));
    assert!(set_cookie(&r.headers, "__Host-login").is_none());
}

// ---------- вход ----------

#[sqlx::test]
async fn a_genuine_login_creates_the_user_and_a_working_session(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let state = app.begin_login().await;
    let r = app.callback(&state, Some(&state), 4242, now()).await;

    assert_eq!(r.status, StatusCode::SEE_OTHER);
    assert_eq!(location(&r), "/");
    assert_eq!(r.headers.get("cache-control").unwrap(), "no-store");
    let session = set_cookie(&r.headers, "__Host-session").expect("cookie сессии");
    for part in ["Secure", "HttpOnly", "SameSite=Lax", "Path=/"] {
        assert!(session.contains(part), "{session} без {part}");
    }
    assert!(!session.contains("Domain"));
    assert!(
        set_cookie(&r.headers, "__Host-login")
            .unwrap()
            .contains("Max-Age=0"),
        "метка входа стирается"
    );

    // пользователь создан, а сессия открывает пользовательские маршруты от его имени
    let cookie = format!(
        "__Host-session={}",
        cookie_token(&r.headers, "__Host-session").unwrap()
    );
    let me = app
        .web(Method::GET, "/v1/me", Some(&cookie), &[], None)
        .await;
    assert_eq!(me.status, StatusCode::OK, "{:?}", me.body);
    let by_bot = app.user_id(4242).await;
    assert_eq!(
        me.body["user_id"].as_i64().unwrap(),
        by_bot,
        "тот же пользователь, что у бота"
    );
    assert_eq!(
        app.count("select count(*) from hub.identities where provider = 'telegram' and external_id = '4242'").await,
        1
    );
}

#[sqlx::test]
async fn forged_expired_foreign_and_replayed_logins_are_rejected(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;

    // подделка: подпись чужим токеном
    let state = app.begin_login().await;
    let query = signed_query("999:other-bot", &state, 77, now());
    let r = app
        .web(
            Method::GET,
            &format!("/v1/auth/telegram/callback?{query}"),
            Some(&format!("__Host-login={state}")),
            &[],
            None,
        )
        .await;
    assert_eq!(location(&r), "/login.html?error=signature");
    assert!(set_cookie(&r.headers, "__Host-session").is_none());

    // подмена id при чужой подписи
    let genuine = signed_query(HUB_TOKEN, &state, 77, now()).replace("id=77", "id=78");
    let r = app
        .web(
            Method::GET,
            &format!("/v1/auth/telegram/callback?{genuine}"),
            Some(&format!("__Host-login={state}")),
            &[],
            None,
        )
        .await;
    assert_eq!(location(&r), "/login.html?error=signature");

    // просроченный auth_date (подпись настоящая)
    let r = app.callback(&state, Some(&state), 77, now() - 301).await;
    assert_eq!(location(&r), "/login.html?error=expired");
    // из далёкого будущего
    let r = app.callback(&state, Some(&state), 77, now() + 3600).await;
    assert_eq!(location(&r), "/login.html?error=expired");

    // никого не создали
    assert_eq!(
        app.count("select count(*) from hub.identities where provider = 'telegram' and external_id in ('77', '78')").await,
        0
    );

    // повтор: первый раз проходит, второй с той же подписью — нет
    let auth_date = now();
    let first = app.callback(&state, Some(&state), 77, auth_date).await;
    assert_eq!(location(&first), "/");
    let second = app.callback(&state, Some(&state), 77, auth_date).await;
    assert_eq!(location(&second), "/login.html?error=replay");
    assert!(set_cookie(&second.headers, "__Host-session").is_none());
}

#[sqlx::test]
async fn the_login_state_binds_the_return_to_the_same_browser(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let state = app.begin_login().await;

    // жертва открыла чужую ссылку: метка в адресе есть, cookie у неё нет
    let r = app.callback(&state, None, 55, now()).await;
    assert_eq!(location(&r), "/login.html?error=state");
    // cookie от другого входа
    let other = app.begin_login().await;
    let r = app.callback(&state, Some(&other), 55, now()).await;
    assert_eq!(location(&r), "/login.html?error=state");
    // пустая метка не равна пустой cookie
    let r = app.callback("", Some(""), 55, now()).await;
    assert_eq!(location(&r), "/login.html?error=state");
    assert_eq!(
        app.count(
            "select count(*) from hub.identities where provider = 'telegram' and external_id = '55'"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn login_attempts_are_rate_limited_per_client_address(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let mut last = String::new();
    for _ in 0..40 {
        last = location(&app.callback("x", Some("y"), 1, now()).await).to_string();
    }
    assert_eq!(last, "/login.html?error=rate");
}

// ---------- сессия ----------

#[sqlx::test]
async fn the_session_holds_only_a_hash_in_redis_and_expires_when_idle(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let cookie = app.sign_in(4243, now()).await;
    let token = cookie.split_once('=').unwrap().1;

    let mut redis = app.redis.clone();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}web:s:*", app.config.rate.prefix))
        .query_async(&mut redis)
        .await
        .unwrap();
    assert_eq!(keys.len(), 1);
    assert!(
        !keys[0].contains(token),
        "в Redis не должно быть самого токена"
    );
    let ttl: i64 = redis::cmd("TTL")
        .arg(&keys[0])
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!(
        ttl > 29 * 86_400 && ttl <= 30 * 86_400,
        "простой 30 дней, ttl={ttl}"
    );

    // скользящее продление: после обращения срок снова полный
    let _: () = redis::cmd("EXPIRE")
        .arg(&keys[0])
        .arg(100)
        .query_async(&mut redis)
        .await
        .unwrap();
    let r = app
        .web(Method::GET, "/v1/me", Some(&cookie), &[], None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let ttl: i64 = redis::cmd("TTL")
        .arg(&keys[0])
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!(ttl > 29 * 86_400, "срок продлён, ttl={ttl}");
}

#[sqlx::test]
async fn an_unknown_garbled_or_missing_session_is_unauthorized(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    for cookie in [
        None,
        Some("__Host-session=".to_string()),
        Some("__Host-session=not-a-token".to_string()),
        Some(format!("__Host-session={}", "A".repeat(43))),
        Some("other=1".to_string()),
    ] {
        let r = app
            .web(Method::GET, "/v1/me", cookie.as_deref(), &[], None)
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{cookie:?}");
        assert_eq!(r.code(), "unauthorized");
    }
}

#[sqlx::test]
async fn logout_revokes_one_session_and_logout_all_revokes_every_one_of_the_user(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let a = app.sign_in(4250, now()).await;
    let b = app.sign_in(4250, now() - 1).await;
    let other_user = app.sign_in(4251, now()).await;

    // выход без метки CSRF не принимается
    let r = app
        .web(Method::POST, "/v1/auth/logout", Some(&a), &[], None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(
        app.web(Method::GET, "/v1/me", Some(&a), &[], None)
            .await
            .status,
        StatusCode::OK,
        "без метки сессия цела"
    );

    // обычный выход: отозвана только эта сессия, cookie стирается
    let r = app
        .web(Method::POST, "/v1/auth/logout", Some(&a), &marker(), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(
        set_cookie(&r.headers, "__Host-session")
            .unwrap()
            .contains("Max-Age=0")
    );
    assert_eq!(
        app.web(Method::GET, "/v1/me", Some(&a), &[], None)
            .await
            .status,
        StatusCode::UNAUTHORIZED,
        "отозванная сессия не работает сразу"
    );
    assert_eq!(
        app.web(Method::GET, "/v1/me", Some(&b), &[], None)
            .await
            .status,
        StatusCode::OK
    );

    // выход везде: вторая сессия того же пользователя тоже отозвана, чужая цела
    let r = app
        .web(
            Method::POST,
            "/v1/auth/logout-all",
            Some(&b),
            &marker(),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        app.web(Method::GET, "/v1/me", Some(&b), &[], None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.web(Method::GET, "/v1/me", Some(&other_user), &[], None)
            .await
            .status,
        StatusCode::OK
    );

    // без сессии выход везде — 401, обычный выход — 204
    let r = app
        .web(Method::POST, "/v1/auth/logout-all", None, &marker(), None)
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = app
        .web(Method::POST, "/v1/auth/logout", None, &marker(), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

// ---------- права сессии ----------

#[sqlx::test]
async fn a_web_session_reaches_user_routes_but_never_bot_payment_admin_or_moderation_ones(
    pool: PgPool,
) {
    let (app, _tg) = app_with_telegram(pool).await;
    let cookie = app.sign_in(4260, now()).await;

    for path in [
        "/v1/me",
        "/v1/me/entitlements",
        "/v1/plans",
        "/v1/me/diary/summary",
    ] {
        let r = app.web(Method::GET, path, Some(&cookie), &[], None).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
    }
    // только боты
    for (method, path) in [
        (Method::GET, "/v1/ping"),
        (Method::GET, "/v1/bots"),
        (Method::POST, "/v1/me/bot-state"),
        (Method::PUT, "/v1/bots/self"),
        (Method::POST, "/v1/events/test"),
        // платежи, админка, модерация
        (Method::POST, "/v1/payments/invoices"),
        (Method::GET, "/v1/payments/subscription"),
        (Method::GET, "/v1/admin/catalog/providers"),
        (Method::POST, "/v1/admin/catalog/pins"),
        (Method::POST, "/v1/moderation/site-reviews/1/verdict"),
    ] {
        let r = app
            .web(
                method.clone(),
                path,
                Some(&cookie),
                &marker(),
                Some(json!({})),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::FORBIDDEN,
            "{method} {path}: {:?}",
            r.body
        );
    }
}

#[sqlx::test]
async fn unsafe_requests_by_session_need_the_csrf_marker_and_a_matching_origin(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let cookie = app.sign_in(4261, now()).await;
    let body = || Some(json!({ "language": "ru" }));

    // нет метки
    let r = app
        .web(
            Method::PATCH,
            "/v1/me",
            Some(&cookie),
            &[("host", SITE)],
            body(),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // метка есть, Origin чужой (форма с чужого сайта)
    for origin in ["https://evil.example", "null"] {
        let r = app
            .web(
                Method::PATCH,
                "/v1/me",
                Some(&cookie),
                &[
                    ("x-requested-with", "anime-hub"),
                    ("origin", origin),
                    ("host", SITE),
                ],
                body(),
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{origin}");
    }
    // со страницы сайта
    let r = app
        .web(Method::PATCH, "/v1/me", Some(&cookie), &marker(), body())
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    // GET метки не требует
    let r = app
        .web(Method::GET, "/v1/me", Some(&cookie), &[], None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

#[sqlx::test]
async fn a_service_token_wins_over_a_cookie_and_needs_no_csrf_marker(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let cookie = app.sign_in(4262, now()).await;
    let web_user = app.user_id(4262).await;
    let bot_user = app.user_id(4263).await;

    // бот шлёт и токен, и чужую cookie: личность задаёт заголовок бота, без проверок CSRF
    let r = app
        .call_with(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(4263),
            Some(json!({ "language": "ru" })),
            &[("cookie", &cookie)],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["user_id"].as_i64().unwrap(), bot_user);
    assert_ne!(bot_user, web_user);

    // неверный токен не «спасается» валидной cookie
    let r = app
        .call_with(
            Method::GET,
            "/v1/me",
            Some("nope"),
            Some(4263),
            None,
            &[("cookie", &cookie)],
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

// ---------- вход-заглушка для разработки ----------

#[sqlx::test]
async fn dev_login_is_off_by_default(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let r = app
        .web(
            Method::POST,
            "/v1/auth/dev-login",
            None,
            &[
                ("x-requested-with", "anime-hub"),
                ("host", "localhost:8080"),
            ],
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn dev_login_works_only_on_a_loopback_host(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("WEB_DEV_LOGIN_TELEGRAM_ID", "9001")]).await;
    let login = |host: &'static str, csrf: bool| {
        let mut extra = vec![("host", host)];
        if csrf {
            extra.push(("x-requested-with", "anime-hub"));
        }
        let app = &app;
        async move {
            app.web(Method::POST, "/v1/auth/dev-login", None, &extra, None)
                .await
        }
    };

    // настоящий домен: «маршрута нет»
    assert_eq!(login(SITE, true).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        login("localhost.evil.example", true).await.status,
        StatusCode::NOT_FOUND
    );
    // loopback без метки CSRF
    assert_eq!(
        login("localhost:5173", false).await.status,
        StatusCode::FORBIDDEN
    );
    // loopback с меткой
    let r = login("127.0.0.1:8080", true).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let cookie = format!(
        "__Host-session={}",
        cookie_token(&r.headers, "__Host-session").unwrap()
    );
    let me = app
        .web(Method::GET, "/v1/me", Some(&cookie), &[], None)
        .await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(
        me.body["user_id"].as_i64().unwrap(),
        app.user_id(9001).await
    );
}

// ---------- ботов это не задевает ----------

#[sqlx::test]
async fn bot_calls_keep_working_exactly_as_before(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert_eq!(
        app.get("/v1/ping", TOK_DIARY, 1).await.status,
        StatusCode::OK
    );
    assert_eq!(app.get("/v1/me", TOK_DIARY, 1).await.status, StatusCode::OK);
    // админский токен по-прежнему не пользователь
    let r = app
        .call(Method::GET, "/v1/me", Some(TOK_ADMIN), Some(1), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.code(), "forbidden");
}
