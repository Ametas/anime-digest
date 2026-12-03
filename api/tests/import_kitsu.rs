//! Импорт публичного списка Kitsu на моке: ник → id, постраничное чтение, id MyAnimeList из `mappings`, сопоставление с каталогом через
//! пространство Shikimori, оценка из `ratingTwenty`, запись без сопоставления, закрытый и несуществующий профиль.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

mod common;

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
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use common::{TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;

const U: i64 = 9801;

/// Запись списка: статус Kitsu, серии, `ratingTwenty`, id MyAnimeList (`None` — у тайтла нет такого сопоставления).
type Entry = (&'static str, i64, Option<i64>, Option<i64>);

#[derive(Default)]
struct World {
    users: HashMap<String, Option<Vec<Entry>>>,
    /// Сколько раз прочитана страница списка.
    list_requests: usize,
}

type Shared = Arc<Mutex<World>>;

async fn users(State(w): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = w.lock().unwrap();
    let nick = q.get("filter[slug]").or(q.get("filter[name]"));
    let found = nick.is_some_and(|n| w.users.contains_key(n));
    // slug «reader» — id 1, «closed» — id 2; по `name` никто не найден
    let data: Vec<Value> = match nick.map(String::as_str) {
        Some("reader") if q.contains_key("filter[slug]") && found => {
            vec![json!({"id": "1", "type": "users"})]
        }
        Some("closed") if q.contains_key("filter[slug]") && found => {
            vec![json!({"id": "2", "type": "users"})]
        }
        _ => vec![],
    };
    axum::Json(json!({"data": data})).into_response()
}

async fn library(State(w): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let mut w = w.lock().unwrap();
    w.list_requests += 1;
    let user = match q.get("filter[userId]").map(String::as_str) {
        Some("1") => "reader",
        Some("2") => "closed",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let Some(Some(list)) = w.users.get(user) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let offset: usize = q["page[offset]"].parse().unwrap();
    let limit: usize = q["page[limit]"].parse().unwrap();
    let mut data = vec![];
    let mut included = vec![];
    for (i, (status, progress, rating, mal)) in list.iter().enumerate().skip(offset).take(limit) {
        data.push(json!({
            "id": format!("e{i}"), "type": "libraryEntries",
            "attributes": {"status": status, "progress": progress, "ratingTwenty": rating, "notes": null},
            "relationships": {"anime": {"data": {"type": "anime", "id": format!("a{i}")}}}
        }));
        let mappings: Vec<Value> = mal
            .iter()
            .map(|_| json!({"type": "mappings", "id": format!("m{i}")}))
            .collect();
        included.push(json!({"id": format!("a{i}"), "type": "anime",
            "relationships": {"mappings": {"data": mappings}}}));
        if let Some(m) = mal {
            included.push(json!({"id": format!("m{i}"), "type": "mappings",
                "attributes": {"externalSite": "myanimelist/anime", "externalId": m.to_string()}}));
        }
    }
    axum::Json(json!({"data": data, "included": included})).into_response()
}

async fn start_mock(world: Shared) -> String {
    let app = Router::new()
        .route("/api/edge/users", axum::routing::get(users))
        .route("/api/edge/library-entries", axum::routing::get(library))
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
            ("CATALOG_PROVIDERS", "shikimori,kitsu"),
            ("KITSU_BASE_URL", url),
            ("KITSU_RPS", "5"),
            ("KITSU_RPM_WORKER", "120"),
            ("KITSU_RPM_API", "120"),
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
async fn seed_title(app: &TestApp, mal_id: i64) {
    let rec = SourceTitle {
        provider: "shikimori".into(),
        external_id: mal_id.to_string(),
        names: vec![NameEntry {
            name: format!("Title {mal_id}"),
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
            json!({"source": "kitsu", "username": nick}),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(r.body["source"], "kitsu");
    let id = r.body["id"].as_str().unwrap().to_string();
    for _ in 0..30 {
        let n = import::run_pending(&app.pool, &app.providers, &cfg())
            .await
            .unwrap();
        if n == 0 {
            break;
        }
    }
    let j = app
        .get(&format!("/v1/me/diary/imports/{id}"), TOK_DIARY, U)
        .await;
    assert_eq!(j.status, StatusCode::OK, "{:?}", j.body);
    j.body
}

#[sqlx::test]
async fn a_kitsu_list_is_imported_through_the_mal_ids_of_the_shikimori_catalog(pool: PgPool) {
    // 99 записей без сопоставления с MAL заполняют первую страницу (100): вторая страница читается обязательно
    let mut list: Vec<Entry> = (0..99).map(|_| ("completed", 1, Some(10), None)).collect();
    list.push(("current", 5, Some(15), Some(1)));
    list.push(("planned", 0, None, Some(2)));
    list.push(("completed", 12, Some(20), Some(3)));
    list.push(("on_hold", 4, Some(3), Some(4)));
    list.push(("dropped", 2, Some(2), Some(5)));
    let mut w = World::default();
    w.users.insert("reader".into(), Some(list));
    let world: Shared = Arc::new(Mutex::new(w));
    let url = start_mock(world.clone()).await;
    let app = app_for(pool.clone(), &url).await;
    for id in 1..=5 {
        seed_title(&app, id).await;
    }

    let j = run(&app, "reader").await;
    assert_eq!(j["status"], "done", "{j}");
    assert_eq!(j["total"], 5, "записи без id MAL в импорт не попадают: {j}");
    assert_eq!(j["added"], 5, "{j}");
    assert_eq!(
        world.lock().unwrap().list_requests,
        2,
        "две страницы списка"
    );

    type Row = (String, String, i32, Option<i16>);
    let rows: Vec<Row> = sqlx::query_as(
        "select x.external_id, e.status, e.progress, e.rating from diary.entries e
         join catalog.title_external_ids x on x.title_id = e.title_id and x.provider = 'shikimori'
         order by x.external_id::int",
    )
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
            ("1", "watching", 5, Some(8)),
            ("2", "planned", 0, None),
            ("3", "completed", 12, Some(10)),
            ("4", "on_hold", 4, Some(2)),
            ("5", "dropped", 2, Some(1)),
        ]
    );
    // записей Kitsu в каталоге нет: источник только читает списки
    let own: i64 = sqlx::query_scalar(
        "select count(*) from catalog.title_external_ids where provider = 'kitsu'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(own, 0);
}

#[sqlx::test]
async fn an_unknown_nick_and_a_closed_profile_fail_with_clear_codes(pool: PgPool) {
    let mut w = World::default();
    w.users.insert("closed".into(), None);
    let world: Shared = Arc::new(Mutex::new(w));
    let url = start_mock(world).await;
    let app = app_for(pool, &url).await;

    let j = run(&app, "nobody").await;
    assert_eq!(
        (j["status"].as_str(), j["error"].as_str()),
        (Some("failed"), Some("profile_not_found")),
        "{j}"
    );

    // по одной активной задаче: первая закончилась, можно начать следующую
    let j = run(&app, "closed").await;
    assert_eq!(
        (j["status"].as_str(), j["error"].as_str()),
        (Some("failed"), Some("profile_private")),
        "{j}"
    );
}
