//! Профиль вкуса по настоящему дневнику: оценки от шкалы пользователя, веса жанров, «в планах» без сигнала.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::recommend::taste::{self, Affinity};
use axum::http::StatusCode;
use common::{TOK_DIARY, TestApp, shiki::Fixture, tags::tagged};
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

#[sqlx::test]
async fn the_taste_summary_names_what_stands_out_in_the_history_and_leaves_out_what_every_title_has(
    pool: PgPool,
) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let drama = (11, "Drama", "Драма");
    // фон каталога: тридцать тайтлов со «взрослыми героями» (он общий для всего каталога), чтобы «игровой мир» и «турниры» выделялись на нём
    for i in 0..30 {
        let filler = app
            .seed(&show(
                900 + i,
                &format!("Filler {i}"),
                (13, "Comedy", "Комедия"),
            ))
            .await;
        tagged(&app, filler, "batch", &[("adult_cast", None)]).await;
    }
    // шесть любимых тайтлов с RPG и мечами и шесть нелюбимых с романтикой; «взрослые герои» есть у всех двенадцати
    for i in 0..6 {
        let loved = add(
            &app,
            show(300 + i, &format!("L{i}"), drama),
            "completed",
            Some(10),
        )
        .await;
        tagged(
            &app,
            loved,
            "batch",
            &[
                ("game_world", None),
                ("tournament_battles", None),
                ("adult_cast", None),
            ],
        )
        .await;
        let disliked = add(
            &app,
            show(400 + i, &format!("D{i}"), drama),
            "completed",
            Some(4),
        )
        .await;
        tagged(
            &app,
            disliked,
            "batch",
            &[("romance_main", None), ("adult_cast", None)],
        )
        .await;
    }
    let r = app
        .get("/v1/me/recommendations/taste", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let keys = |field: &str| -> Vec<String> {
        r.body[field]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["key"].as_str().unwrap().to_string())
            .collect()
    };
    let tags = keys("typical_tags");
    assert!(
        tags.iter().any(|k| k == "game_world") && tags.iter().any(|k| k == "tournament_battles"),
        "{tags:?}"
    );
    assert!(
        !tags.iter().any(|k| k == "adult_cast"),
        "общий для всех тег не характерен: {tags:?}"
    );
    let game = r.body["typical_tags"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "game_world")
        .unwrap();
    assert_eq!(
        (game["ru"].as_str(), game["count"].as_i64()),
        (Some("Игровой мир"), Some(6))
    );
    assert_eq!(r.body["franchises"], 12);
    assert_eq!(r.body["fit"]["rated_franchises"], 12);
    assert_eq!(
        (
            r.body["signal_titles"].as_i64(),
            r.body["rated_titles"].as_i64()
        ),
        (Some(12), Some(12))
    );
}

#[sqlx::test]
async fn the_taste_summary_is_off_with_the_feature(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let r = app
        .get("/v1/me/recommendations/taste", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
}

#[sqlx::test]
async fn the_taste_export_hands_out_the_diary_with_features_and_the_rarity_of_each_feature(
    pool: PgPool,
) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let drama = (11, "Drama", "Драма");
    let a = add(&app, show(500, "A", drama), "completed", Some(9)).await;
    let b = add(&app, show(501, "B", drama), "dropped", Some(3)).await;
    add(&app, show(502, "Planned", drama), "planned", None).await;
    tagged(
        &app,
        a,
        "batch",
        &[("game_world", None), ("fanservice", Some(3))],
    )
    .await;
    tagged(&app, b, "batch", &[("romance_main", None)]).await;

    let r = app
        .get("/v1/me/recommendations/taste/export", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let entries = r.body["entries"].as_array().unwrap();
    assert_eq!(
        entries.len(),
        2,
        "«в планах» сигнала не даёт и в выгрузку не входит"
    );
    let first = entries.iter().find(|e| e["title_id"] == a).unwrap();
    assert_eq!(
        (first["status"].as_str(), first["rating"].as_i64()),
        (Some("completed"), Some(9))
    );
    let features: Vec<&str> = first["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap())
        .collect();
    assert!(
        features.contains(&"game_world") && features.contains(&"fanservice:high"),
        "{features:?}"
    );
    assert!(
        features.iter().any(|f| f.starts_with('g')),
        "жанры тоже признаки: {features:?}"
    );
    let catalog = r.body["catalog"].as_array().unwrap();
    let titles = |f: &str| {
        catalog
            .iter()
            .find(|c| c["feature"] == f)
            .and_then(|c| c["titles"].as_i64())
    };
    assert_eq!(
        (titles("game_world"), titles("romance_main")),
        (Some(1), Some(1))
    );
    assert_eq!(r.body["visible_titles"], 3);
    assert_eq!(
        r.body["vocab_version"],
        anime_api::services::tags::vocab::VOCAB_VERSION
    );
}
