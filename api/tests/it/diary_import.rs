//! M4: импорт из Shikimori. Маппинг статусов, без перезаписи, 18+, остановка на лимите, закрытый профиль, сбои сети,
//! возобновление после падения воркера без дублей. Shikimori замокан.
use crate::common;

use std::time::Duration;

use anime_api::jobs::import::{self, ImportConfig};
use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki, RateFixture},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const U: i64 = 9501;

fn cfg() -> ImportConfig {
    ImportConfig {
        batch: 3,
        lease_secs: 60.0,
        retry_delay_secs: 0.0,
        max_failures: 3,
    }
}

fn released(id: i64, eps: i64) -> Fixture {
    Fixture::new(
        id,
        &format!("Title {id}"),
        &format!("Тайтл {id}"),
        "released",
    )
    .episodes(eps, eps)
}

async fn pro(app: &TestApp, user: i64) {
    app.user_id(user).await;
    assert_eq!(app.grant_pro(user, 30).await.status, StatusCode::OK);
}

async fn start(app: &TestApp, user: i64, nick: &str) -> common::Resp {
    app.post(
        "/v1/me/diary/imports",
        TOK_DIARY,
        user,
        json!({"source": "shikimori", "username": nick}),
    )
    .await
}

async fn job(app: &TestApp, user: i64, id: &str) -> Value {
    let r = app
        .get(&format!("/v1/me/diary/imports/{id}"), TOK_DIARY, user)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

/// Прогоняет воркер, пока есть работа (но не бесконечно).
async fn drain(app: &TestApp, cfg: &ImportConfig) {
    for _ in 0..30 {
        if import::run_pending(&app.pool, &app.providers, cfg)
            .await
            .unwrap()
            == 0
        {
            // 0 — нечего брать или задача остановлена: проверим, не осталось ли активных
            let active: i64 = sqlx::query_scalar("select count(*) from diary.import_jobs where status in ('queued','running') and (locked_until is null or locked_until < now())").fetch_one(&app.pool).await.unwrap();
            if active == 0 {
                return;
            }
        }
    }
}

fn counts(j: &Value) -> [i64; 8] {
    [
        "total",
        "processed",
        "added",
        "skipped",
        "skipped_adult",
        "not_found",
        "over_limit",
    ]
    .map(|k| j[k].as_i64().unwrap())
    .iter()
    .copied()
    .chain([0])
    .collect::<Vec<_>>()
    .try_into()
    .unwrap()
}

// ---------- API ----------

#[sqlx::test]
async fn import_depends_on_the_plan_one_job_at_a_time_and_validates_input(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    mock.add_user("morr", 1, vec![RateFixture::new(1, "planned", 0, 0)], false);
    mock.add(released(1, 12));

    // тариф без импорта (сейчас он открыт всем, но это настройка)
    app.user_id(U).await;
    sqlx::query("update billing.plan_features set enabled = false where plan_code = 'free' and feature_key = 'diary.import'")
        .execute(&app.pool)
        .await
        .unwrap();
    let r = start(&app, U, "morr").await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "feature_disabled"),
        "{:?}",
        r.body
    );
    assert_eq!(r.body["extra"]["feature"], "diary.import");

    pro(&app, U).await;
    let r = start(&app, U, "morr").await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "ответ сразу: {:?}", r.body);
    assert_eq!(r.body["status"], "queued");
    assert_eq!(r.body["source"], "shikimori");
    let id = r.body["id"].as_str().unwrap().to_string();
    assert_eq!(
        mock.requests().len(),
        0,
        "создание задачи не ходит в Shikimori"
    );

    // вторая активная — конфликт
    let r = start(&app, U, "morr").await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "conflict"));
    // читать можно свою задачу и активную; чужую — нет
    assert_eq!(job(&app, U, &id).await["id"], id.as_str());
    let active = app.get("/v1/me/diary/imports/active", TOK_DIARY, U).await;
    assert_eq!(active.body["job"]["id"], id.as_str());
    assert!(
        app.get("/v1/me/diary/imports/active", TOK_DIARY, U + 1)
            .await
            .body["job"]
            .is_null()
    );
    pro(&app, U + 1).await;
    assert_eq!(
        app.get(&format!("/v1/me/diary/imports/{id}"), TOK_DIARY, U + 1)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get("/v1/me/diary/imports/not-a-uuid", TOK_DIARY, U)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );

    // валидация
    for body in [
        json!({"source": "mal", "username": "x"}),
        json!({"source": "shikimori", "username": ""}),
        json!({"source": "shikimori", "username": "a/b"}),
        json!({"source": "shikimori"}),
        json!({"source": "shikimori", "username": "x", "extra": 1}),
    ] {
        let r = app
            .post("/v1/me/diary/imports", TOK_DIARY, U + 1, body.clone())
            .await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::BAD_REQUEST, "invalid_payload"),
            "{body}"
        );
    }

    // после завершения можно запустить новую
    drain(&app, &cfg()).await;
    assert_eq!(job(&app, U, &id).await["status"], "done");
    assert_eq!(start(&app, U, "morr").await.status, StatusCode::ACCEPTED);
}

#[sqlx::test]
async fn one_active_job_per_user_is_enforced_by_the_database_too(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    pro(&app, U).await;
    let uid = app.user_id(U).await;
    sqlx::query("insert into diary.import_jobs (user_id, source, external_username) values ($1, 'shikimori', 'a')").bind(uid).execute(&pool).await.unwrap();
    let second = sqlx::query("insert into diary.import_jobs (user_id, source, external_username, status) values ($1, 'shikimori', 'b', 'running')").bind(uid).execute(&pool).await;
    assert!(
        second.is_err(),
        "частичный уникальный индекс обязан не пускать вторую активную задачу"
    );
    sqlx::query("update diary.import_jobs set status = 'done'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("insert into diary.import_jobs (user_id, source, external_username) values ($1, 'shikimori', 'c')").bind(uid).execute(&pool).await.unwrap();
}

// ---------- импорт ----------

/// Список из десяти записей: все статусы, 18+, призрак, пересмотр, лишние серии, оценка у «в планах», уже имеющаяся запись.
async fn big_list(mock: &MockShiki) {
    for id in [1, 2, 3, 4, 5, 6, 8, 9, 10] {
        mock.add(released(id, 12));
    }
    mock.add(released(7, 12).rating("rx")); // 18+
    mock.add_user(
        "morr",
        77,
        vec![
            RateFixture::new(1, "planned", 0, 0),
            RateFixture::new(2, "watching", 7, 5).note("отлично"),
            RateFixture::new(3, "completed", 9, 12),
            RateFixture::new(4, "rewatching", 0, 3),
            RateFixture::new(5, "on_hold", 6, 4),
            RateFixture::new(6, "dropped", 2, 2),
            RateFixture::new(7, "completed", 8, 12),
            RateFixture::new(8, "completed", 10, 99), // серий больше, чем есть
            RateFixture::new(9, "planned", 8, 3),     // оценка и серии у «в планах»
            RateFixture::new(404, "completed", 5, 12), // нет ни в каталоге, ни на Shikimori
            RateFixture::new(10, "planned", 0, 0),
        ],
        false,
    );
}

#[sqlx::test]
async fn import_maps_statuses_skips_adult_never_overwrites_and_counts_honestly(pool: PgPool) {
    let mock = MockShiki::start().await;
    big_list(&mock).await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    pro(&app, U).await;
    // тайтл 10 уже в каталоге (детали не понадобятся), и пользователь уже добавил его сам
    let t10 = app.seed(&released(10, 12)).await;
    let own = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            U,
            json!({"title_id": t10, "status": "watching", "progress": 2}),
        )
        .await;
    assert_eq!(own.status, StatusCode::CREATED);

    let id = start(&app, U, "morr").await.body["id"]
        .as_str()
        .unwrap()
        .to_string();
    drain(&app, &cfg()).await;
    let j = job(&app, U, &id).await;

    assert_eq!(j["status"], "done", "{j}");
    // 11 записей: добавлено 8 (1,2,3,4,5,6,8,9), уже было 1 (10), 18+ 1 (7), не найдено 1 (404)
    assert_eq!(j["total"], 11);
    assert_eq!(j["processed"], 11);
    assert_eq!(j["added"], 8);
    assert_eq!(j["skipped"], 1);
    assert_eq!(j["skipped_adult"], 1);
    assert_eq!(j["not_found"], 1);
    assert_eq!(j["over_limit"], 0);
    assert!(j["error"].is_null() && !j["finished_at"].is_null());

    // существующая запись не перезаписана
    let e = app
        .get(&format!("/v1/me/diary/entries/{t10}"), TOK_DIARY, U)
        .await;
    assert_eq!(
        (e.body["status"].as_str(), e.body["progress"].as_i64()),
        (Some("watching"), Some(2))
    );

    // что именно записано (статус, серии, оценка, заметка)
    type Row = (i64, String, i32, Option<i16>, Option<String>);
    let rows: Vec<Row> = sqlx::query_as(
        "select t.shikimori_id, e.status, e.progress, e.rating, e.note from diary.entries e
         join catalog.titles t on t.id = e.title_id where e.user_id = (select user_id from diary.import_jobs limit 1) order by 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    type Want<'a> = (i64, &'a str, i32, Option<i16>, Option<&'a str>);
    let want: Vec<Want> = vec![
        (1, "planned", 0, None, None),
        (2, "watching", 5, Some(7), Some("отлично")),
        (3, "completed", 12, Some(9), None),
        (4, "watching", 3, None, None), // пересматриваю → смотрю
        (5, "on_hold", 4, Some(6), None),
        (6, "dropped", 2, Some(2), None),
        (8, "completed", 12, Some(10), None), // 99 серий прижато к 12
        (9, "planned", 0, None, None),        // у «в планах» нет ни серий, ни оценки
        (10, "watching", 2, None, None),
    ];
    let got: Vec<_> = rows
        .iter()
        .map(|(a, b, c, d, e)| (*a, b.as_str(), *c, *d, e.as_deref()))
        .collect();
    assert_eq!(got, want);
    // 18+ в дневнике нет ни в каком виде, даже в каталоге он не стал видимым
    assert_eq!(app.count("select count(*) from diary.entries e join catalog.titles t on t.id = e.title_id where t.shikimori_id = 7").await, 0);

    // даты у завершённых и счётчик лимита согласованы с данными
    assert_eq!(app.count("select count(*) from diary.entries where status = 'completed' and finished_at is not null and started_at is not null").await, 2);
    let uid = app.user_id(U).await;
    let used: i64 = sqlx::query_scalar("select used from billing.usage_counters where user_id = $1 and feature_key = 'diary.max_entries'").bind(uid).fetch_one(&pool).await.unwrap();
    assert_eq!(used, 9, "8 импортированных + 1 своя");

    // события: добавление на каждую запись, завершений нет
    assert_eq!(app.events("diary.entry_added").await, 9);
    assert_eq!(app.events("diary.entry_completed").await, 0);
    let src: i64 = sqlx::query_scalar("select count(*) from hub.outbox where topic = 'diary.entry_added' and payload->'data'->>'source' = 'import'").fetch_one(&pool).await.unwrap();
    assert_eq!(src, 8);
    let imported: i64 = sqlx::query_scalar("select count(*) from diary.events where kind = 'added' and (payload->>'imported')::boolean").fetch_one(&pool).await.unwrap();
    assert_eq!(
        imported, 8,
        "в журнале импортированные записи помечены (в статистике «за год» они не считаются)"
    );

    // Shikimori: User-Agent во всех запросах, детали только для неизвестных тайтлов
    for req in mock.requests() {
        assert!(
            req.user_agent
                .as_deref()
                .is_some_and(|u| u.starts_with("anime-hub-diary/"))
        );
    }
    // Недостающие тайтлы подгружаются пачками по `ids`: по запросу GraphQL на пачку, а не по запросу на тайтл.
    let mut requested: Vec<i64> = mock
        .requests()
        .iter()
        .filter(|r| r.path == "/api/graphql")
        .flat_map(|r| {
            r.query
                .get("ids")
                .cloned()
                .unwrap_or_default()
                .split(',')
                .filter_map(|i| i.parse().ok())
                .collect::<Vec<i64>>()
        })
        .collect();
    requested.sort();
    assert_eq!(
        requested,
        [1, 2, 3, 4, 5, 6, 8, 9, 404],
        "тайтл 10 уже в каталоге, 18+ (7) отсеян по censored-проходу"
    );
    assert_eq!(
        mock.count("/api/graphql"),
        4,
        "пачки по 3 тайтла (batch = 3)"
    );
}

#[sqlx::test]
async fn importing_the_same_list_again_adds_nothing(pool: PgPool) {
    let mock = MockShiki::start().await;
    big_list(&mock).await;
    let app = TestApp::with_shiki(pool, &mock).await;
    pro(&app, U).await;
    start(&app, U, "morr").await;
    drain(&app, &cfg()).await;
    let before = app.count("select count(*) from diary.entries").await;
    let id = start(&app, U, "morr").await.body["id"]
        .as_str()
        .unwrap()
        .to_string();
    drain(&app, &cfg()).await;
    let j = job(&app, U, &id).await;
    assert_eq!(
        (j["added"].as_i64(), j["skipped"].as_i64()),
        (Some(0), Some(9)),
        "{j}"
    );
    assert_eq!(
        app.count("select count(*) from diary.entries").await,
        before
    );
}

#[sqlx::test]
async fn import_stops_at_the_tariff_limit_and_reports_the_rest(pool: PgPool) {
    let mock = MockShiki::start().await;
    for id in 1..=10 {
        mock.add(released(id, 12));
    }
    mock.add_user(
        "morr",
        77,
        (1..=10)
            .map(|id| RateFixture::new(id, "completed", 8, 12))
            .collect(),
        false,
    );
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    pro(&app, U).await;
    let uid = app.user_id(U).await;
    // потолок записей 4: остальные не поместятся
    sqlx::query("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit) values ($1, 'diary.max_entries', true, 4)").bind(uid).execute(&pool).await.unwrap();

    let id = start(&app, U, "morr").await.body["id"]
        .as_str()
        .unwrap()
        .to_string();
    drain(&app, &cfg()).await;
    let j = job(&app, U, &id).await;
    assert_eq!(j["status"], "done", "{j}");
    assert_eq!(
        (
            j["total"].as_i64(),
            j["added"].as_i64(),
            j["over_limit"].as_i64(),
            j["processed"].as_i64()
        ),
        (Some(10), Some(4), Some(6), Some(10)),
        "{j}"
    );
    assert_eq!(app.count("select count(*) from diary.entries").await, 4);
    // за лимитом деталей не качали: остановились на лимите (две пачки по 3 → 6 деталей, а не 10)
    assert!(
        mock.count("/api/animes/") <= 6,
        "после остановки на лимите новых деталей не запрашиваем: {}",
        mock.count("/api/animes/")
    );
    // счётчик не вышел за лимит, лимит виден в сводке
    let s = app.get("/v1/me/diary/summary", TOK_DIARY, U).await;
    assert_eq!(
        (
            s.body["total"].as_i64(),
            s.body["limit"].as_i64(),
            s.body["remaining"].as_i64()
        ),
        (Some(4), Some(4), Some(0))
    );
}

#[sqlx::test]
async fn closed_missing_and_empty_profiles_give_clear_errors(pool: PgPool) {
    let mock = MockShiki::start().await;
    mock.add(released(1, 12));
    mock.add_user(
        "closed",
        5,
        vec![RateFixture::new(1, "planned", 0, 0)],
        true,
    );
    mock.add_user("empty", 6, vec![], false);
    let app = TestApp::with_shiki(pool, &mock).await;
    pro(&app, U).await;
    for (nick, code) in [
        ("closed", "profile_private"),
        ("nobody_here", "profile_not_found"),
        ("empty", "empty_list"),
    ] {
        let id = start(&app, U, nick).await.body["id"]
            .as_str()
            .unwrap()
            .to_string();
        drain(&app, &cfg()).await;
        let j = job(&app, U, &id).await;
        assert_eq!(
            (j["status"].as_str(), j["error"].as_str()),
            (Some("failed"), Some(code)),
            "{nick}: {j}"
        );
        assert!(!j["finished_at"].is_null());
    }
    assert_eq!(app.count("select count(*) from diary.entries").await, 0);
}

#[sqlx::test]
async fn shikimori_outage_pauses_the_job_and_it_resumes_when_it_is_back(pool: PgPool) {
    let mock = MockShiki::start().await;
    big_list(&mock).await;
    let app = TestApp::with_shiki(pool, &mock).await;
    pro(&app, U).await;
    let id = start(&app, U, "morr").await.body["id"]
        .as_str()
        .unwrap()
        .to_string();

    // единичный сбой фоновый запрос переживает повтором; стойкая недоступность (попытка и два повтора) ставит задачу на паузу
    mock.fail_next(3, 500, None);
    import::run_pending(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    let j = job(&app, U, &id).await;
    assert_eq!(
        j["status"], "running",
        "сбой сети не проваливает задачу сразу: {j}"
    );
    assert_eq!(
        app.count("select attempts::bigint from diary.import_jobs")
            .await,
        1
    );

    drain(&app, &cfg()).await;
    let j = job(&app, U, &id).await;
    assert_eq!(
        (
            j["status"].as_str(),
            j["processed"].as_i64(),
            j["total"].as_i64()
        ),
        (Some("done"), Some(11), Some(11)),
        "{j}"
    );
    assert_eq!(
        app.count("select attempts::bigint from diary.import_jobs")
            .await,
        0,
        "успех сбрасывает счётчик сбоев"
    );

    // долгая недоступность в конце концов проваливает задачу
    mock.add_user("down", 9, vec![RateFixture::new(1, "planned", 0, 0)], false);
    let id2 = start(&app, U, "down").await.body["id"]
        .as_str()
        .unwrap()
        .to_string();
    mock.fail_next(100, 500, None);
    for _ in 0..4 {
        import::run_pending(&app.pool, &app.providers, &cfg())
            .await
            .unwrap();
    }
    let j = job(&app, U, &id2).await;
    assert_eq!(
        (j["status"].as_str(), j["error"].as_str()),
        (Some("failed"), Some("shikimori_unavailable")),
        "{j}"
    );
}

#[sqlx::test]
async fn a_worker_crash_mid_import_resumes_without_duplicates_or_lost_progress(pool: PgPool) {
    let mock = MockShiki::start().await;
    for id in 1..=12 {
        mock.add(released(id, 12));
    }
    mock.add_user(
        "morr",
        77,
        (1..=12)
            .map(|id| RateFixture::new(id, "watching", 7, 3))
            .collect(),
        false,
    );
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    pro(&app, U).await;
    let id = start(&app, U, "morr").await.body["id"]
        .as_str()
        .unwrap()
        .to_string();

    // воркер «падает» посреди работы: ждём, пока зафиксируется хотя бы одна пачка, и обрываем задачу
    mock.set_delay(Some(Duration::from_millis(120)));
    let worker = app.clone_for_tasks();
    let handle =
        tokio::spawn(
            async move { import::run_pending(&worker.pool, &worker.providers, &cfg()).await },
        );
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let processed: i32 = sqlx::query_scalar("select processed from diary.import_jobs")
            .fetch_one(&pool)
            .await
            .unwrap();
        if processed >= 3 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "пачка так и не зафиксировалась"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    handle.abort();
    let _ = handle.await;
    let mid = job(&app, U, &id).await;
    assert_eq!(mid["status"], "running");
    let (processed, added) = (
        mid["processed"].as_i64().unwrap(),
        mid["added"].as_i64().unwrap(),
    );
    assert!(
        processed > 0 && processed < 12,
        "зафиксирована часть пачек: {mid}"
    );
    assert_eq!(
        app.count("select count(*) from diary.entries").await,
        added,
        "записи и счётчики зафиксированы вместе"
    );

    // пока аренда не истекла, другой воркер задачу не трогает
    mock.set_delay(None);
    assert_eq!(
        import::run_pending(&app.pool, &app.providers, &cfg())
            .await
            .unwrap(),
        0
    );
    // аренда истекла → задачу подхватывает другой воркер и доделывает остаток
    sqlx::query("update diary.import_jobs set locked_until = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    drain(&app, &cfg()).await;

    let j = job(&app, U, &id).await;
    assert_eq!(
        (
            j["status"].as_str(),
            j["total"].as_i64(),
            j["processed"].as_i64(),
            j["added"].as_i64()
        ),
        (Some("done"), Some(12), Some(12), Some(12)),
        "{j}"
    );
    assert_eq!(
        app.count("select count(*) from diary.entries").await,
        12,
        "без дублей"
    );
    assert_eq!(
        app.count("select count(distinct title_id) from diary.entries")
            .await,
        12
    );
    assert_eq!(
        app.events("diary.entry_added").await,
        12,
        "по событию на запись, без повторов"
    );
    assert_eq!(
        app.count("select count(*) from diary.events where kind = 'added'")
            .await,
        12
    );
    // список пользователя скачан один раз (два прохода: весь и censored), а не заново после падения
    assert_eq!(mock.count("/api/users/77/anime_rates"), 2);
    // счётчик лимита равен числу записей
    let uid = app.user_id(U).await;
    let used: i64 = sqlx::query_scalar("select used from billing.usage_counters where user_id = $1 and feature_key = 'diary.max_entries'").bind(uid).fetch_one(&pool).await.unwrap();
    assert_eq!(used, 12);
}

#[sqlx::test]
async fn two_workers_never_process_one_job_at_the_same_time(pool: PgPool) {
    let mock = MockShiki::start().await;
    for id in 1..=9 {
        mock.add(released(id, 12));
    }
    mock.add_user(
        "morr",
        77,
        (1..=9)
            .map(|id| RateFixture::new(id, "planned", 0, 0))
            .collect(),
        false,
    );
    let app = TestApp::with_shiki(pool, &mock).await;
    pro(&app, U).await;
    start(&app, U, "morr").await;
    mock.set_delay(Some(Duration::from_millis(60)));
    let (a, b) = (app.clone_for_tasks(), app.clone_for_tasks());
    let w1 = tokio::spawn(async move {
        import::run_pending(&a.pool, &a.providers, &cfg())
            .await
            .unwrap()
    });
    tokio::time::sleep(Duration::from_millis(40)).await;
    let w2 = tokio::spawn(async move {
        import::run_pending(&b.pool, &b.providers, &cfg())
            .await
            .unwrap()
    });
    let (n1, n2) = (w1.await.unwrap(), w2.await.unwrap());
    assert_eq!(n1 + n2, 9, "каждая строка обработана ровно один раз");
    assert_eq!(n2, 0, "второй воркер при живой аренде задачу не берёт");
    assert_eq!(app.count("select count(*) from diary.entries").await, 9);
}

#[test]
fn counts_helper_is_exercised() {
    let j = json!({"total": 1, "processed": 1, "added": 1, "skipped": 0, "skipped_adult": 0, "not_found": 0, "over_limit": 0});
    assert_eq!(counts(&j)[0], 1);
}
