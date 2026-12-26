//! Поддержка через бота хаба: один топик на человека, путь от топика и от реплая обратно к человеку, спам, лимит и права.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{Resp, TOK_DIARY, TOK_HUB, TestApp, shiki::Fixture};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 9601;
const OTHER: i64 = 9602;
const CHAT: &str = "-1009600000001";
const MESSAGES: &str = "/v1/support/messages";
const ANSWERS: &str = "/v1/support/answers";

async fn app(pool: PgPool) -> TestApp {
    TestApp::with_vars(pool, &[("HUB_SUPPORT_CHAT_ID", CHAT)]).await
}

async fn write(app: &TestApp, user: i64) -> Resp {
    app.post(MESSAGES, TOK_HUB, user, json!({})).await
}

async fn state(app: &TestApp, user: i64) -> Value {
    let r = write(app, user).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["state"].clone()
}

async fn topic(app: &TestApp, user: i64, topic_id: i64) {
    let r = app
        .put(
            "/v1/support/topic",
            TOK_HUB,
            user,
            json!({"topic_id": topic_id}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
}

async fn post(app: &TestApp, user: i64, message_id: i64, user_message_id: i64) {
    let body = json!({"message_id": message_id, "user_message_id": user_message_id});
    let r = app.post("/v1/support/posts", TOK_HUB, user, body).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
}

/// Вызов бота без пользователя: этим занята группа команды.
async fn answer(app: &TestApp, body: Value) -> Resp {
    app.call(Method::POST, ANSWERS, Some(TOK_HUB), None, Some(body))
        .await
}

async fn status(app: &TestApp, topic_id: i64, status: &str) -> StatusCode {
    let path = format!("/v1/support/topics/{topic_id}/status");
    app.call(
        Method::PUT,
        &path,
        Some(TOK_HUB),
        None,
        Some(json!({"status": status})),
    )
    .await
    .status
}

#[sqlx::test]
async fn a_person_keeps_one_topic_and_a_closed_conversation_starts_again(pool: PgPool) {
    let app = app(pool.clone()).await;
    let first = write(&app, USER).await;
    assert_eq!(
        (&first.body["state"], &first.body["topic_id"]),
        (&json!("started"), &Value::Null)
    );
    topic(&app, USER, 5).await;
    let next = write(&app, USER).await;
    assert_eq!(
        (&next.body["state"], &next.body["topic_id"]),
        (&json!("continued"), &json!(5))
    );

    assert_eq!(status(&app, 5, "closed").await, StatusCode::NO_CONTENT);
    let again = write(&app, USER).await;
    assert_eq!(
        (&again.body["state"], &again.body["topic_id"]),
        (&json!("started"), &json!(5)),
        "топик прежний"
    );
    assert_eq!(state(&app, USER).await, "continued");

    sqlx::query("update hub.support_threads set last_message_at = now() - interval '8 days'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        state(&app, USER).await,
        "started",
        "после недели тишины разговор начинается заново"
    );

    // группу сменили: старый топик в новой ничего не значит
    let moved = TestApp::with_vars(pool, &[("HUB_SUPPORT_CHAT_ID", "-1009600000002")]).await;
    assert_eq!(write(&moved, USER).await.body["topic_id"], Value::Null);
}

#[sqlx::test]
async fn the_card_tells_who_is_writing(pool: PgPool) {
    let app = app(pool).await;
    let title = app
        .seed(&Fixture::new(7001, "Show", "Шоу", "released"))
        .await;
    app.post(
        "/v1/me/diary/entries",
        TOK_DIARY,
        USER,
        json!({"title_id": title}),
    )
    .await;
    let person = write(&app, USER).await.body["person"].clone();
    assert_eq!(
        (&person["anime"], &person["manga"], &person["plan_name"]),
        (&json!(1), &json!(0), &json!("Free"))
    );
    assert!(person["since"].is_string());
}

#[sqlx::test]
async fn answers_find_the_person_by_topic_and_by_reply(pool: PgPool) {
    let app = app(pool.clone()).await;
    for (user, thread) in [(USER, 5), (OTHER, 6)] {
        write(&app, user).await;
        topic(&app, user, thread).await;
    }
    post(&app, USER, 11, 501).await;

    let who = |telegram_id: i64, quote: Value| json!({"telegram_id": telegram_id, "user_message_id": quote, "language": "ru"});
    let ask = async |body: Value| answer(&app, body).await.body;
    assert_eq!(
        ask(json!({"topic_id": 5})).await,
        who(USER, Value::Null),
        "просто сообщение в топике"
    );
    assert_eq!(
        ask(json!({"topic_id": 5, "reply_to": 11})).await,
        who(USER, json!(501)),
        "реплай приходит цитатой"
    );
    assert_eq!(
        ask(json!({"reply_to": 11})).await,
        who(USER, json!(501)),
        "реплай без топика"
    );
    assert_eq!(
        ask(json!({"topic_id": 6, "reply_to": 11})).await,
        who(OTHER, Value::Null),
        "чужое сообщение не цитируем"
    );
    for nobody in [
        json!({"topic_id": 99}),
        json!({"topic_id": 99, "reply_to": 11}),
        json!({"reply_to": 99}),
        json!({}),
    ] {
        assert_eq!(
            answer(&app, nobody.clone()).await.status,
            StatusCode::NOT_FOUND,
            "{nobody}"
        );
    }

    // удалили человека — от поддержки ничего не осталось
    sqlx::query("delete from hub.users where id = $1")
        .bind(app.user_id(USER).await)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(app.count("select count(*) from hub.support_posts").await, 0);
}

#[sqlx::test]
async fn spam_is_silenced_until_the_team_brings_the_person_back(pool: PgPool) {
    let app = app(pool).await;
    write(&app, USER).await;
    topic(&app, USER, 5).await;
    assert_eq!(status(&app, 5, "spam").await, StatusCode::NO_CONTENT);
    assert_eq!(state(&app, USER).await, "spam");
    // бот закрывает топик спамера, и Telegram сообщает о закрытии: отметка от этого не пропадает
    assert_eq!(status(&app, 5, "closed").await, StatusCode::NO_CONTENT);
    assert_eq!(state(&app, USER).await, "spam");
    assert_eq!(
        state(&app, OTHER).await,
        "started",
        "остальные пишут как обычно"
    );
    assert_eq!(status(&app, 5, "open").await, StatusCode::NO_CONTENT);
    assert_eq!(state(&app, USER).await, "continued");
    assert_eq!(status(&app, 77, "spam").await, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn simultaneous_messages_start_one_conversation(pool: PgPool) {
    let app = app(pool).await;
    app.user_id(USER).await;
    let (a, b, c) = tokio::join!(state(&app, USER), state(&app, USER), state(&app, USER));
    assert_eq!([a, b, c].iter().filter(|s| **s == "started").count(), 1);
}

#[sqlx::test]
async fn too_many_messages_in_an_hour_are_refused(pool: PgPool) {
    let app = app(pool).await;
    for n in 0..anime_api::services::support::PER_HOUR {
        assert_eq!(write(&app, USER).await.status, StatusCode::OK);
        post(&app, USER, 100 + n, n + 1).await;
    }
    let r = write(&app, USER).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::TOO_MANY_REQUESTS, "rate_limited")
    );
    assert_eq!(
        write(&app, OTHER).await.status,
        StatusCode::OK,
        "остальным лимит не мешает"
    );
}

#[sqlx::test]
async fn only_the_hub_may_handle_support_and_only_when_configured(pool: PgPool) {
    let on = app(pool.clone()).await;
    let r = on.post(MESSAGES, TOK_DIARY, USER, json!({})).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = on
        .call(
            Method::POST,
            ANSWERS,
            Some(TOK_DIARY),
            None,
            Some(json!({"topic_id": 1})),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "чужой бот не узнает, кто писал в поддержку"
    );

    let off = TestApp::new(pool).await;
    assert_eq!(write(&off, USER).await.status, StatusCode::NOT_FOUND);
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
        "группа не задана"
    );
}
