//! Ссылка «где смотрел»: сохранение сразу, проверка сайта модерацией (одно событие на сайт, вердикт по хосту), права на вердикт.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{Resp, TOK_DIARY, TOK_MODERATION, TestApp, shiki::Fixture};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 8301;
const OTHER: i64 = 8302;
const MODERATOR: i64 = 555;

async fn title(app: &TestApp, id: i64) -> i64 {
    app.seed(&Fixture::new(
        id,
        &format!("Show {id}"),
        &format!("Шоу {id}"),
        "released",
    ))
    .await
}

async fn add(app: &TestApp, user: i64, title_id: i64) {
    let r = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            user,
            json!({"title_id": title_id}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

async fn put_link(app: &TestApp, user: i64, title_id: i64, url: &str) -> Resp {
    app.put(
        &format!("/v1/me/diary/entries/{title_id}/link"),
        TOK_DIARY,
        user,
        json!({"url": url}),
    )
    .await
}

async fn verdict(app: &TestApp, site_id: i64, token: &str, v: &str) -> Resp {
    app.call(
        Method::POST,
        &format!("/v1/moderation/site-reviews/{site_id}/verdict"),
        Some(token),
        None,
        Some(json!({"verdict": v, "moderator_telegram_id": MODERATOR})),
    )
    .await
}

async fn site_id(app: &TestApp, host: &str) -> i64 {
    sqlx::query_scalar("select id from diary.watch_sites where host = $1")
        .bind(host)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_link_is_saved_at_once_and_a_new_site_is_queued_for_review_exactly_once(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (t1, t2) = (title(&app, 1).await, title(&app, 2).await);
    add(&app, USER, t1).await;
    add(&app, USER, t2).await;
    add(&app, OTHER, t1).await;

    let missing = app
        .get(&format!("/v1/me/diary/entries/{t1}/link"), TOK_DIARY, USER)
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let r = put_link(&app, USER, t1, "WWW.Anime.Example/watch/1#x").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["url"], "https://www.anime.example/watch/1");
    assert_eq!(r.body["host"], "anime.example");
    assert_eq!(r.body["status"], "pending");
    assert_eq!(app.events("moderation.site_review").await, 1);

    // тот же сайт у другого тайтла и у другого человека — новой проверки нет
    put_link(&app, USER, t2, "https://anime.example/other").await;
    put_link(&app, OTHER, t1, "https://anime.example/x").await;
    assert_eq!(app.events("moderation.site_review").await, 1);

    // замена ссылки не плодит строк
    let r = put_link(&app, USER, t1, "https://other.example/1").await;
    assert_eq!(r.body["host"], "other.example");
    assert_eq!(app.count("select count(*) from diary.watch_links").await, 3);
    assert_eq!(app.events("moderation.site_review").await, 2);

    let got = app
        .get(&format!("/v1/me/diary/entries/{t1}/link"), TOK_DIARY, USER)
        .await;
    assert_eq!(got.body["url"], "https://other.example/1");
    // чужая ссылка не видна
    let theirs = app
        .get(&format!("/v1/me/diary/entries/{t1}/link"), TOK_DIARY, OTHER)
        .await;
    assert_eq!(theirs.body["url"], "https://anime.example/x");

    let del = app
        .call(
            Method::DELETE,
            &format!("/v1/me/diary/entries/{t1}/link"),
            Some(TOK_DIARY),
            Some(USER),
            None,
        )
        .await;
    assert_eq!(del.status, StatusCode::NO_CONTENT);
    let again = app
        .call(
            Method::DELETE,
            &format!("/v1/me/diary/entries/{t1}/link"),
            Some(TOK_DIARY),
            Some(USER),
            None,
        )
        .await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn bad_addresses_and_titles_outside_the_diary_are_refused(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let t = title(&app, 1).await;
    let outside = title(&app, 2).await;
    add(&app, USER, t).await;
    for bad in [
        "javascript:alert(1)",
        "http://127.0.0.1/x",
        "https://u:p@a.example",
        "not a url",
    ] {
        let r = put_link(&app, USER, t, bad).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
    }
    assert_eq!(app.count("select count(*) from diary.watch_sites").await, 0);
    assert_eq!(
        put_link(&app, USER, outside, "https://a.example")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.events("moderation.site_review").await, 0);
}

#[sqlx::test]
async fn the_verdict_covers_every_link_of_the_site_and_the_first_one_is_final(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (t1, t2) = (title(&app, 1).await, title(&app, 2).await);
    add(&app, USER, t1).await;
    add(&app, OTHER, t2).await;
    put_link(&app, USER, t1, "https://site.example/a").await;
    put_link(&app, OTHER, t2, "https://site.example/b").await;
    let id = site_id(&app, "site.example").await;

    let r = verdict(&app, id, TOK_MODERATION, "approve").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (r.body["status"].as_str(), r.body["changed"].as_bool()),
        (Some("approved"), Some(true))
    );
    for (user, t) in [(USER, t1), (OTHER, t2)] {
        let l = app
            .get(&format!("/v1/me/diary/entries/{t}/link"), TOK_DIARY, user)
            .await;
        assert_eq!(l.body["status"], "approved");
    }

    // второй админ нажал позже: решение не меняется, ответ честный
    let late: Value = verdict(&app, id, TOK_MODERATION, "reject").await.body;
    assert_eq!(
        (late["status"].as_str(), late["changed"].as_bool()),
        (Some("approved"), Some(false))
    );

    let audit = app
        .count("select count(*) from hub.audit_log where action = 'watch_site.verdict'")
        .await;
    assert_eq!(audit, 1);
    assert_eq!(
        verdict(&app, id + 99, TOK_MODERATION, "approve")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn a_rejected_site_drops_its_links_and_blocks_new_ones(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (t1, t2) = (title(&app, 1).await, title(&app, 2).await);
    add(&app, USER, t1).await;
    add(&app, USER, t2).await;
    put_link(&app, USER, t1, "https://bad.example/a").await;
    put_link(&app, USER, t2, "https://ok.example/a").await;
    verdict(
        &app,
        site_id(&app, "bad.example").await,
        TOK_MODERATION,
        "reject",
    )
    .await;

    // ссылка молча исчезла, у другого сайта осталась, записи дневника целы
    let link = |t: i64| format!("/v1/me/diary/entries/{t}/link");
    let r = app.get(&link(t1), TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(app.count("select count(*) from diary.watch_links").await, 1);
    assert_eq!(app.count("select count(*) from diary.entries").await, 2);

    // тот же сайт (с www и другим путём) больше не принимается; прежняя ссылка записи не затирается
    let r = put_link(&app, USER, t1, "https://www.bad.example/b").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["detail"], "site_rejected");
    let r = put_link(&app, USER, t2, "https://bad.example/c").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let kept = app.get(&link(t2), TOK_DIARY, USER).await;
    assert_eq!(kept.body["host"], "ok.example");
    assert_eq!(app.events("moderation.site_review").await, 2);
}

#[sqlx::test]
async fn only_the_moderation_token_may_give_a_verdict(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let t = title(&app, 1).await;
    add(&app, USER, t).await;
    put_link(&app, USER, t, "https://site.example/a").await;
    let id = site_id(&app, "site.example").await;
    for token in [TOK_DIARY, common::TOK_HUB, common::TOK_ADMIN] {
        let r = verdict(&app, id, token, "approve").await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{token}");
    }
    let r = app
        .call(
            Method::POST,
            &format!("/v1/moderation/site-reviews/{id}/verdict"),
            None,
            None,
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let status: String = sqlx::query_scalar("select status from diary.watch_sites where id = $1")
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(status, "pending");
}

#[sqlx::test]
async fn removing_the_entry_removes_its_link_but_keeps_the_site_verdict(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let t = title(&app, 1).await;
    add(&app, USER, t).await;
    put_link(&app, USER, t, "https://site.example/a").await;
    let del = app
        .call(
            Method::DELETE,
            &format!("/v1/me/diary/entries/{t}"),
            Some(TOK_DIARY),
            Some(USER),
            None,
        )
        .await;
    assert_eq!(del.status, StatusCode::NO_CONTENT);
    assert_eq!(app.count("select count(*) from diary.watch_links").await, 0);
    assert_eq!(app.count("select count(*) from diary.watch_sites").await, 1);
}

#[sqlx::test]
async fn the_list_gives_all_own_links_at_once_and_never_anothers(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (t1, t2, t3) = (
        title(&app, 1).await,
        title(&app, 2).await,
        title(&app, 3).await,
    );
    for t in [t1, t2, t3] {
        add(&app, USER, t).await;
    }
    add(&app, OTHER, t1).await;
    put_link(&app, USER, t1, "https://site.example/a").await;
    put_link(&app, USER, t3, "https://other.example/b").await;
    put_link(&app, OTHER, t1, "https://secret.example/x").await;
    let r = app.get("/v1/me/diary/links", TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let items = r.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{:?}", r.body);
    assert_eq!(items[0]["title_id"], t1);
    assert_eq!(items[0]["host"], "site.example");
    assert_eq!(items[0]["status"], "pending");
    assert_eq!(items[1]["title_id"], t3);
    let empty = app.get("/v1/me/diary/links", TOK_DIARY, 8399).await;
    assert_eq!(empty.body["items"].as_array().unwrap().len(), 0);
}
