//! Доступ администратора на том же сайте: вход на сайт через Telegram, затем «повышение» сессии (подтверждением входа, пока нет ключей,
//! или passkey) до админской cookie `__Host-admin`. Telegram (`getChatMember`) заменён сервером-заглушкой. Запуск: `make test-db`.

mod common;

use axum::http::{HeaderMap, Method, StatusCode};
use common::authenticator::Authenticator;
use common::mock::{Mock, Reply};
use common::*;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

const HUB_TOKEN: &str = "777:HUB-test-token";
const MOD_TOKEN: &str = "888:MOD-test-token";
const CHAT: &str = "-1001234567890";
const HOST: &str = "site.example";
const ORIGIN: &str = "https://site.example";
const ADMIN_TG: i64 = 4242;
const USER_TG: i64 = 100;

/// Поля входа, подписанные токеном бота хаба (как их возвращает Telegram).
fn signed_fields(tg_id: i64) -> Value {
    let auth_date = chrono::Utc::now().timestamp();
    let mut fields = [
        ("auth_date".to_string(), auth_date.to_string()),
        ("first_name".to_string(), "Аня".to_string()),
        ("id".to_string(), tg_id.to_string()),
    ];
    fields.sort();
    let check = fields
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut mac = Hmac::<Sha256>::new_from_slice(&Sha256::digest(HUB_TOKEN.as_bytes())).unwrap();
    mac.update(check.as_bytes());
    let hash: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    json!({ "auth_date": auth_date, "first_name": "Аня", "id": tg_id, "hash": hash })
}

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

fn member(status: &str) -> Reply {
    Reply::json(&format!(
        r#"{{"ok":true,"result":{{"status":"{status}"}}}}"#
    ))
}

/// Приложение с входом на сайт и проверкой чата модерации; `status` — что `getChatMember` отвечает про всех.
async fn app_with_telegram(pool: PgPool, status: &str) -> (TestApp, Mock) {
    let tg = Mock::start().await;
    tg.on(
        &format!("/bot{MOD_TOKEN}/getChatMember"),
        vec![member(status)],
    );
    let app = TestApp::with_vars(
        pool,
        &[
            ("BOT_HUB_TOKEN", HUB_TOKEN),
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
        ("origin", ORIGIN),
        ("host", HOST),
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

    /// Вход на сайт: cookie `__Host-session=<токен>`.
    async fn site_sign_in(&self, tg_id: i64) -> String {
        let config = self
            .web(Method::GET, "/v1/auth/telegram/config", None, &[], None)
            .await;
        let state = config.body["state"].as_str().unwrap().to_string();
        let r = self
            .web(
                Method::POST,
                "/v1/auth/telegram/login",
                Some(&format!("__Host-login={state}")),
                &marker(),
                Some(json!({ "state": state, "fields": signed_fields(tg_id) })),
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
        format!(
            "__Host-session={}",
            cookie_token(&r.headers, "__Host-session").unwrap()
        )
    }

    async fn send(&self, path: &str, cookie: &str, body: Option<Value>) -> Resp {
        self.web(Method::POST, path, Some(cookie), &marker(), body)
            .await
    }

    /// Повышение без ключей: cookie `__Host-admin=<токен>`.
    async fn elevate(&self, site: &str) -> String {
        let r = self.send("/v1/auth/access/session", site, None).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
        format!(
            "__Host-admin={}",
            cookie_token(&r.headers, "__Host-admin").expect("админская сессия выдана")
        )
    }

    async fn verify(&self, cookie: Option<&str>) -> StatusCode {
        self.web(Method::GET, "/v1/auth/admin/verify", cookie, &[], None)
            .await
            .status
    }

    /// Админ добавляет ключ `auth` под админской сессией `admin`.
    async fn add_passkey(&self, admin: &str, auth: &Authenticator, name: &str) -> Resp {
        let options = self.send("/v1/admin/passkeys/options", admin, None).await;
        assert_eq!(options.status, StatusCode::OK, "{:?}", options.body);
        let mut body = auth.register(&options.body["options"], ORIGIN);
        body["name"] = json!(name);
        self.send("/v1/admin/passkeys", admin, Some(body)).await
    }

    /// Вход по ключу: возвращает ответ `verify` и параметры, которые выдал сервер.
    async fn passkey_login(&self, site: &str, auth: &mut Authenticator) -> Resp {
        let options = self
            .send("/v1/auth/access/passkey/options", site, None)
            .await;
        assert_eq!(options.status, StatusCode::OK, "{:?}", options.body);
        let body = auth.assert(&options.body["options"], ORIGIN);
        self.send("/v1/auth/access/passkey/verify", site, Some(body))
            .await
    }
}

// ---------- состояние и повышение без ключей ----------

#[sqlx::test]
async fn status_is_404_for_everyone_but_a_signed_in_chat_administrator(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool.clone(), "administrator").await;
    // не вошёл
    let r = app
        .web(Method::GET, "/v1/auth/access/status", None, &[], None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // вошёл администратор
    let site = app.site_sign_in(ADMIN_TG).await;
    let r = app
        .web(
            Method::GET,
            "/v1/auth/access/status",
            Some(&site),
            &[],
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body, json!({ "passkeys": 0, "elevated": false }));
    assert_eq!(r.headers.get("cache-control").unwrap(), "no-store");

    // создатель чата — тоже администратор; остальные роли — нет
    for (status, admin) in [
        ("creator", true),
        ("member", false),
        ("restricted", false),
        ("left", false),
        ("kicked", false),
    ] {
        let (app, _tg) = app_with_telegram(pool.clone(), status).await;
        let site = app.site_sign_in(USER_TG).await;
        let r = app
            .web(
                Method::GET,
                "/v1/auth/access/status",
                Some(&site),
                &[],
                None,
            )
            .await;
        let want = if admin {
            StatusCode::OK
        } else {
            StatusCode::NOT_FOUND
        };
        assert_eq!(r.status, want, "{status}");
    }
}

#[sqlx::test]
async fn admin_access_is_off_without_the_moderation_bot_or_a_failing_telegram_means_no_admin(
    pool: PgPool,
) {
    // нет токена бота модерации и чата
    let app = TestApp::with_vars(pool.clone(), &[("BOT_HUB_TOKEN", HUB_TOKEN)]).await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let r = app
        .web(
            Method::GET,
            "/v1/auth/access/status",
            Some(&site),
            &[],
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.send("/v1/auth/access/session", &site, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // Telegram отвечает ошибкой или «не найден»: не администратор
    for reply in [
        Reply::status(500),
        Reply::json(r#"{"ok":false,"description":"user not found"}"#),
    ] {
        let tg = Mock::start().await;
        tg.on(&format!("/bot{MOD_TOKEN}/getChatMember"), vec![reply]);
        let app = TestApp::with_vars(
            pool.clone(),
            &[
                ("BOT_HUB_TOKEN", HUB_TOKEN),
                ("BOT_MODERATION_TOKEN", MOD_TOKEN),
                ("MODERATION_CHAT_ID", CHAT),
                ("TELEGRAM_API_URL", &tg.url),
            ],
        )
        .await;
        let site = app.site_sign_in(ADMIN_TG).await;
        assert_eq!(
            app.send("/v1/auth/access/session", &site, None)
                .await
                .status,
            StatusCode::NOT_FOUND
        );
    }
}

#[sqlx::test]
async fn without_passkeys_an_administrator_opens_a_strict_short_session_and_verify_works(
    pool: PgPool,
) {
    let (app, tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let r = app.send("/v1/auth/access/session", &site, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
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
    assert_eq!(r.headers.get("cache-control").unwrap(), "no-store");
    assert!(tg.count("/getChatMember") >= 1);

    let admin = format!(
        "__Host-admin={}",
        cookie_token(&r.headers, "__Host-admin").unwrap()
    );
    let v = app
        .web(
            Method::GET,
            "/v1/auth/admin/verify",
            Some(&admin),
            &[],
            None,
        )
        .await;
    assert_eq!(v.status, StatusCode::NO_CONTENT);
    assert_eq!(v.headers.get("x-admin-id").unwrap(), &ADMIN_TG.to_string());
    // состояние показывает повышение, не продлевая сессию
    let both = format!("{site}; {admin}");
    let st = app
        .web(
            Method::GET,
            "/v1/auth/access/status",
            Some(&both),
            &[],
            None,
        )
        .await;
    assert_eq!(st.body, json!({ "passkeys": 0, "elevated": true }));
    // сессия живёт в своём пространстве Redis и 30 минут простоя
    let hash = anime_api::auth::session::token_hash(admin.trim_start_matches("__Host-admin="));
    let mut redis = app.redis.clone();
    let prefix = &app.config.rate.prefix;
    let ttl: i64 = redis::cmd("TTL")
        .arg(format!("{prefix}admin:s:{hash}"))
        .query_async(&mut redis)
        .await
        .unwrap();
    assert!(
        (1700..=1800).contains(&ttl),
        "простой — 30 минут, а не {ttl} с"
    );
}

#[sqlx::test]
async fn elevation_needs_a_site_session_the_csrf_marker_and_a_live_admin_check(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool.clone(), "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    // без метки сайта
    let r = app
        .web(
            Method::POST,
            "/v1/auth/access/session",
            Some(&site),
            &[("host", HOST)],
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // без сессии сайта
    let r = app
        .web(
            Method::POST,
            "/v1/auth/access/session",
            None,
            &marker(),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // бывший администратор: кеш «админ» держится минуты, но повышение проверяет Telegram заново
    let tg = Mock::start().await;
    tg.on(
        &format!("/bot{MOD_TOKEN}/getChatMember"),
        vec![member("administrator"), member("left")],
    );
    let app = TestApp::with_vars(
        pool,
        &[
            ("BOT_HUB_TOKEN", HUB_TOKEN),
            ("BOT_MODERATION_TOKEN", MOD_TOKEN),
            ("MODERATION_CHAT_ID", CHAT),
            ("TELEGRAM_API_URL", &tg.url),
        ],
    )
    .await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let st = app
        .web(
            Method::GET,
            "/v1/auth/access/status",
            Some(&site),
            &[],
            None,
        )
        .await;
    assert_eq!(st.status, StatusCode::OK, "первый ответ — администратор");
    let st2 = app
        .web(
            Method::GET,
            "/v1/auth/access/status",
            Some(&site),
            &[],
            None,
        )
        .await;
    assert_eq!(
        st2.status,
        StatusCode::OK,
        "из кеша, Telegram второй раз не спрашивали"
    );
    assert_eq!(tg.count("/getChatMember"), 1);
    let r = app.send("/v1/auth/access/session", &site, None).await;
    assert_eq!(
        r.status,
        StatusCode::NOT_FOUND,
        "свежая проверка: уже не администратор"
    );
}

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
    // обычная сессия сайта — не админская, даже у администратора
    let site = app.site_sign_in(ADMIN_TG).await;
    assert_eq!(app.verify(Some(&site)).await, StatusCode::NOT_FOUND);
}

// ---------- две cookie на одном хосте ----------

#[sqlx::test]
async fn both_cookies_travel_together_and_the_path_picks_the_session(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
    let both = format!("{site}; {admin}");

    // обычные пользовательские маршруты работают по сессии сайта, админская cookie им не мешает
    let me = app.web(Method::GET, "/v1/me", Some(&both), &[], None).await;
    assert_eq!(me.status, StatusCode::OK, "{:?}", me.body);
    // админские — по админской сессии
    let admin_me = app
        .web(Method::GET, "/v1/admin/me", Some(&both), &[], None)
        .await;
    assert_eq!(admin_me.status, StatusCode::OK, "{:?}", admin_me.body);
    assert_eq!(
        admin_me.body,
        json!({"name": format!("admin:tg{ADMIN_TG}"), "telegram_id": ADMIN_TG})
    );
    // одна сессия сайта админские маршруты не открывает, одна админская — пользовательские
    assert_eq!(
        app.web(Method::GET, "/v1/admin/me", Some(&site), &[], None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    for path in [
        "/v1/me",
        "/v1/me/diary/entries",
        "/v1/payments/subscription",
    ] {
        let r = app.web(Method::GET, path, Some(&admin), &[], None).await;
        assert!(
            r.status == StatusCode::UNAUTHORIZED || r.status == StatusCode::FORBIDDEN,
            "{path}: {:?}",
            r.status
        );
    }
}

#[sqlx::test]
async fn unsafe_admin_requests_need_the_csrf_marker_and_a_matching_origin(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
    let body = json!({"holiday": "off", "season": "auto", "fx": true});
    let put = |extra: Vec<(&'static str, &'static str)>| {
        let (app, admin, body) = (&app, admin.clone(), body.clone());
        async move {
            app.web(
                Method::PUT,
                "/v1/admin/site/appearance",
                Some(&admin),
                &extra,
                Some(body),
            )
            .await
        }
    };
    assert_eq!(
        put(vec![("host", HOST)]).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        put(vec![
            ("x-requested-with", "anime-hub"),
            ("origin", "https://evil.example"),
            ("host", HOST),
        ])
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let ok = put(marker().to_vec()).await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
}

#[sqlx::test]
async fn an_admin_action_is_audited_with_who_where_and_the_request_id(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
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
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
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

// ---------- выход и блокировка ----------

#[sqlx::test]
async fn site_logout_and_logout_all_close_the_admin_session_too(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    for (i, all) in [false, true].into_iter().enumerate() {
        // свой Telegram id на каждый заход: одна и та же подпись в ту же секунду была бы повтором
        let site = app.site_sign_in(ADMIN_TG + 100 + i as i64).await;
        let admin = app.elevate(&site).await;
        let both = format!("{site}; {admin}");
        assert_eq!(app.verify(Some(&admin)).await, StatusCode::NO_CONTENT);
        let path = if all {
            "/v1/auth/logout-all"
        } else {
            "/v1/auth/logout"
        };
        let r = app.send(path, &both, None).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
        let cleared = set_cookie(&r.headers, "__Host-admin").expect("админская cookie стёрта");
        assert!(cleared.contains("Max-Age=0") && cleared.contains("SameSite=Strict"));
        assert!(
            set_cookie(&r.headers, "__Host-session")
                .unwrap()
                .contains("Max-Age=0")
        );
        assert_eq!(
            app.verify(Some(&admin)).await,
            StatusCode::NOT_FOUND,
            "all={all}"
        );
    }
}

#[sqlx::test]
async fn admin_logout_revokes_the_admin_session_and_needs_the_csrf_marker(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
    let blocked = app
        .web(
            Method::POST,
            "/v1/auth/admin/logout",
            Some(&admin),
            &[("host", HOST)],
            None,
        )
        .await;
    assert_eq!(blocked.status, StatusCode::FORBIDDEN);
    assert_eq!(
        app.verify(Some(&admin)).await,
        StatusCode::NO_CONTENT,
        "без метки сессия жива"
    );
    let r = app.send("/v1/auth/admin/logout", &admin, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(app.verify(Some(&admin)).await, StatusCode::NOT_FOUND);
    // сессия сайта осталась: выход из админки не выход с сайта
    let me = app.web(Method::GET, "/v1/me", Some(&site), &[], None).await;
    assert_eq!(me.status, StatusCode::OK);
}

#[sqlx::test]
async fn blocking_an_admin_user_closes_their_admin_session(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
    let r = app
        .call_with(
            Method::POST,
            &format!("/v1/admin/users/{ADMIN_TG}/block"),
            Some(TOK_ADMIN),
            None,
            Some(json!({ "reason": "тест" })),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(app.verify(Some(&admin)).await, StatusCode::NOT_FOUND);
}

// ---------- passkey ----------

#[sqlx::test]
async fn a_passkey_is_registered_listed_and_stays_an_alternative_to_the_session_confirmation(
    pool: PgPool,
) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
    let key = Authenticator::new(1);
    let r = app.add_passkey(&admin, &key, "  Рабочий ноутбук ").await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["name"], "Рабочий ноутбук");
    assert_eq!(r.body["last_used_at"], Value::Null);

    let list = app
        .web(Method::GET, "/v1/admin/passkeys", Some(&admin), &[], None)
        .await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.body.as_array().unwrap().len(), 1);
    // ключ — публичный, приватного в ответе и в таблице нет; в аудите добавление
    assert!(!list.body.to_string().contains("public_key"));
    assert_eq!(
        app.count("select count(*) from hub.audit_log where action = 'passkey.add'")
            .await,
        1
    );

    // ключ — альтернатива: подтверждение сайтовой сессией по-прежнему открывает админку, и вход по ключу тоже
    let st = app
        .web(
            Method::GET,
            "/v1/auth/access/status",
            Some(&site),
            &[],
            None,
        )
        .await;
    assert_eq!(st.body["passkeys"], 1);
    let r = app.send("/v1/auth/access/session", &site, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let mut key = key;
    let r = app.passkey_login(&site, &mut key).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
}

#[sqlx::test]
async fn logging_in_with_a_passkey_opens_the_session_and_updates_the_counter(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let first = app.elevate(&site).await;
    let mut key = Authenticator::new(2);
    assert_eq!(
        app.add_passkey(&first, &key, "Телефон").await.status,
        StatusCode::CREATED
    );
    let r = app.passkey_login(&site, &mut key).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let admin = format!(
        "__Host-admin={}",
        cookie_token(&r.headers, "__Host-admin").unwrap()
    );
    assert_eq!(app.verify(Some(&admin)).await, StatusCode::NO_CONTENT);
    let (count, used): (i64, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as("select sign_count, last_used_at from hub.admin_passkeys")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
    assert!(used.is_some());
    // второй вход растит счётчик
    let r = app.passkey_login(&site, &mut key).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let count: i64 = sqlx::query_scalar("select sign_count from hub.admin_passkeys")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[sqlx::test]
async fn passkeys_that_always_send_a_zero_counter_keep_working(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let first = app.elevate(&site).await;
    let mut key = Authenticator::new(3).without_counter();
    app.add_passkey(&first, &key, "Синхронизируемый").await;
    for _ in 0..2 {
        let r = app.passkey_login(&site, &mut key).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    }
}

#[sqlx::test]
async fn a_passkey_login_is_refused_for_replays_foreign_keys_and_weak_responses(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let first = app.elevate(&site).await;
    let mut key = Authenticator::new(4);
    app.add_passkey(&first, &key, "Ключ").await;

    let rejected = |r: &Resp| {
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{:?}", r.body);
        assert_eq!(r.code(), "login_rejected");
        assert_eq!(r.body["extra"]["reason"], "passkey");
        assert!(set_cookie(&r.headers, "__Host-admin").is_none());
    };

    // повтор того же ответа: вызов одноразовый
    let options = app
        .send("/v1/auth/access/passkey/options", &site, None)
        .await;
    let body = key.assert(&options.body["options"], ORIGIN);
    let ok = app
        .send("/v1/auth/access/passkey/verify", &site, Some(body.clone()))
        .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);
    rejected(
        &app.send("/v1/auth/access/passkey/verify", &site, Some(body))
            .await,
    );

    // ответ без запрошенных параметров
    let mut other = Authenticator::new(5);
    let options = app
        .send("/v1/auth/access/passkey/options", &site, None)
        .await;
    // чужой ключ (не зарегистрирован)
    let body = other.assert(&options.body["options"], ORIGIN);
    rejected(
        &app.send("/v1/auth/access/passkey/verify", &site, Some(body))
            .await,
    );

    // без подтверждения пользователя (UV) и с чужим типом операции
    for (kind, flags) in [("webauthn.get", 0x01u8), ("webauthn.create", 0x05u8)] {
        let options = app
            .send("/v1/auth/access/passkey/options", &site, None)
            .await;
        let body = key.assert_with(&options.body["options"], ORIGIN, kind, flags);
        rejected(
            &app.send("/v1/auth/access/passkey/verify", &site, Some(body))
                .await,
        );
    }
    // чужое происхождение страницы
    let options = app
        .send("/v1/auth/access/passkey/options", &site, None)
        .await;
    let body = key.assert(&options.body["options"], "https://evil.example");
    rejected(
        &app.send("/v1/auth/access/passkey/verify", &site, Some(body))
            .await,
    );
    // ответ без параметров вообще
    let r = app
        .send(
            "/v1/auth/access/passkey/verify",
            &site,
            Some(json!({
                "id": "AA", "client_data_json": "AA", "authenticator_data": "AA", "signature": "AA"
            })),
        )
        .await;
    rejected(&r);
}

#[sqlx::test]
async fn passkey_endpoints_hide_from_non_admins_and_need_a_same_origin_https_request(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool.clone(), "member").await;
    let site = app.site_sign_in(USER_TG).await;
    for path in [
        "/v1/auth/access/passkey/options",
        "/v1/auth/access/passkey/verify",
    ] {
        let r = app.send(path, &site, Some(json!({}))).await;
        assert_ne!(r.status, StatusCode::OK, "{path}");
    }
    assert_eq!(
        app.send("/v1/auth/access/passkey/options", &site, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // администратор без ключей: параметров входа нет
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    assert_eq!(
        app.send("/v1/auth/access/passkey/options", &site, None)
            .await
            .status,
        StatusCode::CONFLICT
    );
    // http на настоящем домене: WebAuthn не работает, сервер отказывает заранее
    let admin = app.elevate(&site).await;
    let r = app
        .web(
            Method::POST,
            "/v1/admin/passkeys/options",
            Some(&admin),
            &[
                ("x-requested-with", "anime-hub"),
                ("origin", "http://site.example"),
                ("host", HOST),
            ],
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
}

#[sqlx::test]
async fn registration_rejects_replays_a_mismatched_id_duplicates_and_bad_names(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
    let key = Authenticator::new(6);

    let options = app.send("/v1/admin/passkeys/options", &admin, None).await;
    let mut body = key.register(&options.body["options"], ORIGIN);
    body["name"] = json!("Ключ");
    // подменённый идентификатор
    let mut wrong_id = body.clone();
    wrong_id["id"] = json!("AAAA");
    let r = app.send("/v1/admin/passkeys", &admin, Some(wrong_id)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{:?}", r.body);
    // вызов уже потрачен предыдущей попыткой
    let r = app
        .send("/v1/admin/passkeys", &admin, Some(body.clone()))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // чужое происхождение
    let options = app.send("/v1/admin/passkeys/options", &admin, None).await;
    let mut foreign = key.register(&options.body["options"], "https://evil.example");
    foreign["name"] = json!("Ключ");
    assert_eq!(
        app.send("/v1/admin/passkeys", &admin, Some(foreign))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // плохие имена
    for name in ["", "   ", &"я".repeat(65), "a\nb"] {
        let options = app.send("/v1/admin/passkeys/options", &admin, None).await;
        let mut body = key.register(&options.body["options"], ORIGIN);
        body["name"] = json!(name);
        let r = app.send("/v1/admin/passkeys", &admin, Some(body)).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{name:?}: {:?}", r.body);
    }
    assert_eq!(
        app.count("select count(*) from hub.admin_passkeys").await,
        0
    );

    // дубликат того же ключа
    assert_eq!(
        app.add_passkey(&admin, &key, "Один").await.status,
        StatusCode::CREATED
    );
    assert_eq!(
        app.add_passkey(&admin, &key, "Тот же").await.status,
        StatusCode::CONFLICT
    );
    // уже зарегистрированные ключи уходят в excludeCredentials
    let options = app.send("/v1/admin/passkeys/options", &admin, None).await;
    assert_eq!(
        options.body["options"]["excludeCredentials"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(options.body["options"]["attestation"], "none");
    assert_eq!(
        options.body["options"]["authenticatorSelection"]["userVerification"],
        "required"
    );
    assert_eq!(options.body["options"]["pubKeyCredParams"][0]["alg"], -7);
}

#[sqlx::test]
async fn one_admin_holds_at_most_ten_passkeys(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
    for i in 0..10u8 {
        let r = app
            .add_passkey(&admin, &Authenticator::new(20 + i), "k")
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{i}: {:?}", r.body);
    }
    let r = app
        .add_passkey(&admin, &Authenticator::new(99), "лишний")
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

#[sqlx::test]
async fn removing_a_passkey_is_audited_and_the_session_confirmation_keeps_working(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(ADMIN_TG).await;
    let admin = app.elevate(&site).await;
    let key = Authenticator::new(7);
    let added = app.add_passkey(&admin, &key, "Ключ").await;
    let id = added.body["id"].as_i64().unwrap();

    // чужого и несуществующего ключа нет
    let r = app
        .web(
            Method::DELETE,
            "/v1/admin/passkeys/99999",
            Some(&admin),
            &marker(),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = app
        .web(
            Method::DELETE,
            &format!("/v1/admin/passkeys/{id}"),
            Some(&admin),
            &marker(),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    assert_eq!(
        app.count("select count(*) from hub.audit_log where action = 'passkey.remove'")
            .await,
        1
    );
    // ключей не осталось: админку по-прежнему открывает подтверждение сайтовой сессии
    let again = app.send("/v1/auth/access/session", &site, None).await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn passkeys_of_one_admin_are_invisible_to_another(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site_a = app.site_sign_in(ADMIN_TG).await;
    let admin_a = app.elevate(&site_a).await;
    let key = Authenticator::new(8);
    let added = app.add_passkey(&admin_a, &key, "Мой").await;
    let id = added.body["id"].as_i64().unwrap();

    let site_b = app.site_sign_in(ADMIN_TG + 1).await;
    let admin_b = app.elevate(&site_b).await;
    let list = app
        .web(Method::GET, "/v1/admin/passkeys", Some(&admin_b), &[], None)
        .await;
    assert_eq!(list.body, json!([]));
    let r = app
        .web(
            Method::DELETE,
            &format!("/v1/admin/passkeys/{id}"),
            Some(&admin_b),
            &marker(),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // чужим ключом второй администратор войти не может: ключа B ещё нет, но и A-ключ ему не подходит
    app.add_passkey(&admin_b, &Authenticator::new(9), "Б").await;
    let mut a_key = Authenticator::new(8);
    let options = app
        .send("/v1/auth/access/passkey/options", &site_b, None)
        .await;
    let body = a_key.assert(&options.body["options"], ORIGIN);
    let r = app
        .send("/v1/auth/access/passkey/verify", &site_b, Some(body))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}
