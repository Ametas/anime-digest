//! Интеграционные тесты hub-домена: авторизация, профиль, лимиты, рефералы, админка.
//! Запуск: `make test-db` (нужны Postgres и Redis).

use crate::common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;

// ---------- 1. авторизация ----------

#[sqlx::test]
async fn scopes_are_enforced(pool: PgPool) {
    let app = TestApp::new(pool).await;

    // без токена и с неверным токеном
    assert_eq!(
        app.call(Method::GET, "/v1/ping", None, None, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.call(Method::GET, "/v1/ping", Some("nope"), None, None)
            .await
            .code(),
        "unauthorized"
    );

    // обычный бот не может платёжные и админские эндпоинты
    let r = app
        .post(
            "/v1/payments/invoices",
            TOK_DIARY,
            1,
            json!({ "plan_code": "pro" }),
        )
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::FORBIDDEN, "forbidden"));
    let r = app
        .call(
            Method::GET,
            "/v1/payments/by-charge/x",
            Some(TOK_SUBS),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = app
        .call(
            Method::GET,
            "/v1/admin/users/1",
            Some(TOK_DIARY),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // бот-хаб (payments) тоже не админ
    let r = app
        .call(Method::GET, "/v1/admin/users/1", Some(TOK_HUB), None, None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // админский токен не бот: пользовательские эндпоинты закрыты
    let r = app
        .call(Method::GET, "/v1/me", Some(TOK_ADMIN), Some(1), None)
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::FORBIDDEN, "forbidden"));
    // а свои пути открыты: пользователя нет — 404, не 403
    let r = app
        .call(
            Method::GET,
            "/v1/admin/users/424242",
            Some(TOK_ADMIN),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // ping показывает права
    let r = app
        .call(Method::GET, "/v1/ping", Some(TOK_HUB), None, None)
        .await;
    assert_eq!(r.body["service"], "hub");
    assert_eq!(r.body["scopes"], json!(["bot", "payments", "support"]));
}

#[sqlx::test]
async fn on_behalf_of_is_required_and_validated(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app
        .call(Method::GET, "/v1/me", Some(TOK_DIARY), None, None)
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_payload")
    );
    for bad in ["abc", "-5", "0", ""] {
        let r = app
            .call_with(
                Method::GET,
                "/v1/me",
                Some(TOK_DIARY),
                None,
                None,
                &[("x-on-behalf-of", bad)],
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad:?}");
    }
    assert_eq!(
        app.count("select count(*) from hub.users").await,
        0,
        "мусор не создаёт пользователей"
    );
}

#[sqlx::test]
async fn user_is_created_on_first_call_exactly_once(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let first = app.get("/v1/me", TOK_DIARY, 5001).await;
    assert_eq!(first.status, StatusCode::OK);
    let again = app.get("/v1/me", TOK_SUBS, 5001).await; // другой бот — тот же пользователь
    assert_eq!(first.body["user_id"], again.body["user_id"]);
    assert_eq!(first.body["language"], "ru");
    assert_eq!(first.body["timezone"], "Europe/Moscow");
    assert_eq!(app.events("user.created").await, 1);
    assert_eq!(app.count("select count(*) from hub.identities").await, 1);
}

#[sqlx::test]
async fn errors_are_problem_json_with_request_id(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app
        .call_with(
            Method::GET,
            "/v1/me",
            Some("bad"),
            Some(1),
            None,
            &[("x-request-id", "req-abc_123")],
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.headers["content-type"], "application/problem+json");
    assert_eq!(
        r.headers["x-request-id"], "req-abc_123",
        "идентификатор вызывающего сохраняется"
    );
    assert_eq!(r.body["request_id"], "req-abc_123");
    assert_eq!(r.body["status"], 401);
    assert_eq!(r.body["code"], "unauthorized");
    assert!(r.body["type"].as_str().unwrap().ends_with("/unauthorized"));

    // без идентификатора — выдаём свой; небезопасный (пробелы) заменяем
    let r = app
        .call(Method::GET, "/v1/ping", Some(TOK_DIARY), None, None)
        .await;
    assert!(!r.headers["x-request-id"].to_str().unwrap().is_empty());
    let r = app
        .call_with(
            Method::GET,
            "/v1/ping",
            Some(TOK_DIARY),
            None,
            None,
            &[("x-request-id", "bad id with spaces")],
        )
        .await;
    assert_ne!(r.headers["x-request-id"], "bad id with spaces");

    // неверное тело и неизвестный маршрут тоже problem+json
    let r = app
        .call(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(1),
            Some(json!({ "timezone": 5 })),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_payload")
    );
    let r = app
        .call(Method::GET, "/v1/nothing", Some(TOK_DIARY), Some(1), None)
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::NOT_FOUND, "not_found"));
}

#[sqlx::test]
async fn rate_limits_apply_per_user_and_per_token(pool: PgPool) {
    let app = TestApp::with_vars(
        pool,
        &[
            ("RATE_LIMIT_USER_PER_MIN", "3"),
            ("RATE_LIMIT_TOKEN_PER_MIN", "10"),
        ],
    )
    .await;
    for _ in 0..3 {
        assert_eq!(
            app.get("/v1/me", TOK_DIARY, 7001).await.status,
            StatusCode::OK
        );
    }
    let limited = app.get("/v1/me", TOK_DIARY, 7001).await;
    assert_eq!(
        (limited.status, limited.code()),
        (StatusCode::TOO_MANY_REQUESTS, "rate_limited")
    );
    assert!(limited.headers.contains_key("retry-after"));
    // другой пользователь не затронут
    assert_eq!(
        app.get("/v1/me", TOK_DIARY, 7002).await.status,
        StatusCode::OK
    );

    // лимит токена: всего 10 запросов в минуту, остальные 429; другой токен не затронут
    let mut limited_by_token = 0;
    for i in 0..12 {
        let r = app.get("/v1/me", TOK_SUBS, 7100 + i).await;
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            limited_by_token += 1;
        }
    }
    assert!(
        limited_by_token >= 2,
        "лимит токена не сработал: {limited_by_token}"
    );
    assert_eq!(
        app.call(Method::GET, "/v1/ping", Some(TOK_HUB), None, None)
            .await
            .status,
        StatusCode::OK
    );
}

// ---------- профиль и настройки ----------

/// Часовые пояса из кнопок бота-хаба (`bots/hub/views.go`) берём прямо из его исходника: список не разъедется с проверкой в API.
#[sqlx::test]
async fn every_timezone_button_of_the_hub_bot_is_accepted(pool: PgPool) {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../bots/hub/views.go"))
        .expect("bots/hub/views.go");
    let block = src
        .split("var commonTimezones = []tzOption{")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("список commonTimezones");
    let names: Vec<&str> = block
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|s| s.is_ascii() && !s.is_empty())
        .collect();
    assert!(names.len() >= 15, "список не разобран: {names:?}");

    let app = TestApp::new(pool).await;
    for name in names {
        let r = app
            .call(
                Method::PATCH,
                "/v1/me",
                Some(TOK_HUB),
                Some(3002),
                Some(json!({ "timezone": name })),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{name}: {:?}", r.body);
    }
}

#[sqlx::test]
async fn timezone_language_and_settings_are_validated(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let u = 3001;

    let r = app
        .call(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(u),
            Some(json!({ "timezone": "europe/berlin" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        r.body["timezone"], "Europe/Berlin",
        "сохраняется каноническое написание"
    );
    for bad in [
        "Mars/Base",
        "",
        "Europe/Moscow; drop table",
        "x".repeat(70).as_str(),
    ] {
        let r = app
            .call(
                Method::PATCH,
                "/v1/me",
                Some(TOK_DIARY),
                Some(u),
                Some(json!({ "timezone": bad })),
            )
            .await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::BAD_REQUEST, "invalid_payload"),
            "{bad:?}"
        );
    }
    let r = app
        .call(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(u),
            Some(json!({ "language": "de" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = app
        .call(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(u),
            Some(json!({ "language": "en", "display_name": "  Анна  " })),
        )
        .await;
    assert_eq!(
        (r.body["language"].as_str(), r.body["display_name"].as_str()),
        (Some("en"), Some("Анна"))
    );
    let r = app
        .call(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(u),
            Some(json!({ "unknown": 1 })),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::BAD_REQUEST,
        "неизвестные поля отклоняются"
    );

    // настройки: формат времени, тихие часы парой
    let ok = json!({ "digest_time": "08:30", "notifications_enabled": false, "quiet_from": "23:00", "quiet_to": "07:00" });
    let r = app.put("/v1/me/settings", TOK_DIARY, u, ok).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["digest_time"], "08:30");
    assert_eq!(r.body["quiet_from"], "23:00");
    for bad in [
        json!({ "digest_time": "25:00", "notifications_enabled": true }),
        json!({ "digest_time": "8:30", "notifications_enabled": true }),
        json!({ "digest_time": "08:30", "notifications_enabled": true, "quiet_from": "22:00" }),
    ] {
        assert_eq!(
            app.put("/v1/me/settings", TOK_DIARY, u, bad).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    // очистка тихих часов
    let r = app
        .put(
            "/v1/me/settings",
            TOK_DIARY,
            u,
            json!({ "digest_time": "09:00", "notifications_enabled": true }),
        )
        .await;
    assert!(r.body["quiet_from"].is_null() && r.body["quiet_to"].is_null());
    let me = app.get("/v1/me", TOK_DIARY, u).await;
    assert_eq!(me.body["settings"]["digest_time"], "09:00");
}

#[sqlx::test]
async fn bot_state_tracks_start_block_unblock_and_throttles_seen(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let u = 3101;
    let state = |event: &'static str| json!({ "event": event, "chat_id": u });

    let r = app
        .post("/v1/me/bot-state", TOK_DIARY, u, state("start"))
        .await;
    assert_eq!(
        (r.status, r.body["status"].as_str()),
        (StatusCode::OK, Some("active")),
        "{:?}",
        r.body
    );
    assert_eq!(r.body["bot_code"], "diary");
    assert_eq!(r.body["language"], "ru", "бот говорит на языке профиля");
    sqlx::query("update hub.users set language = 'en'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(app.events("user.started_bot").await, 1);

    // повторный seen в пределах минуты не пишет last_seen_at
    let a = app
        .post("/v1/me/bot-state", TOK_DIARY, u, state("seen"))
        .await;
    let b = app
        .post("/v1/me/bot-state", TOK_DIARY, u, state("seen"))
        .await;
    assert_eq!(a.body["last_seen_at"], b.body["last_seen_at"]);
    assert_eq!(b.body["language"], "en");

    // блокировка: событие один раз, повтор не плодит событий
    let r = app
        .post("/v1/me/bot-state", TOK_DIARY, u, state("blocked"))
        .await;
    assert_eq!(r.body["status"], "blocked");
    app.post("/v1/me/bot-state", TOK_DIARY, u, state("blocked"))
        .await;
    assert_eq!(app.events("user.blocked_bot").await, 1);

    // разблокировка
    let r = app
        .post("/v1/me/bot-state", TOK_DIARY, u, state("unblocked"))
        .await;
    assert_eq!(r.body["status"], "active");
    assert_eq!(app.events("user.unblocked_bot").await, 1);

    // сообщение от заблокировавшего (значит, разблокировал) возвращает в active
    app.post("/v1/me/bot-state", TOK_DIARY, u, state("blocked"))
        .await;
    let r = app
        .post("/v1/me/bot-state", TOK_DIARY, u, state("seen"))
        .await;
    assert_eq!(r.body["status"], "active");
    assert_eq!(app.events("user.unblocked_bot").await, 2);

    // бота нет в реестре hub.bots: понятная ошибка, а не 500
    let other = app
        .post("/v1/me/bot-state", TOK_SUBS, u, state("start"))
        .await;
    assert_eq!(
        (other.status, other.code()),
        (StatusCode::NOT_FOUND, "not_found"),
        "{:?}",
        other.body
    );
    // у другого зарегистрированного бота своя связь
    let hub = app
        .post("/v1/me/bot-state", TOK_HUB, u, state("start"))
        .await;
    assert_eq!(hub.body["bot_code"], "hub");
    assert_eq!(app.count("select count(*) from hub.user_bots").await, 2);
}

#[sqlx::test]
async fn bot_registry_lists_bots_and_bots_register_their_own_username(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app
        .call(Method::GET, "/v1/bots", Some(TOK_DIARY), None, None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let find = |list: &serde_json::Value, code: &str| {
        let bots = list.as_array().unwrap();
        bots.iter().find(|b| b["code"] == code).cloned()
    };
    assert!(find(&r.body, "hub").is_some());
    let diary = find(&r.body, "diary").unwrap();
    assert!(diary["url"].is_null(), "username ещё не сообщён");
    // служебных ботов в списке нет
    assert!(find(&r.body, "moderation").is_none() && find(&r.body, "announcer").is_none());

    let r = app
        .call(
            Method::PUT,
            "/v1/bots/self",
            Some(TOK_HUB),
            None,
            Some(json!({ "username": "@anime_hub_bot" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["url"], "https://t.me/anime_hub_bot");
    let r = app
        .call(Method::GET, "/v1/bots", Some(TOK_DIARY), None, None)
        .await;
    assert_eq!(
        find(&r.body, "hub").unwrap()["url"],
        "https://t.me/anime_hub_bot",
        "ссылка на хаб видна всем ботам"
    );
    // миниапп включили в BotFather: после перезапуска хаб сообщает об этом, и появляется ссылка
    assert!(find(&r.body, "hub").unwrap()["app_url"].is_null());
    let r = app
        .call(
            Method::PUT,
            "/v1/bots/self",
            Some(TOK_HUB),
            None,
            Some(json!({ "username": "anime_hub_bot", "mini_app": true })),
        )
        .await;
    assert_eq!(r.body["app_url"], "https://t.me/anime_hub_bot?startapp");
    // скрытый бот из списка пропадает, но регистрируется как прежде
    sqlx::query("update hub.bots set visible = false where code = 'hub'")
        .execute(&app.pool)
        .await
        .unwrap();
    let r = app
        .call(
            Method::PUT,
            "/v1/bots/self",
            Some(TOK_HUB),
            None,
            Some(json!({ "username": "anime_hub_bot" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = app
        .call(Method::GET, "/v1/bots", Some(TOK_DIARY), None, None)
        .await;
    assert!(find(&r.body, "hub").is_none(), "{:?}", r.body);

    // бот правит только свою строку; мусорное имя отклоняется; бота нет в реестре — 404
    let r = app
        .call(
            Method::PUT,
            "/v1/bots/self",
            Some(TOK_DIARY),
            None,
            Some(json!({ "username": "bad name!" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = app
        .call(
            Method::PUT,
            "/v1/bots/self",
            Some(TOK_SUBS),
            None,
            Some(json!({ "username": "subs_bot" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.count("select count(*) from hub.bots where username is not null")
            .await,
        1
    );
}

#[sqlx::test]
async fn plans_list_shows_active_plans_with_features(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app
        .call(Method::GET, "/v1/plans", Some(TOK_DIARY), None, None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let pro = r
        .body
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["code"] == "pro")
        .unwrap();
    assert_eq!(
        (pro["price_stars"].as_i64(), pro["period_days"].as_i64()),
        (Some(299), Some(30))
    );
    let max = pro["features"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "diary.max_entries")
        .unwrap();
    assert!(
        max["limit"].is_null() && max["enabled"] == true,
        "Pro: безлимит"
    );
    exec(
        &app,
        "update billing.plans set is_active = false where code = 'pro'",
    )
    .await;
    let r = app
        .call(Method::GET, "/v1/plans", Some(TOK_DIARY), None, None)
        .await;
    assert_eq!(
        r.body.as_array().unwrap().len(),
        1,
        "неактивные тарифы скрыты"
    );
}

async fn exec(app: &TestApp, sql: &'static str) {
    sqlx::query(sql).execute(&app.pool).await.unwrap();
}

// ---------- 2. лимиты ----------

#[sqlx::test]
async fn free_user_sees_free_plan_and_limits(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let r = app.get("/v1/me/entitlements", TOK_DIARY, 4001).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["plan"]["code"], "free");
    let max = r.body["features"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "diary.max_entries")
        .unwrap()
        .clone();
    assert_eq!(
        (
            max["limit"].as_i64(),
            max["used"].as_i64(),
            max["remaining"].as_i64()
        ),
        (Some(300), Some(0), Some(300))
    );
    assert_eq!(max["period"], "none");
    let import = r.body["features"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "diary.import")
        .unwrap()
        .clone();
    assert_eq!(import["enabled"], true, "импорт открыт всем");

    assert_eq!(
        app.get("/v1/me/features/diary.max_entries", TOK_SUBS, 4001)
            .await
            .body["limit"],
        300
    );
    assert_eq!(
        app.get("/v1/me/features/nope.nope", TOK_DIARY, 4001)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn pro_limits_are_visible_immediately_in_every_bot(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert_eq!(app.plan_of(4101).await, "free");
    assert_eq!(app.grant_pro(4101, 30).await.status, StatusCode::OK);
    for token in [TOK_DIARY, TOK_SUBS, TOK_HUB] {
        let r = app
            .get("/v1/me/features/diary.max_entries", token, 4101)
            .await;
        assert_eq!(
            (r.body["enabled"].as_bool(), r.body["limit"].is_null()),
            (Some(true), true),
            "{token}"
        );
    }
    assert_eq!(app.plan_of(4101).await, "pro");
}

async fn consume_in_parallel(app: &Arc<TestApp>, user: i64, key: &str, n: usize) -> Vec<Resp> {
    let barrier = Arc::new(tokio::sync::Barrier::new(n));
    let mut tasks = Vec::new();
    for _ in 0..n {
        let (app, barrier, key) = (app.clone(), barrier.clone(), key.to_string());
        tasks.push(tokio::spawn(async move {
            barrier.wait().await;
            app.post(&format!("/v1/me/usage/{key}"), TOK_DIARY, user, json!({}))
                .await
        }));
    }
    let mut out = Vec::new();
    for t in tasks {
        out.push(t.await.unwrap());
    }
    out
}

#[sqlx::test]
async fn usage_is_atomic_under_50_parallel_requests(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool).await);
    let user = 4201;
    let uid = app.user_id(user).await;
    sqlx::query("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit) values ($1, 'diary.max_entries', true, 10)")
        .bind(uid)
        .execute(&app.pool)
        .await
        .unwrap();

    let responses = consume_in_parallel(&app, user, "diary.max_entries", 50).await;
    let ok = responses
        .iter()
        .filter(|r| r.status == StatusCode::OK)
        .count();
    let exceeded = responses
        .iter()
        .filter(|r| r.status == StatusCode::TOO_MANY_REQUESTS && r.code() == "limit_exceeded")
        .count();
    assert_eq!((ok, exceeded), (10, 40), "ровно 10 успешных при лимите 10");
    let used: i64 =
        sqlx::query_scalar("select used from billing.usage_counters where user_id = $1")
            .bind(uid)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(used, 10, "счётчик не вышел за лимит");
    let f = app
        .get("/v1/me/features/diary.max_entries", TOK_DIARY, user)
        .await;
    assert_eq!(
        (f.body["used"].as_i64(), f.body["remaining"].as_i64()),
        (Some(10), Some(0))
    );

    let last = responses
        .iter()
        .find(|r| r.code() == "limit_exceeded")
        .unwrap();
    assert_eq!(last.body["extra"]["limit"], 10);
}

#[sqlx::test]
async fn unlimited_plan_never_hits_a_limit(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool).await);
    let user = 4301;
    assert_eq!(app.grant_pro(user, 30).await.status, StatusCode::OK);
    let responses = consume_in_parallel(&app, user, "diary.max_entries", 50).await;
    assert!(
        responses.iter().all(|r| r.status == StatusCode::OK),
        "безлимитный тариф не упирается"
    );
    let r = app
        .get("/v1/me/features/diary.max_entries", TOK_DIARY, user)
        .await;
    assert_eq!(
        (r.body["used"].as_i64(), r.body["remaining"].is_null()),
        (Some(50), true)
    );
}

#[sqlx::test]
async fn disabled_features_and_bad_requests_are_rejected(pool: PgPool) {
    let app = TestApp::new(pool).await;
    exec(&app, "insert into billing.features (key, bot_code, kind, description, period) values ('diary.exports', 'diary', 'limit', 'Exports', 'day')").await;
    exec(&app, "insert into billing.plan_features (plan_code, feature_key, enabled, int_limit) values ('free', 'diary.exports', false, null), ('pro', 'diary.exports', true, 5)").await;

    // выключена на тарифе
    let r = app
        .post("/v1/me/usage/diary.exports", TOK_DIARY, 4401, json!({}))
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "feature_disabled")
    );
    assert_eq!(r.body["extra"]["feature"], "diary.exports");
    // флаг — не лимит; неизвестный ключ; плохое количество
    assert_eq!(
        app.post("/v1/me/usage/diary.import", TOK_DIARY, 4401, json!({}))
            .await
            .code(),
        "invalid_payload"
    );
    assert_eq!(
        app.post("/v1/me/usage/nope.nope", TOK_DIARY, 4401, json!({}))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    for amount in [0, -1, 1001] {
        let r = app
            .post(
                "/v1/me/usage/diary.max_entries",
                TOK_DIARY,
                4401,
                json!({ "amount": amount }),
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "amount {amount}");
    }
    // тело необязательно; amount > 1 списывает сразу
    let r = app
        .call(
            Method::POST,
            "/v1/me/usage/diary.max_entries",
            Some(TOK_DIARY),
            Some(4401),
            None,
        )
        .await;
    assert_eq!(
        (r.status, r.body["used"].as_i64()),
        (StatusCode::OK, Some(1))
    );
    let r = app
        .post(
            "/v1/me/usage/diary.max_entries",
            TOK_DIARY,
            4401,
            json!({ "amount": 5 }),
        )
        .await;
    assert_eq!(r.body["used"], 6);

    // на Pro та же фича включена с лимитом 5 в день
    assert_eq!(app.grant_pro(4402, 30).await.status, StatusCode::OK);
    let r = app
        .post(
            "/v1/me/usage/diary.exports",
            TOK_DIARY,
            4402,
            json!({ "amount": 5 }),
        )
        .await;
    assert_eq!(
        (r.status, r.body["remaining"].as_i64()),
        (StatusCode::OK, Some(0))
    );
    let r = app
        .post("/v1/me/usage/diary.exports", TOK_DIARY, 4402, json!({}))
        .await;
    assert_eq!(r.code(), "limit_exceeded");
}

#[sqlx::test]
async fn usage_periods_follow_the_users_timezone(pool: PgPool) {
    let app = TestApp::new(pool).await;
    exec(&app, "insert into billing.features (key, bot_code, kind, period) values ('diary.daily', 'diary', 'limit', 'day'), ('diary.monthly', 'diary', 'limit', 'month')").await;
    exec(&app, "insert into billing.plan_features (plan_code, feature_key, enabled, int_limit) values ('free', 'diary.daily', true, 2), ('free', 'diary.monthly', true, 3)").await;
    let user = 4501;
    app.call(
        Method::PATCH,
        "/v1/me",
        Some(TOK_DIARY),
        Some(user),
        Some(json!({ "timezone": "Pacific/Kiritimati" })),
    )
    .await;

    let day = app
        .post("/v1/me/usage/diary.daily", TOK_DIARY, user, json!({}))
        .await;
    let expected_day: chrono::NaiveDate =
        sqlx::query_scalar("select (now() at time zone 'Pacific/Kiritimati')::date")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(day.body["period_start"], expected_day.to_string());
    let month = app
        .post("/v1/me/usage/diary.monthly", TOK_DIARY, user, json!({}))
        .await;
    assert!(
        month.body["period_start"]
            .as_str()
            .unwrap()
            .ends_with("-01"),
        "начало месяца"
    );

    // счётчик прошлого периода не мешает новому
    let uid = app.user_id(user).await;
    sqlx::query("insert into billing.usage_counters (user_id, feature_key, period_start, used) values ($1, 'diary.daily', date '2000-01-01', 2)").bind(uid).execute(&app.pool).await.unwrap();
    let again = app
        .post("/v1/me/usage/diary.daily", TOK_DIARY, user, json!({}))
        .await;
    assert_eq!(
        again.body["used"], 2,
        "сегодня уже два использования: 1 + 1, старый период не в счёт"
    );
}

// ---------- 6. рефералы ----------

async fn referral_code(app: &TestApp, user: i64) -> String {
    app.get("/v1/me", TOK_DIARY, user).await.body["referral_code"]
        .as_str()
        .unwrap()
        .to_string()
}

#[sqlx::test]
async fn referral_is_attributed_once_only_for_newly_created_users(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let referrer = 6001;
    let code = referral_code(&app, referrer).await;

    // новый пользователь с кодом: привязан, событие записано
    let r = app
        .call_with(
            Method::GET,
            "/v1/me",
            Some(TOK_HUB),
            Some(6002),
            None,
            &[("x-referral-code", &code)],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let stats = app.get("/v1/me/referrals", TOK_DIARY, referrer).await;
    assert_eq!(
        (
            stats.body["invited_total"].as_i64(),
            stats.body["invited_paid"].as_i64()
        ),
        (Some(1), Some(0))
    );
    assert_eq!(stats.body["code"], code.as_str());
    assert_eq!(stats.body["start_param"], format!("ref_{code}"));
    assert_eq!(app.events("referral.attributed").await, 1);

    // самореферал: владелец идёт по собственной ссылке — ничего
    app.call_with(
        Method::GET,
        "/v1/me",
        Some(TOK_HUB),
        Some(referrer),
        None,
        &[("x-referral-code", &code)],
    )
    .await;
    // повторная привязка существующего пользователя и перезапись приглашающего — ничего
    let other = referral_code(&app, 6003).await;
    app.call_with(
        Method::GET,
        "/v1/me",
        Some(TOK_HUB),
        Some(6002),
        None,
        &[("x-referral-code", &other)],
    )
    .await;
    app.call_with(
        Method::GET,
        "/v1/me",
        Some(TOK_HUB),
        Some(6001),
        None,
        &[("x-referral-code", &other)],
    )
    .await;
    // мусорный и неизвестный коды игнорируются, пользователь создаётся без реферала
    for bad in ["zzz", "ffffffffff", "'; drop table", ""] {
        let r = app
            .call_with(
                Method::GET,
                "/v1/me",
                Some(TOK_HUB),
                Some(6100 + bad.len() as i64),
                None,
                &[("x-referral-code", bad)],
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{bad:?}");
    }
    assert_eq!(
        app.get("/v1/me/referrals", TOK_DIARY, referrer).await.body["invited_total"],
        1
    );
    assert_eq!(
        app.get("/v1/me/referrals", TOK_DIARY, 6003).await.body["invited_total"],
        0
    );
    assert_eq!(app.events("referral.attributed").await, 1);
}

#[sqlx::test]
async fn referral_reward_is_off_by_default(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let code = referral_code(&app, 6201).await;
    app.call_with(
        Method::GET,
        "/v1/me",
        Some(TOK_HUB),
        Some(6202),
        None,
        &[("x-referral-code", &code)],
    )
    .await;
    let (_, paid) = app.buy_subscription(6202, "ch-ref-off").await;
    assert_eq!(paid.status, StatusCode::OK, "{:?}", paid.body);
    assert_eq!(app.plan_of(6201).await, "free", "награда выключена");
    assert_eq!(
        app.count("select count(*) from billing.subscriptions where source = 'referral'")
            .await,
        0
    );
    // но статистика видит оплатившего
    assert_eq!(
        app.get("/v1/me/referrals", TOK_DIARY, 6201).await.body["invited_paid"],
        1
    );
}

#[sqlx::test]
async fn referral_reward_when_enabled_is_granted_once_on_first_payment(pool: PgPool) {
    let app = TestApp::with_vars(
        pool,
        &[
            ("REFERRAL_REWARD_ENABLED", "true"),
            ("REFERRAL_REWARD_DAYS", "7"),
        ],
    )
    .await;
    let code = referral_code(&app, 6301).await;
    app.call_with(
        Method::GET,
        "/v1/me",
        Some(TOK_HUB),
        Some(6302),
        None,
        &[("x-referral-code", &code)],
    )
    .await;
    assert_eq!(
        app.get("/v1/me/referrals", TOK_DIARY, 6301).await.body["reward"]["enabled"],
        true
    );

    let (payload, paid) = app.buy_subscription(6302, "ch-ref-1").await;
    assert_eq!(paid.status, StatusCode::OK);
    assert_eq!(app.plan_of(6301).await, "pro", "приглашающий получил Pro");
    let reward: (String, i64) = sqlx::query_as(
        "select source, extract(epoch from ends_at - starts_at)::bigint / 86400 from billing.subscriptions where source = 'referral'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(reward, ("referral".to_string(), 7));

    // повторная доставка, продление и вторая покупка того же приглашённого не дают награду снова
    app.pay(
        6302,
        &payload,
        "ch-ref-1",
        Flags {
            first: true,
            ..Flags::default()
        },
    )
    .await;
    app.pay(
        6302,
        &payload,
        "ch-ref-2",
        Flags {
            renewal: true,
            ..Flags::default()
        },
    )
    .await;
    assert_eq!(
        app.count("select count(*) from billing.subscriptions where source = 'referral'")
            .await,
        1
    );
}

// ---------- 5. админка ----------

#[sqlx::test]
async fn admin_grant_and_revoke_write_audit_and_events(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 8001;
    let granted = app.grant_pro(user, 30).await;
    assert_eq!(granted.status, StatusCode::OK, "{:?}", granted.body);
    assert_eq!(
        (
            granted.body["source"].as_str(),
            granted.body["auto_renew"].as_bool()
        ),
        (Some("grant"), Some(false))
    );
    assert_eq!(app.plan_of(user).await, "pro");

    let audit: (String, String, String) = sqlx::query_as("select actor_type, actor_id, action from hub.audit_log where action = 'subscription.grant'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        audit,
        (
            "admin".to_string(),
            "admin:ops".to_string(),
            "subscription.grant".to_string()
        )
    );
    assert_eq!(app.events("subscription.activated").await, 1);

    // повторная выдача продлевает с конца текущей (время не теряется)
    let second = app.grant_pro(user, 30).await;
    let first_end = granted.body["ends_at"].as_str().unwrap();
    assert_eq!(
        second.body["starts_at"].as_str().map(|s| &s[..16]),
        Some(&first_end[..16])
    );

    // просмотр
    let view = app
        .call(
            Method::GET,
            &format!("/v1/admin/users/{user}"),
            Some(TOK_ADMIN),
            None,
            None,
        )
        .await;
    assert_eq!(view.status, StatusCode::OK);
    assert_eq!(view.body["subscriptions"].as_array().unwrap().len(), 2);
    assert_eq!(view.body["plan"]["code"], "pro");

    // отзыв: доступ уходит, аудит и событие записаны, повторный отзыв безопасен
    let id = granted.body["id"].as_i64().unwrap();
    let id2 = second.body["id"].as_i64().unwrap();
    for sub in [id, id2] {
        let r = app
            .call(
                Method::DELETE,
                &format!("/v1/admin/subscriptions/{sub}"),
                Some(TOK_ADMIN),
                None,
                None,
            )
            .await;
        assert_eq!(
            (r.status, r.body["subscription"]["status"].as_str()),
            (StatusCode::OK, Some("canceled")),
            "{:?}",
            r.body
        );
        assert_eq!(r.body["telegram_cancel_required"], false);
    }
    assert_eq!(app.plan_of(user).await, "free");
    assert_eq!(app.events("subscription.canceled").await, 2);
    let repeat = app
        .call(
            Method::DELETE,
            &format!("/v1/admin/subscriptions/{id}"),
            Some(TOK_ADMIN),
            None,
            None,
        )
        .await;
    assert_eq!(repeat.status, StatusCode::OK);
    assert_eq!(
        app.events("subscription.canceled").await,
        2,
        "повторный отзыв не плодит событий"
    );
    assert_eq!(
        app.count("select count(*) from hub.audit_log where action = 'subscription.revoke'")
            .await,
        2
    );
}

#[sqlx::test]
async fn admin_grant_validates_input(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let grant = |body: serde_json::Value| {
        app.call(
            Method::POST,
            "/v1/admin/users/8101/subscriptions",
            Some(TOK_ADMIN),
            None,
            Some(body),
        )
    };
    assert_eq!(
        grant(json!({ "plan_code": "pro", "days": 0, "reason": "x" }))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        grant(json!({ "plan_code": "pro", "days": 99999, "reason": "x" }))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        grant(json!({ "plan_code": "pro", "days": 5, "reason": "  " }))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        grant(json!({ "plan_code": "nope", "days": 5, "reason": "x" }))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // бессрочная выдача, повторная — конфликт
    assert_eq!(
        grant(json!({ "plan_code": "pro", "reason": "partner" }))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        grant(json!({ "plan_code": "pro", "days": 5, "reason": "x" }))
            .await
            .status,
        StatusCode::CONFLICT
    );
    let missing = app
        .call(
            Method::DELETE,
            "/v1/admin/subscriptions/999999",
            Some(TOK_ADMIN),
            None,
            None,
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn the_profile_says_which_menu_features_are_on(pool: PgPool) {
    let app = TestApp::with_vars(pool.clone(), &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    let me = app.get("/v1/me", TOK_DIARY, 1).await.body;
    assert_eq!(
        me["features"],
        json!({"recommendations": true, "identify": false, "speech_device": false})
    );
    // ответ на правку профиля такой же: клиент кладёт его на место прежнего
    let patched = app
        .call(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(1),
            Some(json!({"display_name": "Аня"})),
        )
        .await;
    assert_eq!(patched.body["features"]["recommendations"], true);
}
