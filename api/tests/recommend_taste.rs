//! Профиль вкуса по настоящему дневнику: оценки от шкалы пользователя, веса жанров, «в планах» без сигнала.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

mod common;

use anime_api::services::recommend::taste::{self, Affinity};
use axum::http::StatusCode;
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::json;
use sqlx::PgPool;

const USER: i64 = 8801;

fn show(id: i64, name: &str, genre: (i64, &str, &str)) -> Fixture {
    let mut f = Fixture::new(id, name, name, "released");
    f.genres.clear();
    f.genre(genre.0, genre.1, genre.2)
}

async fn add(app: &TestApp, f: Fixture, status: &str, rating: Option<i16>) -> i64 {
    let id = app.seed(&f).await;
    let mut body = json!({"title_id": id, "status": status});
    if let Some(r) = rating {
        body["rating"] = json!(r);
    }
    let r = app
        .post("/v1/me/diary/entries", TOK_DIARY, USER, body)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    id
}

#[sqlx::test]
async fn the_profile_reads_the_real_diary_by_the_users_own_scale(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user_id = app.user_id(USER).await;
    let action = (10, "Action", "Экшен");
    let drama = (11, "Drama", "Драма");
    let mut loved = Vec::new();
    // шесть любимых экшенов (10) и шесть нелюбимых драм (5): шкала относительная, у человека «хорошо» — 10
    for i in 0..6 {
        loved.push(
            add(
                &app,
                show(100 + i, &format!("A{i}"), action),
                "completed",
                Some(10),
            )
            .await,
        );
        add(
            &app,
            show(200 + i, &format!("D{i}"), drama),
            "completed",
            Some(5),
        )
        .await;
    }
    let planned = add(&app, show(300, "Plan", drama), "planned", None).await;
    let dropped = add(&app, show(301, "Drop", drama), "dropped", None).await;

    let p = taste::load(&app.pool, user_id).await.unwrap();
    assert!(p.scale.is_relative());
    assert_eq!(p.scale.rated(), 12);
    let names: Vec<&str> = p.genres.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Экшен", "Драма"], "{:?}", p.genres);
    assert!(p.genres[0].weight > 0.0 && p.genres[1].weight < 0.0);
    // «в планах» сигнала не даёт, брошенное без оценки — нелюбимое
    assert!(p.titles.iter().all(|t| t.title_id != planned));
    let d = p.titles.iter().find(|t| t.title_id == dropped).unwrap();
    assert_eq!(d.affinity, Affinity::Disliked);
    assert!(
        p.titles_with(Affinity::Loved)
            .all(|t| loved.contains(&t.title_id))
    );
    assert_eq!(p.titles_with(Affinity::Loved).count(), 6);
}

#[sqlx::test]
async fn an_empty_diary_gives_an_empty_profile(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user_id = app.user_id(USER + 1).await;
    let p = taste::load(&app.pool, user_id).await.unwrap();
    assert!(p.titles.is_empty() && p.genres.is_empty());
    assert!(!p.scale.is_relative());
}
