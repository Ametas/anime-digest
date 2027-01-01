//! Вход пользователя на сайт: редирект на oauth.telegram.org → подписанные поля → серверная сессия (cookie `__Host-session`).
//! Запуск: `make test-db` (нужны Postgres и Redis). Telegram ходит в браузер, а не в API: заглушка нужна только для остальных вызовов.

use crate::common;

use axum::http::{HeaderMap, Method, StatusCode};
use common::mock::Mock;
use common::*;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

pub const HUB_TOKEN: &str = "777:HUB-test-token";
const SITE: &str = "site.example";

/// Поля входа, как Telegram кладёт их во фрагмент `#tgAuthResult`: `id` и `auth_date` числами, подпись по описанию Telegram.
pub fn signed_fields(token: &str, tg_id: i64, auth_date: i64) -> serde_json::Value {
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
    json!({
        "auth_date": auth_date,
        "first_name": "Аня",
        "id": tg_id,
        "username": "anya",
        "hash": hash,
    })
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Значение cookie из заголовков ответа (`Set-Cookie`); `None`, если такой cookie не ставили.
pub fn set_cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|c| c.starts_with(&format!("{name}=")))
}

pub fn cookie_token(headers: &HeaderMap, name: &str) -> Option<String> {
    set_cookie(headers, name)
        .and_then(|c| c.split(';').next())
        .and_then(|kv| kv.split_once('='))
        .map(|(_, v)| v.to_string())
        .filter(|v| !v.is_empty())
}

/// Отказ во входе: `401 login_rejected` с причиной в `extra.reason`, сессия не выдана.
pub fn assert_rejected(r: &Resp, reason: &str) {
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{:?}", r.body);
    assert_eq!(r.code(), "login_rejected");
    assert_eq!(r.body["extra"]["reason"], reason, "{:?}", r.body);
    assert!(set_cookie(&r.headers, "__Host-session").is_none());
}

pub async fn app_with_telegram(pool: PgPool) -> (TestApp, Mock) {
    let tg = Mock::start().await;
    let app = TestApp::with_vars(
        pool,
        &[("BOT_HUB_TOKEN", HUB_TOKEN), ("TELEGRAM_API_URL", &tg.url)],
    )
    .await;
    (app, tg)
}

impl TestApp {
    /// Запрос браузера: без токена сервиса, с cookie и заголовками сайта.
    pub async fn web(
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

    /// Начатый вход: метка из `/config` (она же в cookie `__Host-login`).
    pub async fn begin_login(&self) -> String {
        let r = self
            .web(Method::GET, "/v1/auth/telegram/config", None, &[], None)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["state"].as_str().unwrap().to_string()
    }

    /// Вход с полями, подписанными на `tg_id`: метка `state` в теле, cookie `login_cookie` у браузера.
    pub async fn callback(
        &self,
        state: &str,
        login_cookie: Option<&str>,
        tg_id: i64,
        auth_date: i64,
    ) -> Resp {
        self.login_with(
            state,
            login_cookie,
            signed_fields(HUB_TOKEN, tg_id, auth_date),
        )
        .await
    }

    /// Вход с английской страницы.
    async fn callback_from_english(&self, tg_id: i64) -> Resp {
        let state = self.begin_login().await;
        let cookie = format!("__Host-login={state}");
        let fields = signed_fields(HUB_TOKEN, tg_id, now());
        let body = json!({ "state": state, "fields": fields, "language": "en" });
        let mut extra = marker().to_vec();
        extra.push(("x-forwarded-for", "203.0.113.6"));
        let path = "/v1/auth/telegram/login";
        self.web(Method::POST, path, Some(&cookie), &extra, Some(body))
            .await
    }

    async fn login_with(
        &self,
        state: &str,
        login_cookie: Option<&str>,
        fields: serde_json::Value,
    ) -> Resp {
        let cookie = login_cookie.map(|v| format!("__Host-login={v}"));
        let mut extra = marker().to_vec();
        extra.push(("x-forwarded-for", "203.0.113.5"));
        self.web(
            Method::POST,
            "/v1/auth/telegram/login",
            cookie.as_deref(),
            &extra,
            Some(json!({ "state": state, "fields": fields })),
        )
        .await
    }

    /// Полный вход: возвращает cookie сессии в виде `__Host-session=<токен>`.
    pub async fn sign_in(&self, tg_id: i64, auth_date: i64) -> String {
        let state = self.begin_login().await;
        let r = self.callback(&state, Some(&state), tg_id, auth_date).await;
        assert_eq!(
            r.status,
            StatusCode::NO_CONTENT,
            "вход не удался: {:?}",
            r.body
        );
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

// ---------- начало входа ----------

#[sqlx::test]
async fn login_config_gives_the_bot_id_and_a_login_state_cookie(pool: PgPool) {
    let (app, tg) = app_with_telegram(pool).await;
    let r = app
        .web(Method::GET, "/v1/auth/telegram/config", None, &[], None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["bot_id"], "777", "числовой id бота из токена");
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

    let again = app
        .web(Method::GET, "/v1/auth/telegram/config", None, &[], None)
        .await;
    assert_eq!(again.status, StatusCode::OK);
    assert_ne!(
        again.body["state"], r.body["state"],
        "метка у каждого входа своя"
    );
    assert_eq!(tg.count("getMe"), 0, "Telegram API для входа не нужен");
}

#[sqlx::test]
async fn web_login_is_off_without_the_hub_bot_token(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app
        .web(Method::GET, "/v1/auth/telegram/config", None, &[], None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = app.callback("s", Some("s"), 42, now()).await;
    assert_rejected(&r, "disabled");
}

#[sqlx::test]
async fn a_login_needs_the_csrf_marker_and_well_formed_fields(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let state = app.begin_login().await;
    let cookie = format!("__Host-login={state}");
    let body = json!({ "state": state, "fields": signed_fields(HUB_TOKEN, 9, now()) });
    // без заголовка сайта
    let r = app
        .web(
            Method::POST,
            "/v1/auth/telegram/login",
            Some(&cookie),
            &[],
            Some(body),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // чужой Origin
    let r = app
        .web(
            Method::POST,
            "/v1/auth/telegram/login",
            Some(&cookie),
            &[
                ("x-requested-with", "anime-hub"),
                ("origin", "https://evil.example"),
                ("host", SITE),
            ],
            Some(json!({ "state": state, "fields": signed_fields(HUB_TOKEN, 9, now()) })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // поля не того вида: вложенный объект, булево, слишком много полей
    for fields in [
        json!({ "id": { "a": 1 }, "auth_date": now(), "hash": "x" }),
        json!({ "id": 9, "auth_date": now(), "hash": true }),
        json!({ "id": 1.5, "auth_date": now(), "hash": "x" }),
    ] {
        let r = app.login_with(&state, Some(&state), fields).await;
        assert_rejected(&r, "malformed");
    }
    let many: serde_json::Map<String, serde_json::Value> =
        (0..30).map(|i| (format!("f{i}"), json!(i))).collect();
    let r = app
        .login_with(&state, Some(&state), serde_json::Value::Object(many))
        .await;
    assert_rejected(&r, "malformed");
    assert_eq!(
        app.count(
            "select count(*) from hub.identities where provider = 'telegram' and external_id = '9'"
        )
        .await,
        0
    );
}

// ---------- вход ----------

#[sqlx::test]
async fn a_genuine_login_creates_the_user_and_a_working_session(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let state = app.begin_login().await;
    let r = app.callback(&state, Some(&state), 4242, now()).await;

    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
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

/// Пришёл с английской страницы впервые — сайт английский; у того, кто уже есть, язык остаётся его.
#[sqlx::test]
async fn a_new_account_speaks_the_language_of_the_page_it_came_from(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    app.user_id(4243).await;
    for (tg_id, language) in [(4242, "en"), (4243, "ru")] {
        let r = app.callback_from_english(tg_id).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
        let found: String = sqlx::query_scalar(
            "select u.language from hub.users u join hub.identities i on i.user_id = u.id where i.external_id = $1",
        )
        .bind(tg_id.to_string())
        .fetch_one(&app.pool)
        .await
        .unwrap();
        assert_eq!(found, language, "{tg_id}");
    }
}

#[sqlx::test]
async fn forged_expired_foreign_and_replayed_logins_are_rejected(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;

    // подделка: подпись чужим токеном
    let state = app.begin_login().await;
    let r = app
        .login_with(
            &state,
            Some(&state),
            signed_fields("999:other-bot", 77, now()),
        )
        .await;
    assert_rejected(&r, "signature");

    // подмена id при чужой подписи
    let mut genuine = signed_fields(HUB_TOKEN, 77, now());
    genuine["id"] = json!(78);
    let r = app.login_with(&state, Some(&state), genuine).await;
    assert_rejected(&r, "signature");

    // просроченный auth_date (подпись настоящая)
    let r = app.callback(&state, Some(&state), 77, now() - 601).await;
    assert_rejected(&r, "expired");
    // из далёкого будущего
    let r = app.callback(&state, Some(&state), 77, now() + 3600).await;
    assert_rejected(&r, "expired");

    // никого не создали
    assert_eq!(
        app.count("select count(*) from hub.identities where provider = 'telegram' and external_id in ('77', '78')").await,
        0
    );

    // повтор: первый раз проходит, второй с той же подписью — нет
    let auth_date = now();
    let first = app.callback(&state, Some(&state), 77, auth_date).await;
    assert_eq!(first.status, StatusCode::NO_CONTENT, "{:?}", first.body);
    let second = app.callback(&state, Some(&state), 77, auth_date).await;
    assert_rejected(&second, "replay");
}

#[sqlx::test]
async fn the_login_state_binds_the_return_to_the_same_browser(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool).await;
    let state = app.begin_login().await;

    // жертва открыла чужую ссылку: метки в её браузере нет (cookie не пришла)
    let r = app.callback(&state, None, 55, now()).await;
    assert_rejected(&r, "state");
    // cookie от другого входа
    let other = app.begin_login().await;
    let r = app.callback(&state, Some(&other), 55, now()).await;
    assert_rejected(&r, "state");
    // пустая метка не равна пустой cookie
    let r = app.callback("", Some(""), 55, now()).await;
    assert_rejected(&r, "state");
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
    let mut last = None;
    for _ in 0..40 {
        last = Some(app.callback("x", Some("y"), 1, now()).await);
    }
    let last = last.unwrap();
    assert_eq!(last.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(last.code(), "rate_limited");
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
    // одно время на все входы: у двух входов одного пользователя разный auth_date (иначе при смене секунды между вызовами второй вход
    // совпал бы с первым и защита от повтора его отклонила бы)
    let t = now();
    let a = app.sign_in(4250, t).await;
    let b = app.sign_in(4250, t - 1).await;
    let other_user = app.sign_in(4251, t).await;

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
        "/v1/bots",
        "/v1/me/diary/summary",
    ] {
        let r = app.web(Method::GET, path, Some(&cookie), &[], None).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
    }
    // только боты
    for (method, path) in [
        (Method::GET, "/v1/ping"),
        (Method::POST, "/v1/me/bot-state"),
        (Method::PUT, "/v1/bots/self"),
        (Method::POST, "/v1/events/test"),
        // платежи, админка, модерация
        (Method::POST, "/v1/payments/invoices"),
        (Method::GET, "/v1/payments/subscription"),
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
    // админские маршруты открывает только админская сессия: сессия сайта для них — «не вошёл»
    for (method, path) in [
        (Method::GET, "/v1/admin/catalog/providers"),
        (Method::POST, "/v1/admin/catalog/pins"),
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
            StatusCode::UNAUTHORIZED,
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

#[sqlx::test]
async fn the_site_has_its_own_rate_limit_bucket_apart_from_the_bots(pool: PgPool) {
    let tg = Mock::start().await;
    // бот-лимит пользователя крошечный, у сайта свой потолок: сайт его не делит и не упирается в него
    let app = TestApp::with_vars(
        pool,
        &[
            ("BOT_HUB_TOKEN", HUB_TOKEN),
            ("TELEGRAM_API_URL", &tg.url),
            ("RATE_LIMIT_USER_PER_MIN", "2"),
            ("RATE_LIMIT_WEB_PER_MIN", "1000"),
        ],
    )
    .await;
    let cookie = app.sign_in(4300, now()).await;
    for _ in 0..6 {
        let r = app
            .web(Method::GET, "/v1/me", Some(&cookie), &[], None)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
}

#[sqlx::test]
async fn the_site_rate_limit_still_applies(pool: PgPool) {
    let tg = Mock::start().await;
    let app = TestApp::with_vars(
        pool,
        &[
            ("BOT_HUB_TOKEN", HUB_TOKEN),
            ("TELEGRAM_API_URL", &tg.url),
            ("RATE_LIMIT_WEB_PER_MIN", "3"),
        ],
    )
    .await;
    let cookie = app.sign_in(4301, now()).await;
    let mut limited = 0;
    for _ in 0..6 {
        let r = app
            .web(Method::GET, "/v1/me", Some(&cookie), &[], None)
            .await;
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            limited += 1;
        }
    }
    assert!(limited >= 1, "потолок сайта должен срабатывать");
}
