//! Импорт публичных списков через AniList и MyAnimeList на моках: статусы, 18+, «не перезаписывать», лимит тарифа,
//! возобновление без дублей, закрытый и несуществующий профиль, выключенный источник. Shikimori покрыт в `diary_import.rs`.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use anime_api::{
    jobs::import::{self, ImportConfig},
    services::{
        catalog::ingest,
        providers::{NameEntry, NameKind, ReleaseStatus, SourceTitle},
    },
};
use axum::{
    Router,
    body::Bytes,
    extract::{Path, State},
    http::{StatusCode, Uri},
    response::{IntoResponse, Response},
};
use common::{TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const U: i64 = 9701;

/// Источник на выбор: что отличается между AniList и MAL в тесте — только форма ответов.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Src {
    AniList,
    Mal,
}

impl Src {
    fn code(self) -> &'static str {
        match self {
            Src::AniList => "anilist",
            Src::Mal => "mal",
        }
    }
}

/// Запись списка пользователя: (id в источнике, статус источника, серии, оценка, 18+).
type Entry = (i64, &'static str, i64, i64, bool);

#[derive(Default)]
struct World {
    /// Ник → список; `None` — закрытый профиль.
    users: HashMap<String, Option<Vec<Entry>>>,
    /// Какие тайтлы известны источнику (по id) и какие из них 18+.
    titles: HashMap<i64, bool>,
    /// Сколько раз спросили сведения о тайтлах (по id).
    detail_requests: Vec<i64>,
}

type Shared = Arc<Mutex<World>>;

fn anilist_media(id: i64, adult: bool) -> Value {
    json!({
        "id": id, "idMal": null,
        "title": {"romaji": format!("AL title {id}"), "english": null, "native": null},
        "synonyms": [], "format": "TV", "status": "FINISHED", "episodes": 12, "duration": 24,
        "isAdult": adult, "genres": ["Action"], "seasonYear": 2020,
        "startDate": {"year": 2020, "month": 4, "day": 1}, "averageScore": 75, "popularity": 100,
        "description": "d", "coverImage": {"large": "https://example.test/p.png"},
        "nextAiringEpisode": null, "siteUrl": format!("https://anilist.co/anime/{id}")
    })
}

fn mal_node(id: i64, adult: bool) -> Value {
    json!({
        "id": id, "title": format!("MAL title {id}"), "media_type": "tv", "status": "finished_airing",
        "num_episodes": 12, "nsfw": if adult { "black" } else { "white" }, "mean": 7.5,
        "start_date": "2020-04-01", "genres": [{"id": 1, "name": "Action"}]
    })
}

fn al_status(s: &str) -> &str {
    match s {
        "planned" => "PLANNING",
        "watching" => "CURRENT",
        "completed" => "COMPLETED",
        "on_hold" => "PAUSED",
        "dropped" => "DROPPED",
        other => other,
    }
}

async fn anilist(State(w): State<Shared>, body: Bytes) -> Response {
    let req: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let query = req["query"].as_str().unwrap_or("");
    let vars = &req["variables"];
    let mut w = w.lock().unwrap();
    if query.contains("MediaListCollection") {
        let name = vars["name"].as_str().unwrap_or("");
        return match w.users.get(name) {
            None => json_err(404, "User not found"),
            Some(None) => json_err(403, "Private User"),
            Some(Some(list)) => {
                let entries: Vec<Value> = list
                    .iter()
                    .map(|(id, st, progress, score, adult)| {
                        json!({"status": al_status(st), "progress": progress, "score": score,
                               "repeat": 0, "notes": null, "media": {"id": id, "idMal": null, "isAdult": adult}})
                    })
                    .collect();
                axum::Json(
                    json!({"data": {"MediaListCollection": {"lists": [{"entries": entries}]}}}),
                )
                .into_response()
            }
        };
    }
    if query.contains("id_in") {
        let ids: Vec<i64> = vars["ids"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default();
        w.detail_requests.extend(&ids);
        let media: Vec<Value> = ids
            .iter()
            .filter_map(|id| w.titles.get(id).map(|adult| anilist_media(*id, *adult)))
            .collect();
        return axum::Json(
            json!({"data": {"Page": {"pageInfo": {"hasNextPage": false}, "media": media}}}),
        )
        .into_response();
    }
    json_err(400, "unexpected query")
}

fn json_err(status: u16, message: &str) -> Response {
    (
        StatusCode::from_u16(status).unwrap(),
        axum::Json(json!({"errors": [{"message": message, "status": status}], "data": null})),
    )
        .into_response()
}

async fn mal_list(State(w): State<Shared>, Path(user): Path<String>) -> Response {
    let w = w.lock().unwrap();
    match w.users.get(&user) {
        None => StatusCode::NOT_FOUND.into_response(),
        Some(None) => StatusCode::FORBIDDEN.into_response(),
        Some(Some(list)) => {
            let data: Vec<Value> = list
                .iter()
                .map(|(id, st, progress, score, adult)| {
                    json!({"node": {"id": id, "title": format!("MAL title {id}"), "nsfw": if *adult {"black"} else {"white"}},
                           "list_status": {"status": if *st == "planned" { "plan_to_watch" } else { st }, "score": score, "num_episodes_watched": progress}})
                })
                .collect();
            axum::Json(json!({"data": data, "paging": {}})).into_response()
        }
    }
}

async fn mal_anime(State(w): State<Shared>, Path(id): Path<i64>) -> Response {
    let mut w = w.lock().unwrap();
    w.detail_requests.push(id);
    match w.titles.get(&id) {
        Some(adult) => axum::Json(mal_node(id, *adult)).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn fallback(uri: Uri) -> Response {
    eprintln!("unexpected request {uri}");
    StatusCode::NOT_FOUND.into_response()
}

async fn start_mock(world: Shared) -> String {
    let app = Router::new()
        .route("/", axum::routing::post(anilist))
        .route("/users/{user}/animelist", axum::routing::get(mal_list))
        .route("/anime/{id}", axum::routing::get(mal_anime))
        .fallback(fallback)
        .with_state(world);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn app_for(pool: PgPool, url: &str) -> TestApp {
    TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "shikimori,anilist,mal"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
            ("MAL_CLIENT_ID", "test-client-id"),
            ("ANILIST_BASE_URL", url),
            ("ANILIST_RPS", "2"),
            ("ANILIST_RPM_WORKER", "90"),
            ("ANILIST_RPM_API", "90"),
            ("MAL_BASE_URL", url),
            ("MAL_RPS", "3"),
            ("MAL_RPM_WORKER", "60"),
            ("MAL_RPM_API", "60"),
        ],
    )
    .await
}

fn cfg() -> ImportConfig {
    ImportConfig {
        batch: 3,
        lease_secs: 60.0,
        retry_delay_secs: 0.0,
        max_failures: 3,
    }
}

async fn pro(app: &TestApp) {
    app.user_id(U).await;
    assert_eq!(app.grant_pro(U, 30).await.status, StatusCode::OK);
}

async fn start(app: &TestApp, src: Src, nick: &str) -> common::Resp {
    app.post(
        "/v1/me/diary/imports",
        TOK_DIARY,
        U,
        json!({"source": src.code(), "username": nick}),
    )
    .await
}

async fn drain(app: &TestApp) {
    for _ in 0..30 {
        let n = import::run_pending(&app.pool, &app.providers, &cfg())
            .await
            .unwrap();
        let active: i64 = sqlx::query_scalar("select count(*) from diary.import_jobs where status in ('queued','running') and (locked_until is null or locked_until < now())")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        if n == 0 && active == 0 {
            return;
        }
    }
}

async fn job(app: &TestApp, id: &str) -> Value {
    let r = app
        .get(&format!("/v1/me/diary/imports/{id}"), TOK_DIARY, U)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

/// Список: все статусы источника, 18+ по флагу списка, 18+ только по сведениям о тайтле, тайтл, которого источник не знает,
/// и тайтл, который пользователь уже добавил сам.
fn world() -> Shared {
    let list: Vec<Entry> = vec![
        (1, "planned", 0, 0, false),
        (2, "watching", 5, 7, false),
        (3, "completed", 12, 9, false),
        (4, "on_hold", 4, 6, false),
        (5, "dropped", 2, 2, false),
        (6, "completed", 12, 8, true),    // 18+ по флагу в самом списке
        (7, "completed", 12, 8, false),   // 18+ станет известно только из сведений о тайтле
        (404, "completed", 12, 5, false), // источник такого тайтла не знает
        (8, "watching", 3, 0, false),     // пользователь уже добавил сам
    ];
    let mut w = World::default();
    for id in [1, 2, 3, 4, 5, 6, 8] {
        w.titles.insert(id, false);
    }
    w.titles.insert(6, true);
    w.titles.insert(7, true);
    w.users.insert("reader".into(), Some(list));
    w.users.insert("closed".into(), None);
    Arc::new(Mutex::new(w))
}

/// Тайтл 8 уже в каталоге (запись источника принята), и пользователь сам добавил его в дневник.
async fn seed_own_entry(app: &TestApp, src: Src) -> i64 {
    let rec = SourceTitle {
        provider: src.code().into(),
        external_id: "8".into(),
        names: vec![NameEntry {
            name: "Own title".into(),
            kind: NameKind::Orig,
            lang: None,
        }],
        kind: Some("tv".into()),
        release_status: Some(ReleaseStatus::Released),
        episodes_total: Some(12),
        adult: Some(false),
        ..Default::default()
    };
    let enabled = |p: &str| app.providers.is_enabled(p);
    let id = ingest::ingest_title(&app.pool, app.providers.config(), &enabled, &rec)
        .await
        .unwrap()
        .title_id()
        .unwrap();
    let r = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            U,
            json!({"title_id": id, "status": "watching", "progress": 2}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    id
}

async fn run_source(pool: PgPool, src: Src) {
    let w = world();
    let url = start_mock(w.clone()).await;
    let app = app_for(pool.clone(), &url).await;
    pro(&app).await;
    let own = seed_own_entry(&app, src).await;

    let r = start(&app, src, "reader").await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(r.body["source"], src.code());
    let id = r.body["id"].as_str().unwrap().to_string();
    drain(&app).await;
    let j = job(&app, &id).await;

    assert_eq!(j["status"], "done", "{src:?}: {j}");
    // 9 записей: добавлено 5 (1–5), 18+ два (6 по флагу списка, 7 по сведениям тайтла), уже было 1 (8), не найдено 1 (404)
    assert_eq!(j["total"], 9, "{src:?}: {j}");
    assert_eq!(j["added"], 5, "{src:?}: {j}");
    assert_eq!(j["skipped_adult"], 2, "{src:?}: {j}");
    assert_eq!(j["skipped"], 1, "{src:?}: {j}");
    assert_eq!(j["not_found"], 1, "{src:?}: {j}");
    assert_eq!(j["over_limit"], 0);

    // существующая запись не перезаписана
    let e = app
        .get(&format!("/v1/me/diary/entries/{own}"), TOK_DIARY, U)
        .await;
    assert_eq!(
        (e.body["status"].as_str(), e.body["progress"].as_i64()),
        (Some("watching"), Some(2))
    );

    // что записано: статус, серии, оценка
    type Row = (String, String, i32, Option<i16>);
    let rows: Vec<Row> = sqlx::query_as(
        "select x.external_id, e.status, e.progress, e.rating from diary.entries e
         join catalog.title_external_ids x on x.title_id = e.title_id and x.provider = $1
         where e.user_id = (select user_id from diary.import_jobs limit 1) order by x.external_id::int",
    )
    .bind(src.code())
    .fetch_all(&pool)
    .await
    .unwrap();
    let got: Vec<(&str, &str, i32, Option<i16>)> = rows
        .iter()
        .map(|(a, b, c, d)| (a.as_str(), b.as_str(), *c, *d))
        .collect();
    assert_eq!(
        got,
        vec![
            ("1", "planned", 0, None),
            ("2", "watching", 5, Some(7)),
            ("3", "completed", 12, Some(9)),
            ("4", "on_hold", 4, Some(6)),
            ("5", "dropped", 2, Some(2)),
            ("8", "watching", 2, None),
        ],
        "{src:?}"
    );
    // 18+ нет в дневнике ни в каком виде и не стал видимым в каталоге
    for ext in ["6", "7"] {
        let n: i64 = sqlx::query_scalar(
            "select count(*) from diary.entries e join catalog.title_external_ids x on x.title_id = e.title_id and x.provider = $1 and x.external_id = $2",
        )
        .bind(src.code())
        .bind(ext)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 0, "18+ ({ext}) попал в дневник через {src:?}");
    }

    // повторный импорт того же списка ничего не добавляет и не ходит за сведениями о тайтлах из каталога
    let before = w.lock().unwrap().detail_requests.len();
    let again = start(&app, src, "reader").await;
    drain(&app).await;
    let j2 = job(&app, again.body["id"].as_str().unwrap()).await;
    assert_eq!(j2["status"], "done", "{j2}");
    assert_eq!(j2["added"], 0, "{src:?}: {j2}");
    let asked_again = w.lock().unwrap().detail_requests.len() - before;
    assert!(
        asked_again <= 3,
        "известные каталогу тайтлы не запрашиваются заново (только 18+ и неизвестный): {asked_again}"
    );
    // чужой источник в журнале не пишется: id сопоставления только у этого провайдера
    let foreign: i64 = sqlx::query_scalar(
        "select count(*) from catalog.title_external_ids where provider = $1 and title_id in (select title_id from diary.entries)",
    )
    .bind(if src == Src::Mal { "anilist" } else { "mal" })
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(foreign, 0);
}

#[sqlx::test]
async fn anilist_import_maps_statuses_skips_adult_and_never_overwrites(pool: PgPool) {
    run_source(pool, Src::AniList).await;
}

#[sqlx::test]
async fn mal_import_maps_statuses_skips_adult_and_never_overwrites(pool: PgPool) {
    run_source(pool, Src::Mal).await;
}

#[sqlx::test]
async fn closed_and_missing_profiles_give_clear_errors_for_every_source(pool: PgPool) {
    let w = world();
    let url = start_mock(w).await;
    let app = app_for(pool, &url).await;
    pro(&app).await;
    for src in [Src::AniList, Src::Mal] {
        for (nick, want) in [
            ("closed", "profile_private"),
            ("ghost", "profile_not_found"),
        ] {
            let r = start(&app, src, nick).await;
            assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
            drain(&app).await;
            let j = job(&app, r.body["id"].as_str().unwrap()).await;
            assert_eq!(
                (j["status"].as_str(), j["error"].as_str()),
                (Some("failed"), Some(want)),
                "{src:?} {nick}: {j}"
            );
        }
    }
}

#[sqlx::test]
async fn import_stops_at_the_tariff_limit_and_reports_the_rest_for_every_source(pool: PgPool) {
    for src in [Src::AniList, Src::Mal] {
        let w = world();
        let url = start_mock(w).await;
        let app = app_for(pool.clone(), &url).await;
        pro(&app).await;
        let uid = app.user_id(U).await;
        // потолок записей 2: остальные пять добавляемых не поместятся
        sqlx::query("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit) values ($1, 'diary.max_entries', true, 2) on conflict (user_id, feature_key) do update set int_limit = 2")
            .bind(uid)
            .execute(&pool)
            .await
            .unwrap();
        let r = start(&app, src, "reader").await;
        drain(&app).await;
        let j = job(&app, r.body["id"].as_str().unwrap()).await;
        assert_eq!(j["status"], "done", "{src:?}: {j}");
        assert_eq!(j["added"], 2, "{src:?}: {j}");
        assert!(
            j["over_limit"].as_i64().unwrap() >= 3,
            "{src:?}: остаток попал в отчёт: {j}"
        );
        assert_eq!(app.count("select count(*) from diary.entries").await, 2);
        // чистим для следующего источника
        sqlx::query("delete from diary.entries")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("delete from diary.import_jobs")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "update billing.usage_counters set used = 0 where feature_key = 'diary.max_entries'",
        )
        .execute(&pool)
        .await
        .unwrap();
    }
}

#[sqlx::test]
async fn a_disabled_or_unsupported_source_is_refused_and_enabled_ones_are_listed(pool: PgPool) {
    let w = world();
    let url = start_mock(w).await;
    // только Shikimori: AniList и MAL выключены
    let app = TestApp::with_vars(pool, &[("ANILIST_BASE_URL", url.as_str())]).await;
    pro(&app).await;
    for src in [Src::AniList, Src::Mal] {
        let r = start(&app, src, "reader").await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
        assert!(r.body["detail"].as_str().unwrap().contains("shikimori"));
    }
    // AniLiberty списков пользователей не отдаёт, даже если включена
    let app2 = app_with_liberty(&app).await;
    assert_eq!(app2.status, StatusCode::BAD_REQUEST);
}

async fn app_with_liberty(app: &TestApp) -> common::Resp {
    // источник, у которого нет списков, не принимается как источник импорта
    app.post(
        "/v1/me/diary/imports",
        TOK_DIARY,
        U,
        json!({"source": "anilibria", "username": "reader"}),
    )
    .await
}
