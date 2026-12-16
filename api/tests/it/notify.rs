//! Уведомления о выходе серий, часть API: подписка, лимит тарифа, время уведомления (Free/Pro), реакция на уведомление.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 8101;
const OTHER: i64 = 8102;

async fn title(app: &TestApp, id: i64, status: &str) -> i64 {
    app.seed(&Fixture::new(
        id,
        &format!("Show {id}"),
        &format!("Шоу {id}"),
        status,
    ))
    .await
}

async fn call(
    app: &TestApp,
    method: Method,
    path: &str,
    user: i64,
    body: Option<Value>,
) -> common::Resp {
    app.call(method, path, Some(TOK_DIARY), Some(user), body)
        .await
}

async fn put_sub(app: &TestApp, user: i64, title: i64, body: Value) -> common::Resp {
    call(
        app,
        Method::PUT,
        &format!("/v1/me/notify/titles/{title}"),
        user,
        Some(body),
    )
    .await
}

async fn state(app: &TestApp, user: i64, title: i64) -> Value {
    call(
        app,
        Method::GET,
        &format!("/v1/me/notify/titles/{title}"),
        user,
        None,
    )
    .await
    .body
}

#[sqlx::test]
async fn subscribing_is_idempotent_listed_and_reversible(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let t = title(&app, 9001, "ongoing").await;
    let before = state(&app, USER, t).await;
    assert_eq!(
        (
            before["available"].as_bool(),
            before["subscribed"].as_bool()
        ),
        (Some(true), Some(false)),
        "{before}"
    );
    for _ in 0..2 {
        let r = put_sub(&app, USER, t, json!({})).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(r.body["subscribed"].as_bool(), Some(true));
    }
    assert_eq!(
        app.count("select count(*) from notify.subscriptions").await,
        1,
        "повтор не создаёт вторую подписку"
    );
    let list = call(&app, Method::GET, "/v1/me/notify/subscriptions", USER, None)
        .await
        .body;
    assert_eq!(
        (
            list["items"].as_array().map(Vec::len),
            list["used"].as_i64(),
            list["limit"].as_i64()
        ),
        (Some(1), Some(1), Some(3)),
        "{list}"
    );
    for _ in 0..2 {
        let r = call(
            &app,
            Method::DELETE,
            &format!("/v1/me/notify/titles/{t}"),
            USER,
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
    }
    assert_eq!(
        state(&app, USER, t).await["subscribed"].as_bool(),
        Some(false)
    );
    // можно подписаться снова: место в лимите вернулось
    assert_eq!(
        put_sub(&app, USER, t, json!({})).await.status,
        StatusCode::OK
    );
    let list = call(&app, Method::GET, "/v1/me/notify/subscriptions", USER, None)
        .await
        .body;
    assert_eq!(list["used"].as_i64(), Some(1), "{list}");
}

#[sqlx::test]
async fn a_finished_title_cannot_be_subscribed_and_the_state_says_why(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let done = title(&app, 9002, "released").await;
    let st = state(&app, USER, done).await;
    assert_eq!(
        (st["available"].as_bool(), st["unavailable_reason"].as_str()),
        (Some(false), Some("finished")),
        "{st}"
    );
    let r = put_sub(&app, USER, done, json!({})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert!(
        r.body.to_string().contains("notify_unavailable"),
        "{:?}",
        r.body
    );
    let missing = put_sub(&app, USER, 987_654_321, json!({})).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn the_plan_limit_is_enforced_and_released_on_unsubscribe(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let mut ids = Vec::new();
    for i in 0..4 {
        ids.push(title(&app, 9100 + i, "ongoing").await);
    }
    for t in &ids[..3] {
        assert_eq!(
            put_sub(&app, USER, *t, json!({})).await.status,
            StatusCode::OK
        );
    }
    let over = put_sub(&app, USER, ids[3], json!({})).await;
    assert_eq!(
        over.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        over.body
    );
    call(
        &app,
        Method::DELETE,
        &format!("/v1/me/notify/titles/{}", ids[0]),
        USER,
        None,
    )
    .await;
    assert_eq!(
        put_sub(&app, USER, ids[3], json!({})).await.status,
        StatusCode::OK,
        "место освободилось"
    );
    // повторная подписка на уже активный тайтл лимит не тратит
    assert_eq!(
        put_sub(&app, USER, ids[3], json!({})).await.status,
        StatusCode::OK
    );
}

#[sqlx::test]
async fn only_pro_chooses_the_time_and_the_text_is_parsed_by_the_api(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let get = |app: &TestApp| {
        let app = app.clone_for_tasks();
        async move {
            call(&app, Method::GET, "/v1/me/notify/settings", USER, None)
                .await
                .body
        }
    };
    let free = get(&app).await;
    assert_eq!(
        (
            free["lead_minutes"].as_i64(),
            free["custom_lead_allowed"].as_bool(),
            free["max_lead_minutes"].as_i64()
        ),
        (Some(15), Some(false), Some(180)),
        "{free}"
    );
    let denied = call(
        &app,
        Method::PUT,
        "/v1/me/notify/settings",
        USER,
        Some(json!({"lead": "1ч"})),
    )
    .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN, "{:?}", denied.body);

    assert_eq!(app.grant_pro(USER, 30).await.status, StatusCode::OK);
    for (text, minutes) in [
        ("1 час 25 минут", 85),
        ("3ч", 180),
        ("час 25", 85),
        ("0", 0),
        ("45 минут", 45),
    ] {
        let r = call(
            &app,
            Method::PUT,
            "/v1/me/notify/settings",
            USER,
            Some(json!({ "lead": text })),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{text}: {:?}", r.body);
        assert_eq!(r.body["lead_minutes"].as_i64(), Some(minutes), "{text}");
    }
    assert_eq!(get(&app).await["lead_minutes"].as_i64(), Some(45));
    for bad in [
        json!({"lead": "когда-нибудь"}),
        json!({"lead": "4 часа"}),
        json!({"lead_minutes": 181}),
        json!({}),
        json!({"lead": "1ч", "lead_minutes": 60}),
    ] {
        let r = call(
            &app,
            Method::PUT,
            "/v1/me/notify/settings",
            USER,
            Some(bad.clone()),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
    }
    // подсказка формата приходит в тексте ошибки, бот её только показывает
    let hint = call(
        &app,
        Method::PUT,
        "/v1/me/notify/settings",
        USER,
        Some(json!({"lead": "abc"})),
    )
    .await;
    assert!(
        hint.body.to_string().contains("1 час 25 минут"),
        "{:?}",
        hint.body
    );
    // тариф закончился: время возвращается к 15 минутам, выбор остаётся сохранённым
    sqlx::query("update billing.subscriptions set starts_at = now() - interval '2 days', ends_at = now() - interval '1 minute' where status = 'active'")
        .execute(&app.pool)
        .await
        .unwrap();
    let after = get(&app).await;
    assert_eq!(
        (
            after["lead_minutes"].as_i64(),
            after["custom_lead_allowed"].as_bool()
        ),
        (Some(15), Some(false)),
        "{after}"
    );
}

#[sqlx::test]
async fn ack_marks_the_reaction_and_unsubscribe_ends_the_subscription(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let uid = app.user_id(USER).await;
    app.user_id(OTHER).await;
    let t = title(&app, 9200, "ongoing").await;
    put_sub(&app, USER, t, json!({})).await;
    let ev: i64 = sqlx::query_scalar(
        "insert into catalog.schedule_events (title_id, provider, kind, episode, at, precision)
         values ($1, 'shikimori', 'air_jp', 3, now() + interval '10 minutes', 'exact') returning id",
    )
    .bind(t)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let d: i64 = sqlx::query_scalar(
        "insert into notify.deliveries (subscription_id, schedule_event_id, episode, lead_minutes, state, sent_at)
         select s.id, $1, 3, 15, 'sent', now() from notify.subscriptions s where s.user_id = $2 returning id",
    )
    .bind(ev)
    .bind(uid)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let path = format!("/v1/me/notify/deliveries/{d}/ack");
    // чужое уведомление не видно
    let foreign = call(
        &app,
        Method::POST,
        &path,
        OTHER,
        Some(json!({"action": "open"})),
    )
    .await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
    for _ in 0..2 {
        let r = call(
            &app,
            Method::POST,
            &path,
            USER,
            Some(json!({"action": "open"})),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(
            (
                r.body["title_id"].as_i64(),
                r.body["unsubscribed"].as_bool()
            ),
            (Some(t), Some(false))
        );
    }
    assert_eq!(
        app.count("select count(*) from notify.deliveries where acked_at is not null and ack_kind = 'open'")
            .await,
        1
    );
    assert_eq!(
        state(&app, USER, t).await["subscribed"].as_bool(),
        Some(true)
    );
    let r = call(
        &app,
        Method::POST,
        &path,
        USER,
        Some(json!({"action": "unsubscribe"})),
    )
    .await;
    assert_eq!(r.body["unsubscribed"].as_bool(), Some(true), "{:?}", r.body);
    assert_eq!(
        state(&app, USER, t).await["subscribed"].as_bool(),
        Some(false)
    );
    // «открыл» сохранилось: повторная реакция первую не затирает
    assert_eq!(
        app.count("select count(*) from notify.deliveries where ack_kind = 'open'")
            .await,
        1
    );
    let bad = call(
        &app,
        Method::POST,
        &path,
        USER,
        Some(json!({"action": "dance"})),
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn dub_paragraph_needs_the_dub_feature(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let t = title(&app, 9300, "ongoing").await;
    let st = state(&app, USER, t).await;
    assert_eq!(st["dub_available"].as_bool(), Some(false), "{st}");
    let r = put_sub(&app, USER, t, json!({"with_dub": true})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert!(r.body.to_string().contains("dub_unavailable"));
}

#[sqlx::test]
async fn the_bot_reachability_follows_the_state_the_diary_bot_reported(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let reach = |app: &TestApp| {
        let app = app.clone_for_tasks();
        async move {
            call(&app, Method::GET, "/v1/me/notify/settings", USER, None)
                .await
                .body["bot_reachable"]
                .as_str()
                .unwrap()
                .to_string()
        }
    };
    // пользователь создан (вошёл на сайт), но бот дневника его не видел
    assert_eq!(reach(&app).await, "never_started");
    for (status, expected) in [("active", "ok"), ("blocked", "blocked"), ("left", "left")] {
        sqlx::query(
            "insert into hub.user_bots (user_id, bot_code, chat_id, status)
             select u.id, 'diary', 5001, $1 from hub.users u
             join hub.identities i on i.user_id = u.id and i.provider = 'telegram' and i.external_id = $2
             on conflict (user_id, bot_code) do update set status = excluded.status",
        )
        .bind(status)
        .bind(USER.to_string())
        .execute(&app.pool)
        .await
        .unwrap();
        assert_eq!(reach(&app).await, expected);
    }
    // состояние у другого бота на признак не влияет
    sqlx::query("update hub.user_bots set bot_code = 'hub'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(reach(&app).await, "never_started");
}
