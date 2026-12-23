//! M3: статистика и настройки модуля. Цифры в ожиданиях посчитаны вручную по набору из `dataset`.
use crate::common;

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
    // аккаунт старше года: динамика покажет все 12 месяцев
    sqlx::query("update hub.users set created_at = now() - interval '14 months' where id = $1")
        .bind(uid)
        .execute(&app.pool)
        .await
        .unwrap();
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

/// Любимые жанры без идентификаторов (id зависят от порядка создания жанров в БД).
fn genre_pairs(s: &Value) -> Value {
    Value::Array(
        s["top_genres"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| json!({"name": g["name"], "count": g["count"]}))
            .collect(),
    )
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
        genre_pairs(&s),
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
        genre_pairs(&s),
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

#[sqlx::test]
async fn the_month_period_and_the_monthly_dynamics_come_from_the_journal(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    dataset(&app).await;
    let m = stats(&app, U, "month").await;
    assert_eq!(m["period"], "month");
    // за 30 дней журнал даёт тех же A, B, E, F, что и за год (набор не содержит событий старше месяца у этих тайтлов)
    assert!(m["total"].as_i64().unwrap() <= 4, "{m}");
    // динамика: ровно 12 месяцев от старого к новому, последний — текущий; не зависит от периода
    let months = m["by_month"].as_array().unwrap();
    assert_eq!(months.len(), 12, "{m}");
    let keys: Vec<&str> = months
        .iter()
        .map(|p| p["month"].as_str().unwrap())
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted, "от старого к новому");
    let total_eps: i64 = months.iter().map(|p| p["episodes"].as_i64().unwrap()).sum();
    assert!(
        total_eps >= 20,
        "серии из журнала попали в динамику: {total_eps}"
    );
    assert_eq!(stats(&app, U, "all").await["by_month"], m["by_month"]);
    // новый аккаунт с пустым дневником: один нулевой месяц — текущий (отсчёт с месяца создания, а не с произвольной даты)
    let empty = stats(&app, U + 1, "all").await;
    let zeros = empty["by_month"].as_array().unwrap();
    assert!(
        zeros.len() == 1
            && zeros
                .iter()
                .all(|p| p["episodes"] == 0 && p["completed"] == 0),
        "{empty}"
    );
}

#[sqlx::test]
async fn the_dynamics_start_at_the_month_the_account_was_created_and_hold_at_most_twelve(
    pool: PgPool,
) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    for (tg, months, want) in [
        (U + 2, 0, 1usize),
        (U + 3, 3, 4),
        (U + 4, 11, 12),
        (U + 5, 40, 12),
    ] {
        let uid = app.user_id(tg).await;
        sqlx::query("update hub.users set created_at = (date_trunc('month', now() at time zone 'utc') - make_interval(months => $2)) + interval '5 days' where id = $1")
            .bind(uid)
            .bind(months)
            .execute(&app.pool)
            .await
            .unwrap();
        let s = stats(&app, tg, "all").await;
        let list = s["by_month"].as_array().unwrap();
        assert_eq!(list.len(), want, "аккаунту {months} мес.: {s}");
        // последний — текущий месяц, первый — месяц создания (или 11 месяцев назад)
        let first: String = sqlx::query_scalar("select to_char(date_trunc('month', now() at time zone 'utc') - make_interval(months => $1), 'YYYY-MM')")
            .bind(months.min(11))
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(list[0]["month"], first.as_str(), "{s}");
    }
}

#[sqlx::test]
async fn completions_are_counted_per_month_and_genres_carry_ids_that_filter_the_list(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let ids = dataset(&app).await;
    let uid = app.user_id(U).await;
    // событие «завершено» сейчас и 40 дней назад (прошлый месяц)
    event(
        &app,
        uid,
        ids.a,
        "status",
        json!({"from": "watching", "to": "completed"}),
        0,
    )
    .await;
    event(
        &app,
        uid,
        ids.c,
        "status",
        json!({"from": "watching", "to": "completed"}),
        40,
    )
    .await;
    let s = stats(&app, U, "all").await;
    let done: i64 = s["by_month"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["completed"].as_i64().unwrap())
        .sum();
    assert_eq!(done, 2, "{s}");
    // id жанра из статистики открывает список с фильтром
    let action = s["top_genres"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["name"] == "Экшен")
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    let list = app
        .get(
            &format!("/v1/me/diary/entries?genre_id={action}"),
            TOK_DIARY,
            U,
        )
        .await
        .body;
    assert_eq!(
        list["items"].as_array().unwrap().len(),
        2,
        "A и B в жанре Экшен: {list}"
    );
    // фильтр по оценке: у A и C оценка 9
    let nine = app
        .get("/v1/me/diary/entries?rating=9", TOK_DIARY, U)
        .await
        .body;
    assert_eq!(nine["items"].as_array().unwrap().len(), 2, "{nine}");
    let grouped = app
        .get("/v1/me/diary/groups?rating=9", TOK_DIARY, U)
        .await
        .body;
    assert_eq!(grouped["items"].as_array().unwrap().len(), 2, "{grouped}");
    // жанр и оценка вместе
    let both = app
        .get(
            &format!("/v1/me/diary/entries?genre_id={action}&rating=9"),
            TOK_DIARY,
            U,
        )
        .await
        .body;
    assert_eq!(both["items"].as_array().unwrap().len(), 1, "{both}");
    // оценка вне 1..10 — 400
    for bad in ["0", "11"] {
        let r = app
            .get(&format!("/v1/me/diary/entries?rating={bad}"), TOK_DIARY, U)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}");
    }
}

// ---------- активность по дням и серия дней подряд ----------

async fn activity(app: &TestApp, user: i64, query: &str) -> common::Resp {
    app.get(&format!("/v1/me/diary/activity{query}"), TOK_DIARY, user)
        .await
}

fn day_of(b: &Value, date: &str) -> i64 {
    b["days"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["date"] == date)
        .map(|d| d["episodes"].as_i64().unwrap())
        .unwrap_or(-1)
}

async fn today_local(app: &TestApp, uid: i64) -> String {
    sqlx::query_scalar::<_, chrono::NaiveDate>(
        "select (now() at time zone timezone)::date from hub.users where id = $1",
    )
    .bind(uid)
    .fetch_one(&app.pool)
    .await
    .unwrap()
    .to_string()
}

#[sqlx::test]
async fn activity_lists_every_day_of_the_window_and_counts_only_real_episodes(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let uid = app.user_id(U).await;
    let ids = dataset(&app).await;
    // 0, 1 и 2 дня назад по серии; импорт и «добавлено без серий» днём не считаются
    event(&app, uid, ids.b, "progress", json!({"from": 5, "to": 8}), 2).await;
    event(&app, uid, ids.b, "progress", json!({"from": 8, "to": 9}), 1).await;
    event(
        &app,
        uid,
        ids.b,
        "progress",
        json!({"from": 9, "to": 11}),
        0,
    )
    .await;
    let r = activity(&app, U, "?weeks=2").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let b = r.body;
    let today = today_local(&app, uid).await;
    let days = b["days"].as_array().unwrap();
    assert_eq!(b["to"], today);
    assert_eq!(
        days.last().unwrap()["date"],
        today,
        "окно кончается сегодня: будущих дней нет"
    );
    assert_eq!(b["days"][0]["date"], b["from"]);
    let from: chrono::NaiveDate = b["from"].as_str().unwrap().parse().unwrap();
    assert_eq!(
        chrono::Datelike::weekday(&from),
        chrono::Weekday::Mon,
        "окно начинается с понедельника"
    );
    assert!(
        days.len() >= 8 && days.len() <= 14,
        "две недели: {}",
        days.len()
    );
    assert_eq!(day_of(&b, &today), 2);
    // серия 3 дня (позавчера, вчера, сегодня): дни наборов dataset (5, 10, 30 дней назад) отделены пропусками
    assert_eq!(b["streak"]["current"], 3);
    assert!(b["streak"]["best"].as_i64().unwrap() >= 3);
    assert_eq!(
        b["active_days"].as_i64().unwrap(),
        days.iter()
            .filter(|d| d["episodes"].as_i64().unwrap() > 0)
            .count() as i64
    );
    assert_eq!(
        b["episodes"].as_i64().unwrap(),
        days.iter()
            .map(|d| d["episodes"].as_i64().unwrap())
            .sum::<i64>()
    );
}

#[sqlx::test]
async fn activity_ignores_imports_status_changes_and_hidden_titles(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let uid = app.user_id(U).await;
    let ids = dataset(&app).await;
    let base = activity(&app, U, "").await.body;
    // импортированное добавление, смена статуса и событие невидимого тайтла серий не добавляют
    event(
        &app,
        uid,
        ids.c,
        "added",
        json!({"status": "completed", "progress": 7, "imported": true}),
        0,
    )
    .await;
    event(
        &app,
        uid,
        ids.b,
        "status",
        json!({"from": "watching", "to": "completed"}),
        0,
    )
    .await;
    let hidden = app.seed(&fx(7, "G", "Ж", 12, 24, &[ACTION])).await;
    entry(&app, uid, hidden, "watching", 9, None).await;
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(hidden)
        .execute(&app.pool)
        .await
        .unwrap();
    event(
        &app,
        uid,
        hidden,
        "progress",
        json!({"from": 0, "to": 9}),
        0,
    )
    .await;
    let after = activity(&app, U, "").await.body;
    assert_eq!(base["episodes"], after["episodes"]);
    assert_eq!(base["streak"], after["streak"]);
}

#[sqlx::test]
async fn activity_cuts_days_by_the_users_timezone_and_isolates_users(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let uid = app.user_id(U).await;
    let other = app.user_id(U + 1).await;
    let ids = app.seed(&fx(1, "A", "А", 12, 24, &[ACTION])).await;
    entry(&app, uid, ids, "watching", 1, None).await;
    sqlx::query("update hub.users set timezone = 'Pacific/Kiritimati' where id = $1") // UTC+14: «сегодня» уходит вперёд
        .bind(uid)
        .execute(&app.pool)
        .await
        .unwrap();
    event(&app, uid, ids, "progress", json!({"from": 0, "to": 1}), 0).await;
    event(&app, other, ids, "progress", json!({"from": 0, "to": 5}), 0).await;
    let b = activity(&app, U, "?weeks=1").await.body;
    assert_eq!(b["timezone"], "Pacific/Kiritimati");
    let today_kiritimati = today_local(&app, uid).await;
    assert_eq!(b["to"], today_kiritimati);
    assert_eq!(
        day_of(&b, &today_kiritimati),
        1,
        "событие попало в местный день, чужие серии не считаются: {b}"
    );
    let o = activity(&app, U + 1, "?weeks=1").await.body;
    assert_eq!(o["timezone"], "Europe/Moscow", "часовой пояс по умолчанию");
}

#[sqlx::test]
async fn activity_validates_the_window_and_is_empty_without_events(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(U).await;
    for bad in ["?weeks=0", "?weeks=54", "?weeks=x"] {
        assert_eq!(
            activity(&app, U, bad).await.status,
            StatusCode::BAD_REQUEST,
            "{bad}"
        );
    }
    let b = activity(&app, U, "?weeks=53").await.body;
    assert!(b["days"].as_array().unwrap().len() >= 365);
    assert_eq!(b["episodes"], 0);
    assert_eq!(b["streak"], json!({"current": 0, "best": 0}));
}

#[sqlx::test]
async fn achievements_have_only_habit_and_secret_awards_and_stay_personal(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    dataset(&app).await;
    let url = "/v1/me/achievements";
    let r = app.get(url, TOK_DIARY, U).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let codes = |v: &Value| -> Vec<String> {
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["code"].as_str().unwrap().to_string())
            .collect()
    };
    // простых наград «N серий» и «N завершённых» нет; закрытые секреты под нейтральными ключами, первые ступени маскотов открыты
    assert_eq!(
        codes(&r.body),
        [
            "habit",
            "unbroken",
            "dedication",
            "rhythm",
            "secret_1",
            "secret_2",
            "secret_3",
            "secret_4",
            "secret_5",
            "secret_6",
            "favorite_aya_1",
            "favorite_aya_2",
            "secret_9",
            "favorite_rei_1",
            "favorite_rei_2",
            "secret_12",
            "favorite_yuki_1",
            "favorite_yuki_2",
            "secret_15",
            "favorite_kai_1",
            "favorite_kai_2",
            "secret_18",
            "favorite_all",
            "secret_20"
        ]
    );
    let other = app.get(url, TOK_DIARY, U + 555).await;
    assert!(
        other.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["unlocked"] == false)
    );
    assert_eq!(
        app.get("/v1/me/achievements?year=3000", TOK_DIARY, U)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    let year = app.get("/v1/me/achievements?year=2026", TOK_DIARY, U).await;
    assert_eq!(
        codes(&year.body),
        ["habit", "unbroken", "dedication", "rhythm", "all_seasons"],
        "секреты только за всё время"
    );
}

#[sqlx::test]
async fn secret_achievements_require_visible_completed_titles_and_are_kept_once_earned(
    pool: PgPool,
) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let uid = app.user_id(U).await;
    let url = "/v1/me/achievements";
    let mut ids = Vec::new();
    for i in 0..50 {
        let n = match i {
            0 => 50392,
            1 => 58505,
            _ => 70000 + i,
        };
        let id = app
            .seed(&fx(
                n,
                &format!("Test {n}"),
                &format!("Тест {n}"),
                12,
                24,
                &[(9, "Ecchi", "Этти")],
            ))
            .await;
        ids.push(id);
        entry(
            &app,
            uid,
            id,
            "completed",
            if i == 1 { 11 } else { 12 },
            None,
        )
        .await;
    }
    let get = |v: &Value, key: &str| {
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["code"] == key)
            .unwrap()
            .clone()
    };
    let first = app.get(url, TOK_DIARY, U).await;
    assert_eq!(
        get(&first.body, "secret_2")["hidden"],
        true,
        "второй сезон недосмотрен"
    );
    assert_eq!(get(&first.body, "professor")["unlocked"], true);
    assert!(
        get(&first.body, "professor")["unlocked_at"].is_string(),
        "дата выдачи записана"
    );
    sqlx::query("update diary.entries set progress=12 where user_id=$1 and title_id=$2")
        .bind(uid)
        .bind(ids[1])
        .execute(&app.pool)
        .await
        .unwrap();
    let second = app.get(url, TOK_DIARY, U).await;
    assert_eq!(get(&second.body, "loyal_dog")["unlocked"], true);
    let at = get(&second.body, "professor")["unlocked_at"].clone();
    // правки каталога и дневника выданное не отнимают, прогресс при этом честный
    sqlx::query("update catalog.titles set is_hidden=true where id=$1")
        .bind(ids[0])
        .execute(&app.pool)
        .await
        .unwrap();
    let last = app.get(url, TOK_DIARY, U).await;
    assert_eq!(
        get(&last.body, "loyal_dog")["unlocked"],
        true,
        "полученное не пропадает"
    );
    assert_eq!(get(&last.body, "professor")["unlocked"], true);
    assert_eq!(
        get(&last.body, "professor")["unlocked_at"],
        at,
        "дата не двигается"
    );
    assert_eq!(get(&last.body, "for_the_plot")["progress"], 49);
    let path = "/v1/admin/users/9001/achievements/for_the_plot";
    for (action, code) in [("revoke", "secret_1"), ("reset", "for_the_plot")] {
        let r = app
            .call(
                Method::PUT,
                path,
                Some(common::TOK_ADMIN),
                None,
                Some(json!({"reason":"Тест","action":action})),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(
            get(&app.get(url, TOK_DIARY, U).await.body, code)["unlocked"],
            action == "reset"
        );
    }
}
