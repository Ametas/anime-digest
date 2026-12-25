//! Поддержка через бота хаба: одно открытое обращение на человека, путь от поста канала обратно к человеку, лимит и права.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{Resp, TOK_DIARY, TOK_HUB, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 9601;
const OTHER: i64 = 9602;
const CHAT: &str = "-1009600000001";
const REPLIES: &str = "/v1/support/replies";

async fn app(pool: PgPool) -> TestApp {
    TestApp::with_vars(pool, &[("HUB_SUPPORT_CHAT_ID", CHAT)]).await
}

async fn open(app: &TestApp, user: i64) -> Resp {
    app.post("/v1/support/tickets", TOK_HUB, user, json!({}))
        .await
}

async fn ticket(app: &TestApp, user: i64) -> i64 {
    let r = open(app, user).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["id"].as_i64().unwrap()
}

/// Вызов бота без пользователя: этим занят сам канал поддержки.
async fn service(app: &TestApp, path: &str, body: Option<Value>) -> Resp {
    app.call(Method::POST, path, Some(TOK_HUB), None, body)
        .await
}

async fn post(app: &TestApp, ticket: i64, message_id: i64, user_message_id: Option<i64>) {
    let path = format!("/v1/support/tickets/{ticket}/posts");
    let body = json!({"message_id": message_id, "user_message_id": user_message_id});
    let r = service(app, &path, Some(body)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
}

#[sqlx::test]
async fn messages_share_one_ticket_until_it_is_closed_or_goes_quiet(pool: PgPool) {
    let app = app(pool.clone()).await;
    let first = open(&app, USER).await;
    assert_eq!(first.body["head_message_id"], Value::Null, "шапки ещё нет");
    let id = first.body["id"].as_i64().unwrap();
    post(&app, id, 10, None).await;
    post(&app, id, 11, Some(501)).await;

    let again = open(&app, USER).await;
    assert_eq!(again.body, json!({"id": id, "head_message_id": 10}));
    assert_ne!(
        ticket(&app, OTHER).await,
        id,
        "у другого человека своё обращение"
    );

    let close = format!("/v1/support/tickets/{id}/close");
    for _ in 0..2 {
        assert_eq!(
            service(&app, &close, None).await.status,
            StatusCode::NO_CONTENT
        );
    }
    let next = ticket(&app, USER).await;
    assert_ne!(next, id, "после закрытия начинается новое");

    sqlx::query(
        "update hub.support_tickets set last_message_at = now() - interval '8 days' where id = $1",
    )
    .bind(next)
    .execute(&pool)
    .await
    .unwrap();
    assert_ne!(
        ticket(&app, USER).await,
        next,
        "неделя тишины заканчивает разговор"
    );
}

#[sqlx::test]
async fn simultaneous_messages_do_not_open_two_tickets(pool: PgPool) {
    let app = app(pool).await;
    app.user_id(USER).await;
    let (a, b, c) = tokio::join!(ticket(&app, USER), ticket(&app, USER), ticket(&app, USER));
    assert!(a == b && b == c, "{a} {b} {c}");
}

#[sqlx::test]
async fn an_answer_to_a_post_finds_the_person_and_their_message(pool: PgPool) {
    let app = app(pool.clone()).await;
    let id = ticket(&app, USER).await;
    post(&app, id, 10, None).await;
    post(&app, id, 11, Some(501)).await;
    post(&app, id, 12, Some(502)).await;

    let to = |m: i64| json!({"message_id": m});
    let second = service(&app, REPLIES, Some(to(12))).await;
    let want =
        json!({"ticket_id": id, "telegram_id": USER, "user_message_id": 502, "language": "ru"});
    assert_eq!(second.body, want);
    let head = service(&app, REPLIES, Some(to(10))).await;
    assert_eq!(
        head.body["user_message_id"], 501,
        "ответ на шапку — это ответ на первое сообщение"
    );
    assert_eq!(
        service(&app, REPLIES, Some(to(99))).await.status,
        StatusCode::NOT_FOUND
    );

    // удалили человека — от обращений ничего не осталось
    sqlx::query("delete from hub.users where id = $1")
        .bind(app.user_id(USER).await)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(app.count("select count(*) from hub.support_posts").await, 0);
}

#[sqlx::test]
async fn too_many_messages_in_an_hour_are_refused(pool: PgPool) {
    let app = app(pool).await;
    let id = ticket(&app, USER).await;
    post(&app, id, 1, None).await;
    for n in 0..anime_api::services::support::PER_HOUR {
        assert_eq!(open(&app, USER).await.status, StatusCode::OK);
        post(&app, id, 100 + n, Some(n + 1)).await;
    }
    let r = open(&app, USER).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::TOO_MANY_REQUESTS, "rate_limited")
    );
    assert_eq!(
        open(&app, OTHER).await.status,
        StatusCode::OK,
        "остальным лимит не мешает"
    );
}

#[sqlx::test]
async fn only_the_hub_may_handle_tickets_and_only_when_configured(pool: PgPool) {
    let on = app(pool.clone()).await;
    let r = on
        .post("/v1/support/tickets", TOK_DIARY, USER, json!({}))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = on
        .call(
            Method::POST,
            REPLIES,
            Some(TOK_DIARY),
            None,
            Some(json!({"message_id": 1})),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "чужой бот не узнает, кто писал в поддержку"
    );

    let off = TestApp::new(pool).await;
    assert_eq!(open(&off, USER).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn the_privacy_page_links_to_support_when_it_works(pool: PgPool) {
    let on = app(pool.clone()).await;
    let url = async |app: &TestApp| {
        let r = app
            .call(Method::GET, "/v1/public/visit", None, None, None)
            .await;
        r.body["support_url"].clone()
    };
    assert_eq!(url(&on).await, Value::Null, "хаб ещё не назвал своё имя");
    sqlx::query("update hub.bots set username = 'anime_hub_bot' where code = 'hub'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(url(&on).await, "https://t.me/anime_hub_bot?start=support");
    assert_eq!(
        url(&TestApp::new(pool).await).await,
        Value::Null,
        "канал не задан"
    );
}
