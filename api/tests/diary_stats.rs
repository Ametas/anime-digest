//! M3: статистика и настройки модуля. Цифры в ожиданиях посчитаны вручную по набору из `dataset`.
mod common;

use axum::http::{Method, StatusCode};
use common::{
    TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const U: i64 = 9001;

fn fx(
    id: i64,
    name: &str,
    ru: &str,
    eps: i64,
    duration: i64,
    genres: &[(i64, &str, &str)],
) -> Fixture {
    let mut f = Fixture::new(id, name, ru, "released").episodes(eps, eps);
    f.duration = duration;
    f.genres = genres
        .iter()
        .map(|(i, n, r)| (*i, n.to_string(), r.to_string()))
        .collect();
    f
}

const ACTION: (i64, &str, &str) = (1, "Action", "Экшен");
const COMEDY: (i64, &str, &str) = (4, "Comedy", "Комедия");
const DRAMA: (i64, &str, &str) = (8, "Drama", "Драма");

struct Ids {
    a: i64,
    b: i64,
    c: i64,
    d: i64,
    e: i64,
    f: i64,
}

async fn entry(
    app: &TestApp,
    user: i64,
    title: i64,
    status: &str,
    progress: i32,
    rating: Option<i16>,
) {
    sqlx::query("insert into diary.entries (user_id, title_id, status, progress, rating) values ($1, $2, $3, $4, $5)")
        .bind(user)
        .bind(title)
        .bind(status)
        .bind(progress)
        .bind(rating)
        .execute(&app.pool)
        .await
        .unwrap();
}

/// Событие журнала `days` дней назад.
async fn event(app: &TestApp, user: i64, title: i64, kind: &str, payload: Value, days: i32) {
    sqlx::query("insert into diary.events (user_id, title_id, kind, payload, created_at) values ($1, $2, $3, $4, now() - make_interval(days => $5))")
        .bind(user)
        .bind(title)
        .bind(kind)
        .bind(payload)
        .bind(days)
        .execute(&app.pool)
        .await
        .unwrap();
}

/// Набор:
///   A: 12 эп., 24 мин, Экшен+Комедия: просмотрено, 12 серий, оценка 9
///   B: 24 эп., 12 мин, Экшен:          смотрю, 5 серий, оценка 7
///   C: фильм, 100 мин, Драма:          просмотрено, 1 серия, оценка 9
///   D: 12 эп., длительность неизвестна, Комедия: отложено, 4 серии, без оценки
///   E: 12 эп., 24 мин, Драма:          брошено, 3 серии, оценка 3
///   F: 12 эп., 24 мин, Комедия:        в планах
async fn dataset(app: &TestApp) -> Ids {
    let ids = Ids {
        a: app.seed(&fx(1, "A", "А", 12, 24, &[ACTION, COMEDY])).await,
        b: app.seed(&fx(2, "B", "Б", 24, 12, &[ACTION])).await,
        c: app.seed(&fx(3, "C", "В", 1, 100, &[DRAMA])).await,
        d: app.seed(&fx(4, "D", "Г", 12, 0, &[COMEDY])).await,
        e: app.seed(&fx(5, "E", "Д", 12, 24, &[DRAMA])).await,
        f: app.seed(&fx(6, "F", "Е", 12, 24, &[COMEDY])).await,
    };
    let uid = app.user_id(U).await;
    entry(app, uid, ids.a, "completed", 12, Some(9)).await;
    entry(app, uid, ids.b, "watching", 5, Some(7)).await;
    entry(app, uid, ids.c, "completed", 1, Some(9)).await;
    entry(app, uid, ids.d, "on_hold", 4, None).await;
    entry(app, uid, ids.e, "dropped", 3, Some(3)).await;
    entry(app, uid, ids.f, "planned", 0, None).await;
    // журнал: давно (за пределами года) и недавно
    event(
        app,
        uid,
        ids.a,
        "added",
        json!({"status": "planned", "progress": 0}),
        400,
    )
    .await;
    event(
        app,
        uid,
        ids.a,
        "progress",
        json!({"from": 0, "to": 12}),
        30,
    )
    .await;
    event(
        app,
        uid,
        ids.b,
        "added",
        json!({"status": "planned", "progress": 0}),
        10,
    )
    .await;
    event(app, uid, ids.b, "progress", json!({"from": 0, "to": 5}), 5).await;
    // импортированный список сам по себе не «действие за год»
    event(
        app,
        uid,
        ids.c,
        "added",
        json!({"status": "completed", "progress": 1, "imported": true}),
        20,
    )
    .await;
    event(
        app,
        uid,
        ids.d,
        "added",
        json!({"status": "on_hold", "progress": 4}),
        500,
    )
    .await;
    event(
        app,
        uid,
        ids.e,
        "added",
        json!({"status": "planned", "progress": 0}),
        400,
    )
    .await;
    event(
        app,
        uid,
        ids.e,
        "progress",
        json!({"from": 0, "to": 3}),
        100,
    )
    .await;
    event(
        app,
        uid,
        ids.f,
        "added",
        json!({"status": "planned", "progress": 0}),
        2,
    )
    .await;
    ids
}

async fn stats(app: &TestApp, user: i64, period: &str) -> Value {
    let r = app
        .get(
            &format!("/v1/me/diary/stats?period={period}"),
            TOK_DIARY,
            user,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

#[sqlx::test]
async fn all_time_statistics_match_the_hand_computed_numbers(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    dataset(&app).await;
    let s = stats(&app, U, "all").await;

    assert_eq!(s["period"], "all");
    assert_eq!(s["total"], 6);
    assert_eq!(
        s["by_status"],
        json!({"planned": 1, "watching": 1, "completed": 2, "on_hold": 1, "dropped": 1})
    );
    // 12 + 5 + 1 + 4 + 3
    assert_eq!(s["episodes"], 25);
    // 12·24 + 5·12 + 1·100 + (D без длительности не считается) + 3·24
    assert_eq!(s["minutes"], 520);
    assert_eq!(
        s["minutes_is_estimate"], true,
        "время всегда помечено как оценка"
    );
    // (9 + 7 + 9 + 3) / 4
    assert_eq!(s["avg_rating"], 7.0);
    assert_eq!(
        s["rating_distribution"],
        json!([0, 0, 1, 0, 0, 0, 1, 0, 2, 0])
    );
    // начатые тайтлы (без планов): Экшен — A,B; Комедия — A,D; Драма — C,E; по два, при равенстве по названию
    assert_eq!(
        s["top_genres"],
        json!([{"name": "Драма", "count": 2}, {"name": "Комедия", "count": 2}, {"name": "Экшен", "count": 2}])
    );
}

#[sqlx::test]
async fn year_statistics_come_from_the_journal(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    dataset(&app).await;
    let s = stats(&app, U, "year").await;

    assert_eq!(s["period"], "year");
    // в годе действовали A, B, E, F; C только импортирован, D давно
    assert_eq!(s["total"], 4);
    assert_eq!(
        s["by_status"],
        json!({"planned": 1, "watching": 1, "completed": 1, "on_hold": 0, "dropped": 1})
    );
    // из журнала: A 0→12, B 0→5, E 0→3 (старые «added» не в счёт)
    assert_eq!(s["episodes"], 20);
    // 12·24 + 5·12 + 3·24
    assert_eq!(s["minutes"], 420);
    // (9 + 7 + 3) / 3
    let avg = s["avg_rating"].as_f64().unwrap();
    assert!((avg - 19.0 / 3.0).abs() < 1e-9, "{avg}");
    assert_eq!(
        s["rating_distribution"],
        json!([0, 0, 1, 0, 0, 0, 1, 0, 1, 0])
    );
    assert_eq!(
        s["top_genres"],
        json!([{"name": "Экшен", "count": 2}, {"name": "Драма", "count": 1}, {"name": "Комедия", "count": 1}])
    );
}

#[sqlx::test]
async fn statistics_of_an_empty_diary_are_zeros_and_other_users_are_isolated(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    dataset(&app).await;
    for period in ["all", "year"] {
        let s = stats(&app, U + 1, period).await;
        assert_eq!(
            (
                s["total"].as_i64(),
                s["episodes"].as_i64(),
                s["minutes"].as_i64()
            ),
            (Some(0), Some(0), Some(0))
        );
        assert!(s["avg_rating"].is_null());
        assert_eq!(
            s["rating_distribution"],
            json!([0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
        );
        assert_eq!(s["top_genres"], json!([]));
    }
    // период по умолчанию — all
    let r = app.get("/v1/me/diary/stats", TOK_DIARY, U).await;
    assert_eq!(r.body["period"], "all");
    let r = app
        .get("/v1/me/diary/stats?period=decade", TOK_DIARY, U)
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_payload")
    );
}

#[sqlx::test]
async fn statistics_ignore_titles_that_became_adult(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let ids = dataset(&app).await;
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(ids.a)
        .execute(&pool)
        .await
        .unwrap();
    let s = stats(&app, U, "all").await;
    assert_eq!(s["total"], 5);
    assert_eq!(s["episodes"], 13, "серии скрытого тайтла не считаются");
    // жанры 18+ не попадают в «любимые» в любом случае
    let genres: Vec<String> = s["top_genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap().to_string())
        .collect();
    assert!(!genres.is_empty());
}

#[sqlx::test]
async fn the_real_actions_feed_the_year_statistics(pool: PgPool) {
    // сквозной путь: действия через API → журнал → статистика за год
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let t = app
        .seed(&fx(10, "Real", "Настоящий", 12, 20, &[ACTION]))
        .await;
    let r = app
        .post("/v1/me/diary/entries", TOK_DIARY, U, json!({"title_id": t}))
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
    for p in [3, 7, 12] {
        let r = app
            .call(
                Method::PATCH,
                &format!("/v1/me/diary/entries/{t}"),
                Some(TOK_DIARY),
                Some(U),
                Some(json!({"progress": p})),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    let s = stats(&app, U, "year").await;
    assert_eq!(
        (
            s["total"].as_i64(),
            s["episodes"].as_i64(),
            s["minutes"].as_i64()
        ),
        (Some(1), Some(12), Some(240))
    );
    assert_eq!(s["by_status"]["completed"], 1);
    // повтор последнего изменения не добавляет серий
    app.call(
        Method::PATCH,
        &format!("/v1/me/diary/entries/{t}"),
        Some(TOK_DIARY),
        Some(U),
        Some(json!({"progress": 12})),
    )
    .await;
    assert_eq!(stats(&app, U, "year").await["episodes"], 12);
}

// ---------- настройки ----------

#[sqlx::test]
async fn settings_default_to_off_and_are_replaced_by_absolute_values(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let r = app.get("/v1/me/diary/settings", TOK_DIARY, U).await;
    assert_eq!(
        (
            r.body["list_public"].clone(),
            r.body["notify_new_episodes"].clone()
        ),
        (json!(false), json!(false))
    );

    let r = app
        .put(
            "/v1/me/diary/settings",
            TOK_DIARY,
            U,
            json!({"list_public": true, "notify_new_episodes": false}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["list_public"], true);
    // повтор того же запроса — то же состояние
    let again = app
        .put(
            "/v1/me/diary/settings",
            TOK_DIARY,
            U,
            json!({"list_public": true, "notify_new_episodes": false}),
        )
        .await;
    assert_eq!(again.body["list_public"], true);
    assert_eq!(app.count("select count(*) from diary.settings").await, 1);

    let r = app
        .put(
            "/v1/me/diary/settings",
            TOK_DIARY,
            U,
            json!({"list_public": true, "notify_new_episodes": true}),
        )
        .await;
    assert_eq!(r.body["notify_new_episodes"], true);
    let got = app.get("/v1/me/diary/settings", TOK_DIARY, U).await;
    assert_eq!(
        (
            got.body["list_public"].clone(),
            got.body["notify_new_episodes"].clone()
        ),
        (json!(true), json!(true))
    );
    // у другого пользователя свои
    assert_eq!(
        app.get("/v1/me/diary/settings", TOK_DIARY, U + 1)
            .await
            .body["list_public"],
        false
    );
}

#[sqlx::test]
async fn settings_reject_partial_and_unknown_bodies(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    for body in [
        json!({}),
        json!({"list_public": true}),
        json!({"list_public": "yes", "notify_new_episodes": false}),
        json!({"list_public": true, "notify_new_episodes": true, "extra": 1}),
    ] {
        let r = app
            .put("/v1/me/diary/settings", TOK_DIARY, U, body.clone())
            .await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::BAD_REQUEST, "invalid_payload"),
            "{body}"
        );
    }
    assert_eq!(app.count("select count(*) from diary.settings").await, 0);
}
