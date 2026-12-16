//! «Вернуться к отложенному»: порядок по тому, как зашла франшиза, давность, скрытие явно не зашедшего. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::catalog::franchise_link;
use axum::http::StatusCode;
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 8821;
const PATH: &str = "/v1/me/recommendations/on-hold";

async fn seed(app: &TestApp, id: i64, name: &str) -> i64 {
    let mut f = Fixture::new(id, name, name, "released");
    f.genres.clear();
    let f = f.genre(11, "Drama", "Драма");
    let t = app.seed(&f).await;
    sqlx::query(
        "update catalog.titles set kind = 'tv', aired_on = '2020-04-01'::date where id = $1",
    )
    .bind(t)
    .execute(&app.pool)
    .await
    .unwrap();
    t
}

async fn add(app: &TestApp, title: i64, status: &str, rating: Option<i64>, progress: i64) {
    let mut body = json!({"title_id": title, "status": status, "progress": progress});
    if let Some(r) = rating {
        body["rating"] = json!(r);
    }
    let r = app
        .post("/v1/me/diary/entries", TOK_DIARY, USER, body)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

fn ids(body: &Value) -> Vec<i64> {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"]["id"].as_i64().unwrap())
        .collect()
}

#[sqlx::test]
async fn held_titles_come_back_best_franchise_first_and_a_disliked_franchise_is_left_out(
    pool: PgPool,
) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    // три оценённых тайтла разной ценности дают шкалу, на которой «9» заметно выше «3»
    let great = seed(&app, 10, "Great S1").await;
    let great_held = seed(&app, 11, "Great S2").await;
    let bad = seed(&app, 12, "Bad S1").await;
    let bad_held = seed(&app, 13, "Bad S2").await;
    let alone = seed(&app, 14, "Alone").await;
    let mut tx = app.pool.begin().await.unwrap();
    franchise_link::link(&mut tx, "shikimori", "hold1", &[great, great_held])
        .await
        .unwrap();
    franchise_link::link(&mut tx, "shikimori", "hold2", &[bad, bad_held])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    add(&app, great, "completed", Some(10), 12).await;
    add(&app, bad, "dropped", Some(2), 3).await;
    add(&app, great_held, "on_hold", None, 5).await;
    add(&app, bad_held, "on_hold", None, 2).await;
    add(&app, alone, "on_hold", None, 7).await;
    // не отложенное в полосу не попадает
    let watching = seed(&app, 15, "Watching").await;
    add(&app, watching, "watching", None, 1).await;

    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(ids(&r.body), [great_held, alone], "{:?}", r.body);
    assert_eq!(r.body["items"][0]["progress"], 5);
    assert!(r.body["items"][0]["held_at"].is_string());
}

#[sqlx::test]
async fn the_limit_is_validated_and_the_lane_is_off_with_the_feature(pool: PgPool) {
    let on = TestApp::with_vars(pool.clone(), &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    on.user_id(USER).await;
    let bad = on.get(&format!("{PATH}?limit=0"), TOK_DIARY, USER).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
    let empty = on.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(empty.body["items"], json!([]));
    drop(on);
    let off = TestApp::new(pool).await;
    let r = off.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
}
