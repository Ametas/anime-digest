//! «Продолжения» через HTTP: функция за флагом, сценарий «посмотрел первый сезон, о втором не знал».
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::catalog::franchise_link;
use axum::http::{Method, StatusCode};
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::json;
use sqlx::PgPool;

const USER: i64 = 8803;

async fn seed_title(app: &TestApp, shiki: i64, name: &str, kind: &str, aired: &str) -> i64 {
    let id = app.seed(&Fixture::new(shiki, name, name, "released")).await;
    sqlx::query("update catalog.titles set kind = $2, aired_on = $3::date where id = $1")
        .bind(id)
        .bind(kind)
        .bind(aired)
        .execute(&app.pool)
        .await
        .unwrap();
    id
}

/// Три сезона одной франшизы и спешл между вторым и третьим (побочная история).
async fn show(app: &TestApp) -> [i64; 4] {
    let s1 = seed_title(app, 7101, "Season 1", "tv", "2019-04-01").await;
    let s2 = seed_title(app, 7102, "Season 2", "tv", "2020-04-01").await;
    let special = seed_title(app, 7103, "Special", "special", "2020-09-01").await;
    let s3 = seed_title(app, 7104, "Season 3", "tv", "2021-04-01").await;
    let mut tx = app.pool.begin().await.unwrap();
    franchise_link::link(&mut tx, "shikimori", "show2", &[s1, s2, special, s3])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query(
        "update catalog.franchise_titles set side_story = (title_id = $1) where title_id = any($2)",
    )
    .bind(special)
    .bind([s1, s2, special, s3].to_vec())
    .execute(&app.pool)
    .await
    .unwrap();
    [s1, s2, special, s3]
}

async fn watch(app: &TestApp, title: i64, status: &str) {
    let r = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            USER,
            json!({"title_id": title, "status": status}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

const PATH: &str = "/v1/me/recommendations/continuations";

#[sqlx::test]
async fn the_feature_is_off_until_the_flag_is_on(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
}

#[sqlx::test]
async fn a_watched_season_gets_its_sequel_and_only_the_next_one(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let [s1, s2, ..] = show(&app).await;
    watch(&app, s1, "completed").await;

    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let items = r.body["items"].as_array().unwrap();
    assert_eq!(
        items.len(),
        1,
        "третий сезон и спешл не предлагаются: {items:?}"
    );
    assert_eq!(items[0]["title"]["id"], s2);
    assert_eq!(items[0]["after"]["id"], s1);
    assert_eq!(items[0]["in_progress"], false);
    assert_eq!(items[0]["approximate"], false);
    assert!(
        items[0]["title"]["name"]
            .as_str()
            .is_some_and(|n| n == "Season 2")
    );
    // добавил второй сезон в дневник — продолжением становится третий
    watch(&app, s2, "planned").await;
    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert!(
        r.body["items"].as_array().unwrap().is_empty(),
        "второй сезон в «планах» — следующая часть уже у пользователя: {:?}",
        r.body
    );
}

#[sqlx::test]
async fn a_season_in_progress_gives_a_sequel_and_a_dropped_one_does_not(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let [s1, s2, ..] = show(&app).await;
    watch(&app, s1, "watching").await;
    let r = app.get(PATH, TOK_DIARY, USER).await;
    let items = r.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["title"]["id"], s2);
    assert_eq!(items[0]["in_progress"], true);
    // бросил — продолжения нет
    let r = app
        .call(
            Method::PATCH,
            &format!("/v1/me/diary/entries/{s1}"),
            Some(TOK_DIARY),
            Some(USER),
            Some(json!({"status": "dropped"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert!(
        r.body["items"].as_array().unwrap().is_empty(),
        "{:?}",
        r.body
    );
}

#[sqlx::test]
async fn the_limit_is_validated(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    for bad in ["0", "51", "-1"] {
        let r = app
            .get(&format!("{PATH}?limit={bad}"), TOK_DIARY, USER)
            .await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "limit={bad}: {:?}",
            r.body
        );
    }
    let ok = app.get(&format!("{PATH}?limit=5"), TOK_DIARY, USER).await;
    assert_eq!(ok.status, StatusCode::OK);
}
