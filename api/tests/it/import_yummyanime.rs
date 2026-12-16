//! Импорт публичного списка YummyAnime на моке: ник → id профиля, списки одним массивом, записи в собственном пространстве сайта, недостающие тайтлы
//! подгружаются пакетом, сопоставление с каталогом через id Shikimori и MyAnimeList, статусы по номеру списка, оценка, тайтл без этих id (не найден),
//! закрытый и несуществующий профиль, профиль по числовому id.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use std::sync::{Arc, Mutex};

use anime_api::{
    jobs::import::{self, ImportConfig},
    services::{
        catalog::ingest,
        providers::{NameEntry, NameKind, ReleaseStatus, SourceTitle},
    },
};
use axum::{
    Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use common::{TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;

const U: i64 = 9811;

/// Запись списка: номер списка сайта, оценка, `remote_ids` (`None` — без id).
type Entry = (i64, i64, Option<Value>);

#[derive(Default)]
struct World {
    /// Профили: ник → (id, публичен ли список, записи).
    users: Vec<(&'static str, i64, bool, Vec<Entry>)>,
    list_requests: usize,
}

type Shared = Arc<Mutex<World>>;

async fn profile(State(w): State<Shared>, Path(who): Path<String>) -> Response {
    let w = w.lock().unwrap();
    let found = match who.strip_prefix("id").and_then(|n| n.parse::<i64>().ok()) {
        Some(id) => w.users.iter().find(|u| u.1 == id),
        None => w.users.iter().find(|u| u.0 == who),
    };
    match found {
        Some(u) => axum::Json(json!({"response": {"id": u.1, "nickname": u.0}})).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn lists(State(w): State<Shared>, Path(id): Path<i64>) -> Response {
    let mut w = w.lock().unwrap();
    w.list_requests += 1;
    let Some(u) = w.users.iter().find(|u| u.1 == id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !u.2 {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let rows: Vec<Value> = u
        .3
        .iter()
        .enumerate()
        .map(|(i, (list, rating, ids))| {
            json!({"anime_id": SITE_BASE + i, "title": format!("T{i}"), "remote_ids": ids.clone().unwrap_or(json!({"kp_id": 1})),
                   "user": {"list": {"is_fav": false, "list": {"id": list}}, "rating": rating}})
        })
        .collect();
    axum::Json(json!({"response": rows})).into_response()
}

/// Id тайтла на сайте = `SITE_BASE` + номер записи в списке читателя; пакет `anime?ids=` отдаёт эти тайтлы с `remote_ids`.
const SITE_BASE: usize = 100;

async fn batch(State(w): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = w.lock().unwrap();
    let Some(reader) = w.users.iter().find(|u| u.0 == "reader") else {
        return axum::Json(json!({"response": []})).into_response();
    };
    let rows: Vec<Value> = q["ids"]
        .split(',')
        .filter_map(|id| id.parse::<usize>().ok()?.checked_sub(SITE_BASE))
        .filter_map(|i| reader.3.get(i).map(|e| (i, e)))
        .map(|(i, (_, _, ids))| {
            json!({"anime_id": SITE_BASE + i, "title": format!("Yummy title {i}"), "year": 2020,
                   "type": {"alias": "tv"}, "anime_status": {"alias": "released"}, "min_age": {"title": "PG-13"},
                   "remote_ids": ids.clone().unwrap_or(json!({"kp_id": 1})), "genres": []})
        })
        .collect();
    axum::Json(json!({"response": rows})).into_response()
}

async fn start_mock(world: Shared) -> String {
    let app = Router::new()
        .route("/users/{who}", axum::routing::get(profile))
        .route("/users/{id}/lists", axum::routing::get(lists))
        .route("/anime", axum::routing::get(batch))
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
            ("CATALOG_PROVIDERS", "shikimori,yummyanime"),
            ("YUMMYANIME_BASE_URL", url),
            ("YUMMYANIME_RPS", "5"),
            ("YUMMYANIME_RPM_WORKER", "120"),
            ("YUMMYANIME_RPM_API", "120"),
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

/// Тайтл уже в каталоге (запись Shikimori принята): импорту не нужно ходить к Shikimori за сведениями.
async fn seed_title(app: &TestApp, id: i64) {
    let rec = SourceTitle {
        provider: "shikimori".into(),
        external_id: id.to_string(),
        names: vec![NameEntry {
            name: format!("Title {id}"),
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
    ingest::ingest_title(&app.pool, app.providers.config(), &enabled, &rec)
        .await
        .unwrap();
}

async fn run(app: &TestApp, nick: &str) -> Value {
    app.user_id(U).await;
    assert_eq!(app.grant_pro(U, 30).await.status, StatusCode::OK);
    let r = app
        .post(
            "/v1/me/diary/imports",
            TOK_DIARY,
            U,
            json!({"source": "yummyanime", "username": nick}),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(r.body["source"], "yummyanime");
    let id = r.body["id"].as_str().unwrap().to_string();
    for _ in 0..30 {
        if import::run_pending(&app.pool, &app.providers, &cfg())
            .await
            .unwrap()
            == 0
        {
            break;
        }
    }
    let j = app
        .get(&format!("/v1/me/diary/imports/{id}"), TOK_DIARY, U)
        .await;
    assert_eq!(j.status, StatusCode::OK, "{:?}", j.body);
    j.body
}

fn world() -> Shared {
    let list: Vec<Entry> = vec![
        (
            0,
            8,
            Some(json!({"shikimori_id": "1", "myanimelist_id": 1})),
        ),
        (1, 0, Some(json!({"shikimori_id": 2}))),
        (
            2,
            10,
            Some(json!({"shikimori_id": null, "myanimelist_id": "3"})),
        ),
        (5, 4, Some(json!({"shikimori_id": "4"}))),
        (3, 2, Some(json!({"shikimori_id": "5"}))),
        (2, 7, None), // без id Shikimori и MAL: каталог такой тайтл не принимает, импорт считает его ненайденным
    ];
    let mut w = World::default();
    w.users.push(("reader", 77, true, list));
    w.users.push(("closed", 78, false, vec![]));
    w.users.push(("empty", 79, true, vec![]));
    Arc::new(Mutex::new(w))
}

#[sqlx::test]
async fn a_yummyanime_list_is_imported_in_its_own_id_space_and_matches_by_shikimori_ids(
    pool: PgPool,
) {
    let url = start_mock(world()).await;
    let app = app_for(pool.clone(), &url).await;
    for id in 1..=5 {
        seed_title(&app, id).await;
    }

    let j = run(&app, "reader").await;
    assert_eq!(j["status"], "done", "{j}");
    assert_eq!(j["total"], 6, "{j}");
    assert_eq!(j["added"], 5, "{j}");
    assert_eq!(
        j["not_found"], 1,
        "тайтл без id Shikimori и MAL не найден: {j}"
    );

    type Row = (String, String, Option<i16>);
    let rows: Vec<Row> = sqlx::query_as(
        "select x.external_id, e.status, e.rating from diary.entries e
         join catalog.title_external_ids x on x.title_id = e.title_id and x.provider = 'shikimori'
         order by x.external_id::int",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let got: Vec<(&str, &str, Option<i16>)> = rows
        .iter()
        .map(|(a, b, c)| (a.as_str(), b.as_str(), *c))
        .collect();
    assert_eq!(
        got,
        vec![
            ("1", "watching", Some(8)),
            ("2", "planned", None),
            ("3", "completed", Some(10)),
            ("4", "on_hold", Some(4)),
            ("5", "dropped", Some(2)),
        ]
    );
    let own: i64 = sqlx::query_scalar(
        "select count(*) from catalog.title_external_ids where provider = 'yummyanime'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(own, 5, "тайтлы привязаны и к YummyAnime");
}

#[sqlx::test]
async fn a_profile_can_be_given_by_its_numeric_id(pool: PgPool) {
    let url = start_mock(world()).await;
    let app = app_for(pool, &url).await;
    seed_title(&app, 1).await;
    let j = run(&app, "77").await;
    assert_eq!(j["status"], "done", "{j}");
    assert_eq!(j["total"], 6, "{j}");
}

#[sqlx::test]
async fn an_unknown_nick_a_closed_profile_and_an_empty_list_fail_with_clear_codes(pool: PgPool) {
    let world = world();
    let url = start_mock(world.clone()).await;
    let app = app_for(pool, &url).await;
    for (nick, code) in [
        ("nobody", "profile_not_found"),
        ("closed", "profile_private"),
        ("empty", "empty_list"),
    ] {
        let j = run(&app, nick).await;
        assert_eq!(
            (j["status"].as_str(), j["error"].as_str()),
            (Some("failed"), Some(code)),
            "{nick}: {j}"
        );
    }
}
