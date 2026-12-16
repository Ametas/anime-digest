//! M2: дневник. Правила, идемпотентность и параллелизм, лимит тарифа, 18+, журнал и события, списки.
use crate::common;

use anime_api::jobs::outbox;
use axum::http::{Method, StatusCode};
use common::{
    TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const U: i64 = 8001;

struct Titles {
    /// 12 серий, вышел.
    full: i64,
    /// идёт, число серий неизвестно, вышло 50
    long: i64,
    /// идёт, 24 серии, вышло 6
    partial: i64,
    /// анонс
    anons: i64,
    /// фильм на 1 серию
    movie: i64,
}

async fn setup(pool: PgPool) -> (TestApp, Titles) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let t = Titles {
        full: app
            .seed(&Fixture::new(1, "Full", "Полный", "released").episodes(12, 12))
            .await,
        long: app
            .seed(&Fixture::new(2, "Long", "Длинный", "ongoing").episodes(0, 50))
            .await,
        partial: app
            .seed(&Fixture::new(3, "Partial", "Частичный", "ongoing").episodes(24, 6))
            .await,
        anons: app
            .seed(&Fixture::new(4, "Anons", "Анонс", "anons").episodes(12, 0))
            .await,
        movie: app
            .seed(&Fixture::new(5, "Movie", "Фильм", "released").episodes(1, 1))
            .await,
    };
    (app, t)
}

async fn add(app: &TestApp, user: i64, body: Value) -> common::Resp {
    app.post("/v1/me/diary/entries", TOK_DIARY, user, body)
        .await
}

async fn patch(app: &TestApp, user: i64, title: i64, body: Value) -> common::Resp {
    app.call(
        Method::PATCH,
        &format!("/v1/me/diary/entries/{title}"),
        Some(TOK_DIARY),
        Some(user),
        Some(body),
    )
    .await
}

async fn delete(app: &TestApp, user: i64, title: i64) -> common::Resp {
    app.call(
        Method::DELETE,
        &format!("/v1/me/diary/entries/{title}"),
        Some(TOK_DIARY),
        Some(user),
        None,
    )
    .await
}

async fn journal(app: &TestApp, title: i64) -> Vec<String> {
    sqlx::query_scalar("select kind from diary.events where title_id = $1 order by id")
        .bind(title)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

fn entry(r: &common::Resp) -> &Value {
    assert!(r.status.is_success(), "{:?} {:?}", r.status, r.body);
    r.body.get("entry").unwrap_or(&r.body)
}

// ---------- правила ----------

#[sqlx::test]
async fn rules_planned_to_watching_autocomplete_and_manual_completed(pool: PgPool) {
    let (app, t) = setup(pool).await;

    let r = add(&app, U, json!({"title_id": t.full})).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(entry(&r)["status"], "planned");
    assert!(entry(&r)["started_at"].is_null());

    // первое увеличение прогресса: planned → watching + дата начала
    let r = patch(&app, U, t.full, json!({"progress": 1})).await;
    assert_eq!(entry(&r)["status"], "watching");
    assert!(!entry(&r)["started_at"].is_null());
    assert_eq!(entry(&r)["completed_now"], false);

    // последняя серия: completed + finished_at + completed_now
    let r = patch(&app, U, t.full, json!({"progress": 12})).await;
    assert_eq!(entry(&r)["status"], "completed");
    assert!(!entry(&r)["finished_at"].is_null());
    assert_eq!(entry(&r)["completed_now"], true);
    // повтор: completed_now уже ложь, событий не прибавилось
    let before = app.events("diary.entry_completed").await;
    let r = patch(&app, U, t.full, json!({"progress": 12})).await;
    assert_eq!(entry(&r)["completed_now"], false);
    assert_eq!(app.events("diary.entry_completed").await, before);
    assert_eq!(before, 1);

    // ручной completed ставит максимум
    add(&app, U, json!({"title_id": t.movie, "status": "watching"})).await;
    let r = add(&app, U, json!({"title_id": t.long, "status": "watching"})).await;
    assert_eq!(entry(&r)["progress"], 0);
    let r = patch(&app, U, t.long, json!({"status": "completed"})).await;
    assert_eq!(
        entry(&r)["progress"],
        50,
        "максимум идущего без известного числа серий = вышедшие"
    );
    assert_eq!(entry(&r)["completed_now"], true);
    let r = add(
        &app,
        U + 1,
        json!({"title_id": t.full, "status": "watching"}),
    )
    .await;
    assert_eq!(entry(&r)["progress"], 0);
    let r = patch(&app, U + 1, t.full, json!({"status": "completed"})).await;
    assert_eq!(entry(&r)["progress"], 12);

    // последняя серия фильма сразу завершает
    let r = patch(&app, U, t.movie, json!({"progress": 1})).await;
    assert_eq!(entry(&r)["status"], "completed");
}

#[sqlx::test]
async fn progress_ceiling_known_total_ongoing_unknown_total_and_partial(pool: PgPool) {
    let (app, t) = setup(pool).await;
    for id in [t.full, t.long, t.partial, t.anons] {
        let r = add(&app, U, json!({"title_id": id})).await;
        assert!(r.status.is_success(), "{:?}", r.body);
    }
    let bad = |r: &common::Resp| (r.status, r.code().to_string());
    // известное число серий
    assert_eq!(
        bad(&patch(&app, U, t.full, json!({"progress": 13})).await),
        (StatusCode::BAD_REQUEST, "invalid_payload".into())
    );
    assert_eq!(
        patch(&app, U, t.full, json!({"progress": 12})).await.status,
        StatusCode::OK
    );
    // идущий без известного числа: потолок = вышедшие (50)
    assert_eq!(
        patch(&app, U, t.long, json!({"progress": 51})).await.status,
        StatusCode::BAD_REQUEST
    );
    let r = patch(&app, U, t.long, json!({"progress": 50})).await;
    assert_eq!(
        entry(&r)["status"],
        "watching",
        "идущий тайтл без числа серий не завершается сам"
    );
    // идущий с известным числом, но вышло 6
    assert_eq!(
        patch(&app, U, t.partial, json!({"progress": 7}))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        patch(&app, U, t.partial, json!({"progress": 6}))
            .await
            .status,
        StatusCode::OK
    );
    // анонс: смотреть пока нечего
    assert_eq!(
        patch(&app, U, t.anons, json!({"progress": 1})).await.status,
        StatusCode::BAD_REQUEST
    );
    // отрицательный и нецелый
    assert_eq!(
        patch(&app, U, t.full, json!({"progress": -1})).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        patch(&app, U, t.full, json!({"progress": 1.5}))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    // ошибка не оставляет следов в журнале
    assert_eq!(journal(&app, t.anons).await, ["added"]);
}

#[sqlx::test]
async fn rating_and_note_boundaries(pool: PgPool) {
    let (app, t) = setup(pool).await;
    add(&app, U, json!({"title_id": t.full})).await;
    // у planned оценки нет
    let r = patch(&app, U, t.full, json!({"rating": 5})).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_payload")
    );
    patch(&app, U, t.full, json!({"progress": 1})).await;
    for bad in [0, 11, -1, 100] {
        assert_eq!(
            patch(&app, U, t.full, json!({"rating": bad})).await.status,
            StatusCode::BAD_REQUEST,
            "{bad}"
        );
    }
    for ok in [1, 10, 7] {
        let r = patch(&app, U, t.full, json!({"rating": ok})).await;
        assert_eq!(entry(&r)["rating"], ok);
    }
    // снять оценку
    let r = patch(&app, U, t.full, json!({"rating": null})).await;
    assert!(entry(&r)["rating"].is_null());
    // заметка
    let r = patch(&app, U, t.full, json!({"note": "я".repeat(1000)})).await;
    assert_eq!(entry(&r)["note"].as_str().unwrap().chars().count(), 1000);
    let r = patch(&app, U, t.full, json!({"note": "я".repeat(1001)})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = patch(&app, U, t.full, json!({"note": null})).await;
    assert!(entry(&r)["note"].is_null());
    // возврат в планы обнуляет прогресс и оценку
    patch(&app, U, t.full, json!({"rating": 9})).await;
    let r = patch(&app, U, t.full, json!({"status": "planned"})).await;
    assert_eq!(
        (entry(&r)["status"].as_str(), entry(&r)["progress"].as_i64()),
        (Some("planned"), Some(0))
    );
    assert!(entry(&r)["rating"].is_null() && entry(&r)["started_at"].is_null());
    // неизвестные поля и статусы отвергаются
    assert_eq!(
        patch(&app, U, t.full, json!({"status": "paused"}))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        patch(&app, U, t.full, json!({"progres": 3})).await.status,
        StatusCode::BAD_REQUEST
    );
}

#[sqlx::test]
async fn every_change_is_journaled_and_notes_text_is_not(pool: PgPool) {
    let (app, t) = setup(pool).await;
    add(&app, U, json!({"title_id": t.full})).await;
    patch(&app, U, t.full, json!({"progress": 3})).await; // status + progress
    patch(
        &app,
        U,
        t.full,
        json!({"rating": 8, "note": "секретная заметка"}),
    )
    .await;
    patch(&app, U, t.full, json!({"status": "on_hold"})).await;
    delete(&app, U, t.full).await;
    assert_eq!(
        journal(&app, t.full).await,
        [
            "added", "status", "progress", "rating", "note", "status", "removed"
        ]
    );
    let leaked: i64 = sqlx::query_scalar(
        "select count(*) from diary.events where payload::text like '%секретная%'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(leaked, 0, "текст заметки не попадает в журнал");
    let payload: Value =
        sqlx::query_scalar("select payload from diary.events where kind = 'progress'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(payload, json!({"from": 0, "to": 3}));
}

// ---------- идемпотентность и параллелизм ----------

#[sqlx::test]
async fn repeating_an_operation_changes_nothing(pool: PgPool) {
    let (app, t) = setup(pool).await;
    let r1 = add(&app, U, json!({"title_id": t.full})).await;
    let r2 = add(&app, U, json!({"title_id": t.full, "status": "dropped"})).await;
    assert_eq!(
        (r1.status, r2.status),
        (StatusCode::CREATED, StatusCode::OK)
    );
    assert_eq!(r2.body["created"], false);
    assert_eq!(
        entry(&r2)["status"],
        "planned",
        "повторное создание не перезаписывает запись"
    );
    assert_eq!(journal(&app, t.full).await, ["added"]);
    assert_eq!(app.events("diary.entry_added").await, 1);
    assert_eq!(
        app.count(
            "select used from billing.usage_counters where feature_key = 'diary.max_entries'"
        )
        .await,
        1
    );

    let a = patch(&app, U, t.full, json!({"progress": 5})).await;
    let updated_a = entry(&a)["updated_at"].clone();
    let b = patch(&app, U, t.full, json!({"progress": 5})).await;
    assert_eq!(
        entry(&b)["updated_at"],
        updated_a,
        "повтор не двигает updated_at"
    );
    assert_eq!(journal(&app, t.full).await, ["added", "status", "progress"]);
    assert_eq!(app.events("diary.entry_updated").await, 1);
}

#[sqlx::test]
async fn twenty_parallel_progress_updates_leave_a_consistent_state(pool: PgPool) {
    let (app, t) = setup(pool).await;
    add(&app, U, json!({"title_id": t.full})).await;
    // 20 разных целевых значений, одно из них — последняя серия
    let targets: Vec<i64> = (1..=12).chain([3, 5, 7, 9, 2, 4, 6, 8]).collect();
    assert_eq!(targets.len(), 20);
    let results = futures_join(&app, t.full, &targets).await;
    assert!(
        results.iter().all(|r| r.status == StatusCode::OK),
        "{:?}",
        results
            .iter()
            .map(|r| (r.status, r.body.clone()))
            .collect::<Vec<_>>()
    );

    let (status, progress, finished): (String, i32, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as(
            "select status, progress, finished_at from diary.entries where title_id = $1",
        )
        .bind(t.full)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(targets.contains(&(progress as i64)));
    assert!(
        (status == "completed") == (progress == 12),
        "статус согласован с прогрессом: {status} {progress}"
    );
    assert_eq!(finished.is_some(), status == "completed");

    // цепочка журнала непрерывна: каждое «from» равно предыдущему «to» (ничего не потеряно и не перемешано)
    let chain: Vec<(i64, i64)> = sqlx::query_as::<_, (Value,)>(
        "select payload from diary.events where title_id = $1 and kind = 'progress' order by id",
    )
    .bind(t.full)
    .fetch_all(&app.pool)
    .await
    .unwrap()
    .into_iter()
    .map(|(p,)| (p["from"].as_i64().unwrap(), p["to"].as_i64().unwrap()))
    .collect();
    let mut at = 0;
    for (from, to) in &chain {
        assert_eq!(*from, at, "обрыв цепочки: {chain:?}");
        at = *to;
    }
    assert_eq!(at, progress as i64, "последний «to» = итоговое состояние");
    // завершений не больше, чем реальных переходов в completed; события согласованы с журналом
    let completions = app.events("diary.entry_completed").await;
    let to_completed: i64 = sqlx::query_scalar(
        "select count(*) from diary.events where kind = 'status' and payload->>'to' = 'completed'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(completions, to_completed);
    assert_eq!(
        app.events("diary.entry_updated").await as usize,
        chain.len()
    );
}

async fn futures_join(app: &TestApp, title: i64, targets: &[i64]) -> Vec<common::Resp> {
    let mut handles = Vec::new();
    for &p in targets {
        let app = app.clone_for_tasks();
        handles.push(tokio::spawn(async move {
            patch(&app, U, title, json!({"progress": p})).await
        }));
    }
    let mut out = Vec::new();
    for h in handles {
        out.push(h.await.unwrap());
    }
    out
}

#[sqlx::test]
async fn parallel_creates_of_one_title_make_exactly_one_entry(pool: PgPool) {
    let (app, t) = setup(pool).await;
    let mut handles = Vec::new();
    for _ in 0..10 {
        let app = app.clone_for_tasks();
        handles.push(tokio::spawn(async move {
            add(&app, U, json!({"title_id": t.full})).await
        }));
    }
    let mut created = 0;
    for h in handles {
        let r = h.await.unwrap();
        assert!(r.status.is_success(), "{:?}", r.body);
        if r.body["created"] == true {
            created += 1;
        }
    }
    assert_eq!(created, 1);
    assert_eq!(app.count("select count(*) from diary.entries").await, 1);
    assert_eq!(app.events("diary.entry_added").await, 1);
    assert_eq!(
        app.count(
            "select used from billing.usage_counters where feature_key = 'diary.max_entries'"
        )
        .await,
        1
    );
}

// ---------- лимит тарифа ----------

async fn titles(app: &TestApp, n: i64, from: i64) -> Vec<i64> {
    let mut ids = Vec::new();
    for i in 0..n {
        ids.push(
            app.seed(&Fixture::new(
                from + i,
                &format!("Lim {i}"),
                &format!("Лим {i}"),
                "released",
            ))
            .await,
        );
    }
    ids
}

async fn set_free_limit(app: &TestApp, limit: i64) {
    sqlx::query("update billing.plan_features set int_limit = $1 where plan_code = 'free' and feature_key = 'diary.max_entries'").bind(limit).execute(&app.pool).await.unwrap();
}

#[sqlx::test]
async fn free_plan_limit_pro_unlimited_override_and_deletion(pool: PgPool) {
    let (app, _) = setup(pool).await;
    set_free_limit(&app, 3).await;
    let ids = titles(&app, 12, 100).await;

    // Free: 3 записи, четвёртая — limit_exceeded
    for id in &ids[..3] {
        assert!(
            add(&app, U, json!({"title_id": id}))
                .await
                .status
                .is_success()
        );
    }
    let r = add(&app, U, json!({"title_id": ids[3]})).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::TOO_MANY_REQUESTS, "limit_exceeded"),
        "{:?}",
        r.body
    );
    assert_eq!(r.body["extra"]["limit"], 3);
    assert_eq!(r.body["extra"]["feature"], "diary.max_entries");
    // отказ откатывает всё: ни записи, ни журнала, ни события
    assert_eq!(app.count("select count(*) from diary.entries").await, 3);
    assert_eq!(app.events("diary.entry_added").await, 3);
    let none: i64 = sqlx::query_scalar("select count(*) from diary.events where title_id = $1")
        .bind(ids[3])
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(none, 0);

    // лимит виден в тарифе хаба как использованный
    let ent = app.get("/v1/me/entitlements", TOK_DIARY, U).await;
    let f = ent.body["features"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "diary.max_entries")
        .unwrap()
        .clone();
    assert_eq!(
        (
            f["used"].as_i64(),
            f["limit"].as_i64(),
            f["remaining"].as_i64()
        ),
        (Some(3), Some(3), Some(0))
    );
    let s = app.get("/v1/me/diary/summary", TOK_DIARY, U).await;
    assert_eq!(
        (
            s.body["total"].as_i64(),
            s.body["limit"].as_i64(),
            s.body["remaining"].as_i64()
        ),
        (Some(3), Some(3), Some(0))
    );

    // удаление освобождает место
    assert_eq!(delete(&app, U, ids[0]).await.status, StatusCode::NO_CONTENT);
    assert!(
        add(&app, U, json!({"title_id": ids[3]}))
            .await
            .status
            .is_success()
    );
    assert_eq!(
        add(&app, U, json!({"title_id": ids[4]})).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );

    // персональное исключение поднимает лимит
    let uid = app.user_id(U).await;
    sqlx::query("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit) values ($1, 'diary.max_entries', true, 5)").bind(uid).execute(&app.pool).await.unwrap();
    assert!(
        add(&app, U, json!({"title_id": ids[4]}))
            .await
            .status
            .is_success()
    );
    assert!(
        add(&app, U, json!({"title_id": ids[5]}))
            .await
            .status
            .is_success()
    );
    assert_eq!(
        add(&app, U, json!({"title_id": ids[6]})).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );

    // Pro: без ограничений (значение берётся из данных тарифа)
    let u2 = U + 1;
    app.user_id(u2).await;
    assert_eq!(app.grant_pro(u2, 30).await.status, StatusCode::OK);
    for id in &ids[..8] {
        assert!(
            add(&app, u2, json!({"title_id": id}))
                .await
                .status
                .is_success(),
            "Pro не ограничен"
        );
    }
    // счётчик всегда равен числу записей
    for u in [U, u2] {
        let uid = app.user_id(u).await;
        let used: i64 = sqlx::query_scalar("select coalesce((select used from billing.usage_counters where user_id = $1 and feature_key = 'diary.max_entries'), 0)").bind(uid).fetch_one(&app.pool).await.unwrap();
        let n: i64 = sqlx::query_scalar("select count(*) from diary.entries where user_id = $1")
            .bind(uid)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(used, n, "счётчик лимита расходится с данными у {u}");
    }
}

#[sqlx::test]
async fn parallel_creates_never_exceed_the_limit(pool: PgPool) {
    let (app, _) = setup(pool).await;
    set_free_limit(&app, 5).await;
    let ids = titles(&app, 20, 200).await;
    let mut handles = Vec::new();
    for id in ids {
        let app = app.clone_for_tasks();
        handles.push(tokio::spawn(async move {
            add(&app, U, json!({"title_id": id})).await
        }));
    }
    let (mut ok, mut limited) = (0, 0);
    for h in handles {
        match h.await.unwrap().status {
            StatusCode::CREATED => ok += 1,
            StatusCode::TOO_MANY_REQUESTS => limited += 1,
            other => panic!("неожиданный статус {other}"),
        }
    }
    assert_eq!((ok, limited), (5, 15));
    assert_eq!(app.count("select count(*) from diary.entries").await, 5);
}

// ---------- 18+ и скрытые ----------

#[sqlx::test]
async fn adult_hidden_and_unverified_titles_cannot_enter_the_diary(pool: PgPool) {
    let (app, t) = setup(pool.clone()).await;
    let rx = app
        .seed(&Fixture::new(70, "Rx", "Рх", "released").rating("rx"))
        .await;
    let genre = app
        .seed(&Fixture::new(71, "G", "Жанр", "released").genre(12, "Hentai", "Хентай"))
        .await;
    let hidden = app
        .seed(&Fixture::new(72, "H", "Скрытый", "released"))
        .await;
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(hidden)
        .execute(&pool)
        .await
        .unwrap();
    let raw: i64 = sqlx::query_scalar("insert into catalog.titles (shikimori_id, name_orig, release_status) values (73, 'Raw', 'released') returning id").fetch_one(&pool).await.unwrap();
    for id in [rx, genre, hidden, raw, 999_999] {
        let r = add(&app, U, json!({"title_id": id})).await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::NOT_FOUND, "not_found"),
            "{id}"
        );
    }
    assert_eq!(app.count("select count(*) from diary.entries").await, 0);
    assert_eq!(app.count("select coalesce(sum(used), 0)::bigint from billing.usage_counters where feature_key = 'diary.max_entries'").await, 0);

    // тайтл стал 18+ после добавления: исчезает из списков, сводки, карточки и правок
    add(&app, U, json!({"title_id": t.full})).await;
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(t.full)
        .execute(&pool)
        .await
        .unwrap();
    let list = app.get("/v1/me/diary/entries", TOK_DIARY, U).await;
    assert_eq!(list.body["items"].as_array().unwrap().len(), 0);
    assert_eq!(
        app.get("/v1/me/diary/summary", TOK_DIARY, U).await.body["total"],
        0
    );
    assert_eq!(
        app.get(&format!("/v1/me/diary/entries/{}", t.full), TOK_DIARY, U)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        patch(&app, U, t.full, json!({"progress": 1})).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(&format!("/v1/catalog/titles/{}", t.full), TOK_DIARY, U)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // а убрать запись можно: освобождается место
    assert_eq!(delete(&app, U, t.full).await.status, StatusCode::NO_CONTENT);
}

// ---------- события ----------

#[sqlx::test]
async fn events_have_the_documented_shape_and_reach_the_diary_stream(pool: PgPool) {
    let (app, t) = setup(pool).await;
    add(&app, U, json!({"title_id": t.movie})).await;
    patch(&app, U, t.movie, json!({"progress": 1, "rating": 9})).await; // завершение + оценка
    delete(&app, U, t.movie).await;

    let rows: Vec<(String, Value)> = sqlx::query_as(
        "select topic, payload from hub.outbox where topic like 'diary.%' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let topics: Vec<&str> = rows.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(
        topics,
        [
            "diary.entry_added",
            "diary.entry_updated",
            "diary.entry_completed",
            "diary.entry_removed"
        ]
    );
    let updated = &rows[1].1;
    assert_eq!(updated["v"], 1);
    assert!(updated["user_id"].as_i64().is_some());
    let d = &updated["data"];
    assert_eq!(
        (
            d["title_id"].as_i64(),
            d["status"].as_str(),
            d["progress"].as_i64(),
            d["rating"].as_i64()
        ),
        (Some(t.movie), Some("completed"), Some(1), Some(9))
    );
    assert_eq!(d["changes"]["progress"], json!({"from": 0, "to": 1}));
    assert_eq!(
        d["changes"]["status"],
        json!({"from": "planned", "to": "completed"})
    );
    assert!(d["entry_id"].as_i64().is_some());
    assert!(rows[2].1["data"]["finished_at"].is_string());

    // воркер кладёт их в отдельный стрим домена diary
    let mut redis = app.redis.clone();
    let n = outbox::publish_batch(&app.pool, &mut redis, &app.stream_prefix, 100, 1000)
        .await
        .unwrap();
    assert!(n >= 4);
    let len: i64 = redis::cmd("XLEN")
        .arg(format!("{}.diary", app.stream_prefix))
        .query_async(&mut redis)
        .await
        .unwrap();
    assert_eq!(len, 4);
}

#[sqlx::test]
async fn a_failed_operation_leaves_no_events_or_journal(pool: PgPool) {
    let (app, t) = setup(pool).await;
    add(&app, U, json!({"title_id": t.full})).await;
    let (events, journal_rows) = (
        app.events("diary.entry_updated").await,
        journal(&app, t.full).await.len(),
    );
    // отказ на правиле (прогресс выше потолка вместе с валидной оценкой) не пишет ничего
    let r = patch(
        &app,
        U,
        t.full,
        json!({"progress": 99, "rating": 5, "note": "x"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(app.events("diary.entry_updated").await, events);
    assert_eq!(journal(&app, t.full).await.len(), journal_rows);
    let e = app
        .get(&format!("/v1/me/diary/entries/{}", t.full), TOK_DIARY, U)
        .await;
    assert_eq!(
        (e.body["progress"].as_i64(), e.body["note"].is_null()),
        (Some(0), true)
    );
}

// ---------- списки ----------

#[sqlx::test]
async fn list_filters_sorts_and_paginates_with_a_cursor(pool: PgPool) {
    let (app, _) = setup(pool).await;
    let ids = titles(&app, 25, 300).await;
    for (i, id) in ids.iter().enumerate() {
        let status = ["planned", "watching", "completed", "on_hold", "dropped"][i % 5];
        add(&app, U, json!({"title_id": id, "status": status})).await;
    }
    // чужие записи не видны
    add(&app, U + 1, json!({"title_id": ids[0]})).await;

    let s = app.get("/v1/me/diary/summary", TOK_DIARY, U).await;
    assert_eq!(
        s.body["counts"],
        json!({"planned": 5, "watching": 5, "completed": 5, "on_hold": 5, "dropped": 5})
    );
    assert_eq!(s.body["total"], 25);

    for sort in ["recent", "name"] {
        let mut seen: Vec<String> = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut path = format!("/v1/me/diary/entries?sort={sort}&limit=8");
            if let Some(c) = &cursor {
                path.push_str(&format!("&cursor={c}"));
            }
            let r = app.get(&path, TOK_DIARY, U).await;
            assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
            seen.extend(
                r.body["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| e["title"]["name"].as_str().unwrap().to_string()),
            );
            match r.body["next_cursor"].as_str() {
                Some(c) => cursor = Some(c.to_string()),
                None => break,
            }
        }
        assert_eq!(seen.len(), 25, "{sort}: {seen:?}");
        let mut uniq = seen.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), 25, "{sort}: страницы не пересекаются");
        if sort == "name" {
            let mut sorted = seen.clone();
            sorted.sort_by_key(|n| n.to_lowercase());
            assert_eq!(seen, sorted, "порядок по названию");
        }
    }

    // фильтр по статусу
    let r = app
        .get(
            "/v1/me/diary/entries?status=completed&limit=50",
            TOK_DIARY,
            U,
        )
        .await;
    assert_eq!(r.body["items"].as_array().unwrap().len(), 5);
    assert!(r.body["next_cursor"].is_null());
    // валидация
    for bad in [
        "status=nope",
        "sort=random",
        "limit=0",
        "limit=51",
        "cursor=!!!",
    ] {
        let r = app
            .get(&format!("/v1/me/diary/entries?{bad}"), TOK_DIARY, U)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
    }
}

#[sqlx::test]
async fn recent_pagination_is_stable_with_equal_timestamps(pool: PgPool) {
    let (app, _) = setup(pool).await;
    let ids = titles(&app, 12, 400).await;
    for id in &ids {
        add(&app, U, json!({"title_id": id})).await;
    }
    // одинаковый updated_at у всех записей (триггер на время отключаем)
    sqlx::query("alter table diary.entries disable trigger entries_touch")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update diary.entries set updated_at = timestamptz '2026-01-01 10:00:00+00'")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("alter table diary.entries enable trigger entries_touch")
        .execute(&app.pool)
        .await
        .unwrap();
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut path = "/v1/me/diary/entries?limit=5".to_string();
        if let Some(c) = &cursor {
            path.push_str(&format!("&cursor={c}"));
        }
        let r = app.get(&path, TOK_DIARY, U).await;
        seen.extend(
            r.body["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["title"]["id"].as_i64().unwrap()),
        );
        match r.body["next_cursor"].as_str() {
            Some(c) => cursor = Some(c.to_string()),
            None => break,
        }
    }
    let mut uniq = seen.clone();
    uniq.sort();
    uniq.dedup();
    assert_eq!((seen.len(), uniq.len()), (12, 12), "{seen:?}");
}
