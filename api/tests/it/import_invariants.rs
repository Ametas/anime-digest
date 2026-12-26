//! Инварианты импорта списков: что должно оставаться верным, каким бы ни был каталог до импорта, список пользователя и сбои по дороге.
//! Формат ответов — по документации Shikimori (`/api/doc/1.0/users/anime_rates`) и живым ответам от 25.12.2026; после каждого сценария
//! [`check`] сверяет счётчики, лимит и сами записи. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common::{
    TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki, RateFixture},
};
use anime_api::{
    jobs::import::{self, ImportConfig},
    services::{
        catalog::ingest,
        providers::{CrossId, NameEntry, NameKind, ReleaseStatus, SourceTitle},
    },
};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

const U: i64 = 9601;
const START: &str = "/v1/me/diary/imports";

fn show(id: i64) -> Fixture {
    let (name, russian) = (format!("Title {id}"), format!("Тайтл {id}"));
    Fixture::new(id, &name, &russian, "released").episodes(12, 12)
}

fn list(ids: impl IntoIterator<Item = i64>, status: &str) -> Vec<RateFixture> {
    ids.into_iter()
        .map(|id| RateFixture::new(id, status, 7, 3))
        .collect()
}

async fn setup(pool: PgPool, rates: Vec<RateFixture>) -> (TestApp, MockShiki) {
    let mock = MockShiki::start().await;
    mock.add_user("me", 77, rates, false);
    let app = TestApp::with_vars(
        pool,
        &[
            ("SHIKIMORI_BASE_URL", mock.url.as_str()),
            ("SHIKIMORI_RPS", "5"),
            ("CATALOG_PROVIDERS", "shikimori,kitsu,anilibria"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
        ],
    )
    .await;
    app.user_id(U).await;
    (app, mock)
}

/// Сколько записей помещается на тарифе пользователя.
async fn room(app: &TestApp, limit: i32) {
    let user = app.user_id(U).await;
    sqlx::query("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit) values ($1, 'diary.max_entries', true, $2)
                 on conflict (user_id, feature_key) do update set int_limit = $2")
        .bind(user)
        .bind(limit)
        .execute(&app.pool)
        .await
        .unwrap();
}

/// Прогоняет воркер, пока задача не закончится, и возвращает её.
async fn run(app: &TestApp) -> Value {
    let body = json!({"source": "shikimori", "username": "me"});
    let r = app.post(START, TOK_DIARY, U, body).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    finish(app, r.body["id"].as_str().unwrap()).await
}

async fn finish(app: &TestApp, id: &str) -> Value {
    let cfg = ImportConfig {
        batch: 3,
        lease_secs: 60.0,
        retry_delay_secs: 0.0,
        max_failures: 3,
    };
    for _ in 0..50 {
        import::run_pending(&app.pool, &app.providers, &cfg)
            .await
            .unwrap();
        let r = app.get(&format!("{START}/{id}"), TOK_DIARY, U).await;
        if r.body["status"] == "done" || r.body["status"] == "failed" {
            check(app, &r.body).await;
            return r.body;
        }
    }
    panic!("импорт так и не закончился");
}

/// То, что верно после любого импорта.
async fn check(app: &TestApp, job: &Value) {
    let n = |k: &str| job[k].as_i64().unwrap();
    let parts = [
        "added",
        "skipped",
        "skipped_adult",
        "not_found",
        "over_limit",
    ]
    .map(n);
    assert_eq!(
        n("processed"),
        parts.iter().sum::<i64>(),
        "каждая строка посчитана один раз: {job}"
    );
    if job["status"] == "done" {
        assert_eq!(n("processed"), n("total"), "обработано всё: {job}");
    }
    for (what, sql) in [
        (
            "занятое место равно числу записей",
            "select count(*) from (select user_id from diary.entries group by user_id) u
             where (select coalesce(sum(used), 0) from billing.usage_counters c where c.user_id = u.user_id and c.feature_key like 'diary.max_%')
                   <> (select count(*) from diary.entries e where e.user_id = u.user_id)",
        ),
        (
            "записей о 18+, скрытых и непроверенных тайтлах нет",
            "select count(*) from diary.entries e join catalog.titles t on t.id = e.title_id where t.is_adult or t.is_hidden or t.synced_at is null",
        ),
        (
            "просмотрено не больше, чем есть",
            "select count(*) from diary.entries e join catalog.titles t on t.id = e.title_id where e.progress > t.episodes_total",
        ),
        (
            "у «в планах» нет ни серий, ни оценки",
            "select count(*) from diary.entries where status = 'planned' and (progress > 0 or rating is not null)",
        ),
        (
            "на запись ровно одно событие и одна строка журнала",
            "select count(*) from diary.entries e
             where 1 <> (select count(*) from diary.events v where v.user_id = e.user_id and v.title_id = e.title_id and v.kind = 'added')
                or 1 <> (select count(*) from hub.outbox o where o.topic = 'diary.entry_added' and (o.payload->'data'->>'entry_id')::bigint = e.id)",
        ),
        (
            "у одного номера источника один тайтл",
            "select count(*) from (select 1 from catalog.title_external_ids group by provider, media_type, external_id having count(*) > 1) d",
        ),
    ] {
        assert_eq!(app.count(sql).await, 0, "{what}: {job}");
    }
}

/// Записи дневника: номер Shikimori, статус, серии.
async fn diary(app: &TestApp) -> Vec<(i64, String, i32)> {
    sqlx::query_as(
        "select t.shikimori_id, e.status, e.progress from diary.entries e join catalog.titles t on t.id = e.title_id order by 1",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

fn numbers(rows: &[(i64, String, i32)]) -> Vec<i64> {
    rows.iter().map(|r| r.0).collect()
}

/// Тайтл, который каталог узнал не от Shikimori; `mal` — известен ли номер MyAnimeList.
async fn from_kitsu(app: &TestApp, id: i64, mal: bool) -> i64 {
    let rec = SourceTitle {
        provider: "kitsu".into(),
        external_id: format!("90{id}"),
        names: vec![NameEntry {
            name: format!("Title {id}"),
            kind: NameKind::Orig,
            lang: None,
        }],
        release_status: Some(ReleaseStatus::Released),
        episodes_total: Some(12),
        adult: Some(false),
        cross_ids: mal
            .then(|| CrossId {
                provider: "mal".into(),
                id: id.to_string(),
            })
            .into_iter()
            .collect(),
        ..Default::default()
    };
    let enabled = |p: &str| app.providers.is_enabled(p);
    ingest::ingest_title(&app.pool, app.providers.config(), &enabled, &rec)
        .await
        .unwrap()
        .title_id()
        .unwrap()
}

#[sqlx::test]
async fn a_list_lands_on_the_existing_catalog_without_duplicates(pool: PgPool) {
    let (app, mock) = setup(pool, list(1..=7, "watching")).await;
    for id in 1..=6 {
        mock.add(show(id));
    }
    // 7 — как «Тетрадь смерти»: источник ставит отметку о цензуре, но жанры обычные
    mock.add(show(7).marked());
    // 1: каталог знает тайтл от Kitsu, общий с Shikimori только номер MyAnimeList
    let kitsu = from_kitsu(&app, 1, true).await;
    // 2: уже есть и проверен
    let known = app.seed(&show(2)).await;
    // 3: заготовка без проверки 18+; 4: скрыт администратором; 5: каталог уже знает, что это 18+, а список об этом молчит
    let draft = app.seed(&show(3)).await;
    let hidden = app.seed(&show(4)).await;
    let adult = app.seed(&show(5)).await;
    for (id, set) in [
        (draft, "synced_at = null"),
        (hidden, "is_hidden = true"),
        (adult, "is_adult = true"),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "update catalog.titles set {set} where id = {id}"
        )))
        .execute(&app.pool)
        .await
        .unwrap();
    }
    // 6: тёзка от Kitsu без общих номеров — тот же ли это тайтл, решает человек, склеивать по имени нельзя
    let namesake = from_kitsu(&app, 6, false).await;
    // 7: каталог о нём не слышал
    let before = app.count("select count(*) from catalog.titles").await;

    let job = run(&app).await;
    assert_eq!(job["status"], "done", "{job}");
    assert_eq!(numbers(&diary(&app).await), [1, 2, 3, 7]);
    let counts = ["added", "skipped_adult", "not_found"].map(|k| job[k].as_i64().unwrap());
    assert_eq!(counts, [4, 1, 2], "{job}");
    // запись легла на прежний тайтл, а не на новую копию; новым стал только седьмой
    let mine: Vec<i64> = sqlx::query_scalar("select title_id from diary.entries order by title_id")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    for id in [kitsu, known, draft] {
        assert!(mine.contains(&id), "{id} не в {mine:?}");
    }
    assert!(!mine.contains(&namesake));
    assert_eq!(
        app.count("select count(*) from catalog.titles").await,
        before + 1
    );
    assert_eq!(
        app.count(
            "select count(*) from catalog.quarantine where status = 'open' and external_id = '6'"
        )
        .await,
        1
    );
    // скрытое осталось скрытым: импорт не возвращает то, что убрал администратор
    assert_eq!(
        app.count("select count(*) from catalog.titles where is_hidden")
            .await,
        1
    );
    // о проверенных тайтлах источник заново не спрашивали
    let asked: Vec<String> = mock
        .requests()
        .iter()
        .filter_map(|r| r.query.get("ids").cloned())
        .flat_map(|ids| ids.split(',').map(str::to_string).collect::<Vec<_>>())
        .collect();
    for id in ["2", "4", "5"] {
        assert!(
            !asked.iter().any(|a| a == id),
            "{id} спрашивали зря: {asked:?}"
        );
    }
}

/// Живой Shikimori повторяет строку на границе страниц, а в файле дубли может оставить конвертер: запись всё равно одна.
#[sqlx::test]
async fn my_entries_survive_and_a_repeated_row_makes_one_entry(pool: PgPool) {
    let (app, mock) = setup(pool, list([1, 2, 2, 1], "completed")).await;
    for id in 1..=2 {
        mock.add(show(id));
    }
    let own = app.seed(&show(1)).await;
    let r = app
        .post("/v1/me/diary/entries", TOK_DIARY, U, json!({"title_id": own, "status": "dropped", "progress": 2, "rating": 1, "note": "моё"}))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let mine = r.body["entry"].clone();
    let job = run(&app).await;
    let counts = ["total", "added", "skipped"].map(|k| job[k].as_i64().unwrap());
    assert_eq!(counts, [2, 1, 1], "{job}");
    let after = app
        .get(&format!("/v1/me/diary/entries/{own}"), TOK_DIARY, U)
        .await
        .body;
    for field in ["status", "progress", "rating", "note", "updated_at"] {
        assert_eq!(
            after[field], mine[field],
            "{field}: импорт тронул мою запись"
        );
    }
    assert_eq!(app.count("select count(*) from diary.entries").await, 2);
}

#[sqlx::test]
async fn a_short_limit_keeps_what_is_being_watched_and_counts_the_rest_honestly(pool: PgPool) {
    let mut rates = list(1..=4, "completed");
    rates.extend(list([5], "planned"));
    rates.extend(list([6], "dropped"));
    rates.extend(list([8, 9], "watching"));
    rates.extend(list([7], "on_hold"));
    let (app, mock) = setup(pool, rates).await;
    for id in 1..=9 {
        mock.add(show(id));
    }
    room(&app, 4).await;
    let job = run(&app).await;
    assert_eq!(
        (&job["added"], &job["over_limit"]),
        (&json!(4), &json!(5)),
        "{job}"
    );
    // сначала то, что смотрят, потом отложенное и просмотренное; номер тайтла решает только внутри статуса
    assert_eq!(numbers(&diary(&app).await), [1, 7, 8, 9]);

    // места по-прежнему нет: своё остаётся «уже есть», а не «не поместилось»
    let job = run(&app).await;
    let counts = ["added", "skipped", "over_limit"].map(|k| job[k].as_i64().unwrap());
    assert_eq!(counts, [0, 4, 5], "{job}");

    // места стало больше: повторный импорт добирает остаток и ничего не дублирует
    room(&app, 100).await;
    let job = run(&app).await;
    let counts = ["added", "skipped", "over_limit"].map(|k| job[k].as_i64().unwrap());
    assert_eq!(counts, [5, 4, 0], "{job}");
    assert_eq!(diary(&app).await.len(), 9);
}

#[sqlx::test]
async fn everyone_can_import_and_the_free_plan_stops_at_its_limit(pool: PgPool) {
    let (app, mock) = setup(pool, list([1, 2], "watching")).await;
    mock.add(show(1)).add(show(2));
    let plan = app.get("/v1/me/entitlements", TOK_DIARY, U).await.body;
    assert_eq!(plan["plan"]["code"], "free");
    let job = run(&app).await;
    assert_eq!(job["added"], 2, "{job}");
    let summary = app.get("/v1/me/diary/summary", TOK_DIARY, U).await.body;
    assert_eq!(
        (&summary["limit"], &summary["used"], &summary["total"]),
        (&json!(300), &json!(2), &json!(2))
    );
}

/// `limit` по документации не больше 5000, и живой Shikimori отдаёт на строку больше: соседние страницы перекрываются.
#[sqlx::test]
async fn a_list_longer_than_a_page_is_neither_cut_nor_doubled(pool: PgPool) {
    let (app, mock) = setup(pool, list(1..=5003, "planned")).await;
    mock.add(show(1));
    room(&app, 0).await;
    let job = run(&app).await;
    assert_eq!(job["total"], 5003, "{job}");
    assert_eq!(mock.count("/api/users/77/anime_rates"), 2, "две страницы");
}

#[sqlx::test]
async fn odd_values_do_not_break_the_list(pool: PgPool) {
    let long = "🎬".repeat(1500);
    let rates = vec![
        RateFixture::new(1, "watching", 0, -5).note("   "),
        RateFixture::new(2, "completed", 11, 0).note(&long),
        RateFixture::new(3, "dropped", 1, 2_000_000_000)
            .note("строка\r\nстрока [b]жирно[/b] <script>"),
        RateFixture::new(4, "something_new", 5, 5),
        RateFixture::new(5, "rewatching", 10, 12),
    ];
    let (app, mock) = setup(pool, rates).await;
    for id in 1..=5 {
        mock.add(show(id));
    }
    let job = run(&app).await;
    assert_eq!(
        (&job["total"], &job["added"]),
        (&json!(4), &json!(4)),
        "строка с незнакомым статусом пропущена: {job}"
    );
    type Row = (i64, String, i32, Option<i16>, Option<String>);
    let rows: Vec<Row> = sqlx::query_as("select t.shikimori_id, e.status, e.progress, e.rating, e.note from diary.entries e join catalog.titles t on t.id = e.title_id order by 1")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    let row = |id, status: &str, progress, rating, note: Option<String>| -> Row {
        (id, status.into(), progress, rating, note)
    };
    let want = [
        row(1, "watching", 0, None, None),
        row(2, "completed", 12, None, Some("🎬".repeat(1000))),
        row(
            3,
            "dropped",
            12,
            Some(1),
            Some("строка\r\nстрока [b]жирно[/b] <script>".into()),
        ),
        row(5, "watching", 12, Some(10), None),
    ];
    assert_eq!(rows, want);
}

/// Запись, которую база не принимает, не должна навсегда оставить импорт «идущим»: новый тогда не начать.
#[sqlx::test]
async fn a_poisonous_row_ends_the_job_instead_of_blocking_the_user(pool: PgPool) {
    let (app, mock) = setup(pool, list([1, 2], "watching")).await;
    mock.add(show(1)).add(show(2));
    for sql in [
        "create function diary.poison() returns trigger language plpgsql as $$ begin raise exception 'poison'; end $$",
        "create trigger poison before insert on diary.entries for each row execute function diary.poison()",
    ] {
        sqlx::query(sql).execute(&app.pool).await.unwrap();
    }
    let job = run(&app).await;
    assert_eq!(
        (&job["status"], &job["error"]),
        (&json!("failed"), &json!("internal_error")),
        "{job}"
    );
    assert_eq!(app.count("select count(*) from diary.entries").await, 0);

    sqlx::query("drop trigger poison on diary.entries")
        .execute(&app.pool)
        .await
        .unwrap();
    let job = run(&app).await;
    assert_eq!(
        (&job["status"], &job["added"]),
        (&json!("done"), &json!(2)),
        "{job}"
    );
}

#[sqlx::test]
async fn deleting_the_account_in_the_middle_leaves_nothing_behind(pool: PgPool) {
    let (app, mock) = setup(pool, list(1..=3, "watching")).await;
    for id in 1..=3 {
        mock.add(show(id));
    }
    let body = json!({"source": "shikimori", "username": "me"});
    let r = app.post(START, TOK_DIARY, U, body).await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    sqlx::query("delete from hub.users where id = $1")
        .bind(app.user_id(U).await)
        .execute(&app.pool)
        .await
        .unwrap();
    let done = import::run_pending(&app.pool, &app.providers, &ImportConfig::default()).await;
    assert_eq!(done.unwrap(), 0);
    for sql in [
        "select count(*) from diary.import_jobs",
        "select count(*) from diary.import_items",
        "select count(*) from diary.entries",
    ] {
        assert_eq!(app.count(sql).await, 0, "{sql}");
    }
}

/// Настоящий импорт открытого профиля с живого Shikimori: `LIVE_NICK=<ник> cargo test --features db-tests --test it live_import -- --ignored --nocapture`.
/// Ничего не пишет наружу, только читает публичный список; в обычный прогон не входит.
#[sqlx::test]
#[ignore = "живой Shikimori: запускать вручную"]
async fn live_import_of_a_public_profile(pool: PgPool) {
    let nick = std::env::var("LIVE_NICK").expect("LIVE_NICK");
    let app = TestApp::with_vars(
        pool,
        &[
            ("SHIKIMORI_BASE_URL", "https://shikimori.io"),
            ("MANGA_ENABLED", "true"),
        ],
    )
    .await;
    app.user_id(U).await;
    // отметка о цензуре у «Тетради смерти» есть, взрослых жанров нет: поиск её показывает; эротика до R+ открыта, хентай — нет
    for (query, id, shown) in [
        ("тетрадь+смерти", "1535", true),
        ("межвидовые+рецензенты", "40010", true),
        ("euphoria", "10851", false),
    ] {
        let path = format!("/v1/catalog/source-search?source=shikimori&q={query}");
        let found = app.get(&path, TOK_DIARY, U).await.body;
        let ids: Vec<&str> = found["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["external_id"].as_str())
            .collect();
        eprintln!("поиск {query}: {ids:?}");
        assert_eq!(ids.contains(&id), shown, "{query}: {found}");
    }
    for media in ["manga", "anime"] {
        let body = json!({"source": "shikimori", "username": nick, "media": media});
        let r = app.post(START, TOK_DIARY, U, body).await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
        let started = std::time::Instant::now();
        let cfg = ImportConfig::default();
        import::run_pending(&app.pool, &app.providers, &cfg)
            .await
            .unwrap();
        let path = format!("{START}/{}", r.body["id"].as_str().unwrap());
        let job = app.get(&path, TOK_DIARY, U).await.body;
        eprintln!("{media}: {:.1?} {job}", started.elapsed());
        assert_eq!(job["status"], "done", "{job}");
        check(&app, &job).await;
    }
    for sql in [
        "select 'статусы ' || t.media_type || ' ' || e.status || ' ' || count(*) from diary.entries e join catalog.titles t on t.id = e.title_id group by t.media_type, e.status order by 1",
        "select t.name_ru || ': главы ' || e.progress || ', тома ' || e.progress_volumes || ', ' || e.status from diary.entries e join catalog.titles t on t.id = e.title_id where t.media_type = 'manga' order by e.progress desc limit 5",
        "select 'не вошло: ' || state || ' ' || string_agg(external_id, ',') from diary.import_items where state not in ('added', 'over_limit') group by state",
    ] {
        let rows: Vec<Option<String>> = sqlx::query_scalar(sql).fetch_all(&app.pool).await.unwrap();
        for r in rows.into_iter().flatten() {
            eprintln!("{}", r.chars().take(300).collect::<String>());
        }
    }
}
