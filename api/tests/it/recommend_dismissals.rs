//! «Не интересно» в подборе: скрытый тайтл и его франшиза уходят из выдачи, отмена возвращает, а похожее на скрытое опускается.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::catalog::franchise_link;
use axum::http::StatusCode;
use common::{TOK_DIARY, TestApp, shiki::Fixture, tags::tagged};
use serde_json::Value;
use sqlx::PgPool;

const USER: i64 = 8811;
const PATH: &str = "/v1/me/recommendations";

fn show(id: i64, name: &str) -> Fixture {
    let mut f = Fixture::new(id, name, name, "released");
    f.genres.clear();
    f.genre(11, "Drama", "Драма")
}

async fn seed(app: &TestApp, f: Fixture) -> i64 {
    let id = app.seed(&f).await;
    sqlx::query(
        "update catalog.titles set kind = 'tv', aired_on = '2020-04-01'::date where id = $1",
    )
    .bind(id)
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

fn ids(body: &Value) -> Vec<i64> {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"]["id"].as_i64().unwrap())
        .collect()
}

fn dismissed(id: i64) -> String {
    format!("{PATH}/dismissed/{id}")
}

#[sqlx::test]
async fn a_dismissed_title_and_its_franchise_leave_the_feed_and_come_back_on_undo(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let a1 = seed(&app, show(10, "A1")).await;
    let a2 = seed(&app, show(11, "A2")).await;
    let other = seed(&app, show(12, "Other")).await;
    let mut tx = app.pool.begin().await.unwrap();
    franchise_link::link(&mut tx, "shikimori", "dismiss1", &[a1, a2])
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let before = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(before.status, StatusCode::OK, "{:?}", before.body);
    assert_eq!(
        ids(&before.body).len(),
        2,
        "франшиза A (одна запись) и Other: {:?}",
        before.body
    );

    let r = app.put(&dismissed(a1), TOK_DIARY, USER, Value::Null).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let again = app.put(&dismissed(a1), TOK_DIARY, USER, Value::Null).await;
    assert_eq!(again.status, StatusCode::NO_CONTENT, "повтор не ошибка");

    let after = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(
        ids(&after.body),
        [other],
        "скрыта вся франшиза, не только нажатый тайтл"
    );
    let hidden = app.get(&format!("{PATH}/dismissed"), TOK_DIARY, USER).await;
    assert_eq!(hidden.status, StatusCode::OK, "{:?}", hidden.body);
    assert_eq!(hidden.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(hidden.body["items"][0]["title"]["id"], a1);
    // дневник и статистика скрытие не трогает
    assert_eq!(app.count("select count(*) from diary.entries").await, 0);

    let undo = app.delete(&dismissed(a1), TOK_DIARY, USER).await;
    assert_eq!(undo.status, StatusCode::NO_CONTENT, "{:?}", undo.body);
    let undo_again = app.delete(&dismissed(a1), TOK_DIARY, USER).await;
    assert_eq!(undo_again.status, StatusCode::NO_CONTENT);
    let restored = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(ids(&restored.body).len(), 2);
}

#[sqlx::test]
async fn dismissing_an_unknown_title_is_not_found_and_other_users_are_unaffected(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    app.user_id(USER + 1).await;
    let t = seed(&app, show(20, "T")).await;
    let r = app
        .put(&dismissed(999_999), TOK_DIARY, USER, Value::Null)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    app.put(&dismissed(t), TOK_DIARY, USER, Value::Null).await;
    let mine = app.get(PATH, TOK_DIARY, USER).await;
    let theirs = app.get(PATH, TOK_DIARY, USER + 1).await;
    assert!(ids(&mine.body).is_empty());
    assert_eq!(ids(&theirs.body), [t], "скрытие личное");
}

#[sqlx::test]
async fn dismissals_are_off_with_the_feature(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let r = app.put(&dismissed(1), TOK_DIARY, USER, Value::Null).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    let l = app.get(&format!("{PATH}/dismissed"), TOK_DIARY, USER).await;
    assert_eq!(l.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn a_lookalike_of_a_dismissed_title_sinks_below_an_unrelated_one(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let rejected = seed(&app, show(30, "Rejected")).await;
    let lookalike = seed(&app, show(31, "Lookalike")).await;
    let unrelated = seed(&app, show(32, "Unrelated")).await;
    for (t, tags) in [
        (rejected, ["romance_main", "school"]),
        (lookalike, ["romance_main", "school"]),
        (unrelated, ["sports", "mecha"]),
    ] {
        tagged(&app, t, "batch", &tags.map(|k| (k, None))).await;
    }
    // у выдачи без вкуса порядок по оценке: «похожий» выше по оценке, но после скрытия образца уходит вниз
    for (id, score) in [(lookalike, 8.5_f64), (unrelated, 7.5)] {
        sqlx::query("update catalog.titles set score = $2, members = 50000 where id = $1")
            .bind(id)
            .bind(score)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    let before = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(
        ids(&before.body)[..2],
        [lookalike, unrelated],
        "{:?}",
        before.body
    );
    app.put(&dismissed(rejected), TOK_DIARY, USER, Value::Null)
        .await;
    let after = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(ids(&after.body), [unrelated, lookalike], "{:?}", after.body);
}
