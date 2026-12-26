//! Профиль человека: свой целиком, чужой по уровню доступа, без никнейма и тарифа друга, общие друзья числом.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::shiki::Fixture;
use common::{Resp, TOK_ADMIN, TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

pub const A: i64 = 7101;
pub const B: i64 = 7102;
pub const C: i64 = 7103;
pub const D: i64 = 7104;

pub async fn call(app: &TestApp, m: Method, path: &str, user: i64, body: Option<Value>) -> Resp {
    app.call(m, path, Some(TOK_DIARY), Some(user), body).await
}

pub async fn befriend(app: &TestApp, a: i64, b: i64) -> i64 {
    let r = call(
        app,
        Method::POST,
        "/v1/me/friends/invites",
        a,
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let code = r.body["code"].as_str().unwrap().to_string();
    let r = call(
        app,
        Method::POST,
        "/v1/me/friends/invites/accept",
        b,
        Some(json!({"code": code})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["link_id"].as_i64().unwrap()
}

pub async fn set_level(app: &TestApp, owner: i64, link: i64, level: &str) {
    let r = call(
        app,
        Method::PUT,
        &format!("/v1/me/friends/{link}/prefs"),
        owner,
        Some(json!({"level": level})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

pub async fn setup(pool: PgPool) -> TestApp {
    let app = TestApp::new(pool).await;
    for (tg, name) in [(A, "Аня"), (B, "Боря"), (C, "Вика"), (D, "Глеб")] {
        let id = app.user_id(tg).await;
        sqlx::query("update hub.users set display_name = $2 where id = $1")
            .bind(id)
            .bind(name)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    app
}

/// Дневник Ани: «смотрит» (3 серии, оценка 9) и «просмотрено» (оценка 7), с заметкой, которой в профиле быть не должно.
async fn diary_of_a(app: &TestApp) {
    for (id, status) in [(32001, "watching"), (32002, "completed")] {
        let t = app
            .seed(&Fixture::new(
                id,
                &format!("Show {id}"),
                &format!("Шоу {id}"),
                "ongoing",
            ))
            .await;
        let r = call(
            app,
            Method::POST,
            "/v1/me/diary/entries",
            A,
            Some(json!({"title_id": t, "status": status})),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        let body = if id == 32001 {
            json!({"progress": 3, "rating": 9, "note": "секретная заметка"})
        } else {
            json!({"rating": 7})
        };
        let r = call(
            app,
            Method::PATCH,
            &format!("/v1/me/diary/entries/{t}"),
            A,
            Some(body),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
}

async fn profile_of(app: &TestApp, viewer: i64, link: i64) -> Resp {
    call(
        app,
        Method::GET,
        &format!("/v1/me/friends/{link}/profile"),
        viewer,
        None,
    )
    .await
}

#[sqlx::test]
async fn my_profile_shows_everything_with_the_plan_and_no_mutual_friends(pool: PgPool) {
    let app = setup(pool).await;
    diary_of_a(&app).await;
    let r = call(&app, Method::GET, "/v1/me/profile", A, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let p = &r.body;
    assert_eq!(p["is_self"], true);
    assert_eq!(p["access"], "history");
    assert_eq!(p["name"], "Аня");
    assert_eq!(p["pro"], false);
    assert!(p.get("mutual_friends").is_none(), "{p}");
    assert_eq!(p["stats"]["titles"], 2);
    assert_eq!(p["stats"]["completed"], 1);
    assert_eq!(p["stats"]["watching"], 1);
    // 3 серии у «смотрю» + все серии завершённого тайтла
    assert_eq!(p["stats"]["episodes"], 15);
    assert_eq!(p["stats"]["rated"], 2);
    assert_eq!(p["stats"]["average_rating"], 8.0);
    assert_eq!(p["watching"].as_array().unwrap().len(), 1);
    assert_eq!(p["favorites"][0]["rating"], 9, "лучшая оценка первой");
    assert_eq!(p["genres"][0]["percent"], 100);
    assert!(!p["activity"].as_array().unwrap().is_empty(), "{p}");
    assert!(!p.to_string().contains("секретная заметка"), "{p}");
}

#[sqlx::test]
async fn a_friend_sees_exactly_what_the_level_allows_and_never_the_plan_or_handle(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    diary_of_a(&app).await;
    // (уровень, итоги, оценки в итогах, смотрит, любимое, лента)
    for (level, stats, rated, watching, favorites, activity) in [
        ("none", false, false, 0, 0, 0),
        ("list", true, false, 1, 0, 0),
        ("ratings", true, true, 1, 2, 0),
        ("history", true, true, 1, 2, 1),
    ] {
        set_level(&app, A, link, level).await;
        let r = profile_of(&app, B, link).await;
        assert_eq!(r.status, StatusCode::OK, "{level}: {:?}", r.body);
        let p = &r.body;
        assert_eq!(p["is_self"], false);
        assert_eq!(p["access"], level);
        assert_eq!(p["name"], "Аня", "имя видно на любом уровне");
        assert_eq!(p.get("stats").is_some(), stats, "{level}: {p}");
        if stats {
            assert_eq!(p["stats"].get("rated").is_some(), rated, "{level}: {p}");
            assert_eq!(
                p["stats"].get("average_rating").is_some(),
                rated,
                "{level}: {p}"
            );
        }
        assert_eq!(p["watching"].as_array().unwrap().len(), watching, "{level}");
        assert_eq!(
            p["favorites"].as_array().unwrap().len(),
            favorites,
            "{level}"
        );
        assert_eq!(
            !p["activity"].as_array().unwrap().is_empty(),
            activity > 0,
            "{level}: {p}"
        );
        assert!(
            p.get("pro").is_none(),
            "{level}: тариф друга не показывается: {p}"
        );
        // дату проверяем отдельно: в её микросекундах номер может сложиться случайно
        let mut shown = p.clone();
        let since = shown.as_object_mut().unwrap().remove("member_since");
        assert!(since.is_some_and(|d| d.is_string()), "{level}: {p}");
        if let Some(list) = shown["activity"].as_array_mut() {
            for item in list {
                item.as_object_mut().unwrap().remove("at");
            }
        }
        let text = shown.to_string().to_lowercase();
        for s in ["секретная заметка", "7101", "7102", "username"] {
            assert!(!text.contains(s), "{level}: «{s}» в ответе: {text}");
        }
    }
}

#[sqlx::test]
async fn mutual_friends_are_a_count_without_names(pool: PgPool) {
    let app = setup(pool).await;
    let ab = befriend(&app, A, B).await;
    befriend(&app, A, C).await;
    befriend(&app, B, C).await;
    befriend(&app, A, D).await;
    let r = profile_of(&app, B, ab).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["mutual_friends"], 1, "общая только Вика: {}", r.body);
    assert!(!r.body.to_string().contains("Вика"), "{}", r.body);
}

#[sqlx::test]
async fn a_foreign_blocked_or_unknown_link_gives_the_same_not_found(pool: PgPool) {
    let app = setup(pool).await;
    let ab = befriend(&app, A, B).await;
    let ad = befriend(&app, A, D).await;
    call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/{ad}/block"),
        A,
        None,
    )
    .await;
    let foreign = profile_of(&app, C, ab).await;
    let blocked = profile_of(&app, D, ad).await;
    let unknown = profile_of(&app, B, 999_999).await;
    for r in [&foreign, &blocked, &unknown] {
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    }
    let shape = |r: &Resp| (r.body["code"].clone(), r.body["detail"].clone());
    assert_eq!(shape(&foreign), shape(&unknown), "отказы неразличимы");
    assert_eq!(shape(&blocked), shape(&unknown), "отказы неразличимы");
}

pub async fn put_settings(app: &TestApp, user: i64, body: Value) -> Resp {
    call(
        app,
        Method::PUT,
        "/v1/me/profile/settings",
        user,
        Some(body),
    )
    .await
}

#[sqlx::test]
async fn profile_switches_hide_blocks_from_friends_but_not_from_the_owner(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    befriend(&app, A, C).await;
    befriend(&app, B, C).await;
    diary_of_a(&app).await;
    set_level(&app, A, link, "history").await;

    // по умолчанию всё включено
    let s = call(&app, Method::GET, "/v1/me/profile/settings", A, None).await;
    assert_eq!(s.status, StatusCode::OK, "{:?}", s.body);
    for k in [
        "show_stats",
        "show_watching",
        "show_favorites",
        "show_genres",
        "show_activity",
        "show_mutual",
    ] {
        assert_eq!(s.body[k], true, "{k}: {}", s.body);
    }

    // частичное изменение: остальное не трогаем
    let r = put_settings(
        &app,
        A,
        json!({"show_favorites": false, "show_activity": false, "show_mutual": false}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (
            r.body["show_favorites"].clone(),
            r.body["show_stats"].clone()
        ),
        (json!(false), json!(true))
    );

    let p = profile_of(&app, B, link).await.body;
    assert!(p["favorites"].as_array().unwrap().is_empty(), "{p}");
    assert!(p["activity"].as_array().unwrap().is_empty(), "{p}");
    assert!(p.get("mutual_friends").is_none(), "{p}");
    assert!(p.get("stats").is_some(), "включённый блок остался: {p}");
    assert!(!p["watching"].as_array().unwrap().is_empty(), "{p}");

    // выключатель не расширяет доступ: закрытый уровнем блок не появляется
    set_level(&app, A, link, "list").await;
    put_settings(
        &app,
        A,
        json!({"show_favorites": true, "show_stats": false, "show_genres": false}),
    )
    .await;
    let p = profile_of(&app, B, link).await.body;
    assert!(p["favorites"].as_array().unwrap().is_empty(), "{p}");
    assert!(
        p.get("stats").is_none() && p["genres"].as_array().unwrap().is_empty(),
        "{p}"
    );

    // свою страницу владелец видит целиком
    let me = call(&app, Method::GET, "/v1/me/profile", A, None)
        .await
        .body;
    assert!(
        me.get("stats").is_some() && !me["favorites"].as_array().unwrap().is_empty(),
        "{me}"
    );

    // чужие настройки не читаются через ручку друга; неизвестные поля — 400
    let bad = put_settings(&app, A, json!({"show_everything": true})).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
}

async fn grant(app: &TestApp, tg: i64, code: &str) {
    let r = app
        .call(
            Method::PUT,
            &format!("/v1/admin/users/{tg}/achievements/{code}"),
            Some(TOK_ADMIN),
            None,
            Some(json!({"action": "grant", "reason": "Тест"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

#[sqlx::test]
async fn the_shelf_shows_earned_awards_and_the_condition_only_to_those_who_earned_it(pool: PgPool) {
    let app = setup(pool).await;
    let link = befriend(&app, A, B).await;
    set_level(&app, A, link, "list").await;
    grant(&app, A, "loyal_dog").await;

    let own = call(&app, Method::GET, "/v1/me/profile", A, None)
        .await
        .body;
    assert_eq!(
        (
            own["achievements"]["unlocked"].clone(),
            own["achievements"]["total"].clone()
        ),
        (json!(1), json!(24))
    );
    assert_eq!(
        own["achievements"]["items"][0]["condition"]
            .as_str()
            .map(|c| c.contains("Раба спецотряда")),
        Some(true),
        "владелец видит условие"
    );

    let seen = profile_of(&app, B, link).await.body;
    let item = &seen["achievements"]["items"][0];
    assert_eq!(item["code"], "loyal_dog");
    assert_eq!(item["title"], "Верный пёс", "название и картинка видны");
    assert!(
        item["condition"].is_null(),
        "условие чужой секретной награды не раскрывается: {seen}"
    );
    assert!(item["artwork"].is_string());

    grant(&app, B, "loyal_dog").await;
    let both = profile_of(&app, B, link).await.body;
    assert!(
        both["achievements"]["items"][0]["condition"].is_string(),
        "кто награду получил сам, видит и условие"
    );

    // выключатель и уровень доступа убирают полку целиком
    let r = call(
        &app,
        Method::PUT,
        "/v1/me/profile/settings",
        A,
        Some(json!({"show_achievements": false})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(
        profile_of(&app, B, link)
            .await
            .body
            .get("achievements")
            .is_none()
    );
    assert!(
        call(&app, Method::GET, "/v1/me/profile", A, None)
            .await
            .body
            .get("achievements")
            .is_some(),
        "свою полку владелец видит всегда"
    );
    call(
        &app,
        Method::PUT,
        "/v1/me/profile/settings",
        A,
        Some(json!({"show_achievements": true})),
    )
    .await;
    set_level(&app, A, link, "none").await;
    assert!(
        profile_of(&app, B, link)
            .await
            .body
            .get("achievements")
            .is_none()
    );
}
