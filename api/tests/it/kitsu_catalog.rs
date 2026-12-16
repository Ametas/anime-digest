//! Каталог без Shikimori: Kitsu — единственный включённый источник. Живой поиск, добавление в дневник (тайтл создаёт сам Kitsu, в том числе без id MAL),
//! обновление онгоинга по собственному id источника. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use std::sync::{Arc, Mutex};

use anime_api::jobs::catalog::{self, CatalogConfig};
use axum::{
    Router,
    extract::{Query, State},
    response::{IntoResponse, Response},
};
use common::{TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;

const USER: i64 = 7741;

/// Тайтл мока: (id, ромадзи, статус, серий, id MAL, id AniList).
type Row = (
    &'static str,
    &'static str,
    &'static str,
    i64,
    Option<&'static str>,
    Option<&'static str>,
);

#[derive(Default)]
struct World {
    rows: Vec<Row>,
    requests: usize,
}

type Shared = Arc<Mutex<World>>;

fn body(rows: &[Row]) -> Value {
    let mut data = Vec::new();
    let mut included = Vec::new();
    for (id, name, status, episodes, mal, anilist) in rows {
        let mut links = Vec::new();
        for (site, ext) in [("myanimelist/anime", mal), ("anilist/anime", anilist)] {
            if let Some(ext) = ext {
                let mid = format!("m-{id}-{}", site.len());
                links.push(json!({"type": "mappings", "id": mid}));
                included.push(json!({"id": mid, "type": "mappings", "attributes": {"externalSite": site, "externalId": ext}}));
            }
        }
        data.push(json!({"id": id, "type": "anime",
            "attributes": {"canonicalTitle": name, "titles": {"en_jp": name}, "subtype": "TV", "status": status,
                           "startDate": "2024-01-05", "episodeCount": episodes, "ageRating": "PG", "nsfw": false},
            "relationships": {"mappings": {"data": links}}}));
    }
    json!({"data": data, "included": included, "links": {}})
}

async fn anime(State(w): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let mut w = w.lock().unwrap();
    w.requests += 1;
    let rows: Vec<Row> = if let Some(text) = q.get("filter[text]") {
        let text = text.to_lowercase();
        w.rows
            .iter()
            .filter(|r| r.1.to_lowercase().contains(&text))
            .copied()
            .collect()
    } else if let Some(ids) = q.get("filter[id]") {
        let ids: Vec<&str> = ids.split(',').collect();
        w.rows
            .iter()
            .filter(|r| ids.contains(&r.0))
            .copied()
            .collect()
    } else {
        Vec::new()
    };
    axum::Json(body(&rows)).into_response()
}

async fn start(world: Shared) -> String {
    let app = Router::new()
        .route("/api/edge/anime", axum::routing::get(anime))
        .with_state(world);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

fn world() -> Shared {
    Arc::new(Mutex::new(World {
        rows: vec![
            (
                "100",
                "Frieren Test",
                "current",
                12,
                Some("5001"),
                Some("9001"),
            ),
            ("101", "Frieren Lonely", "finished", 24, None, None),
        ],
        requests: 0,
    }))
}

async fn app(pool: PgPool, url: &str) -> TestApp {
    TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "kitsu"),
            ("KITSU_BASE_URL", url),
            ("KITSU_RPS", "5"),
            ("KITSU_RPM_WORKER", "120"),
            ("KITSU_RPM_API", "120"),
        ],
    )
    .await
}

async fn add(app: &TestApp, id: &str) -> common::Resp {
    app.post(
        "/v1/me/diary/entries/from-source",
        TOK_DIARY,
        USER,
        json!({"source": "kitsu", "external_id": id, "status": "planned"}),
    )
    .await
}

#[sqlx::test]
async fn kitsu_alone_is_a_working_catalog_search_add_and_refresh(pool: PgPool) {
    let w = world();
    let url = start(w.clone()).await;
    let app = app(pool.clone(), &url).await;
    app.user_id(USER).await;

    // поиск: источник в списке, обе записи можно добавить (создаёт сам Kitsu, id MAL для этого не нужен)
    let sources = app.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    assert_eq!(
        sources.body["sources"][0]["code"], "kitsu",
        "{:?}",
        sources.body
    );
    assert_eq!(sources.body["sources"][0]["name"], "Kitsu");
    let r = app
        .get(
            "/v1/catalog/source-search?source=kitsu&q=frieren",
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(r.status, axum::http::StatusCode::OK, "{:?}", r.body);
    let items = r.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{:?}", r.body);
    assert!(items.iter().all(|i| i["can_add"] == true), "{:?}", r.body);
    assert_eq!(
        app.count("select count(*) from catalog.titles").await,
        0,
        "поиск каталог не пополняет"
    );

    // добавление: тайтл создан из записи Kitsu, ни Shikimori, ни MAL нет
    let lonely = add(&app, "101").await;
    assert_eq!(
        lonely.status,
        axum::http::StatusCode::CREATED,
        "{:?}",
        lonely.body
    );
    let linked = add(&app, "100").await;
    assert_eq!(
        linked.status,
        axum::http::StatusCode::CREATED,
        "{:?}",
        linked.body
    );
    let ids: Vec<(String, String)> = sqlx::query_as(
        "select provider, external_id from catalog.title_external_ids order by provider, external_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        ids,
        vec![
            ("anilist".to_string(), "9001".to_string()),
            ("kitsu".to_string(), "100".to_string()),
            ("kitsu".to_string(), "101".to_string()),
            ("mal".to_string(), "5001".to_string()),
        ]
    );
    let lonely_title = lonely.body["entry"]["title"]["id"].as_i64().unwrap();
    let (name, visible): (String, bool) = sqlx::query_as(
        "select name_orig, synced_at is not null and not is_hidden from catalog.titles where id = $1",
    )
    .bind(lonely_title)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((name.as_str(), visible), ("Frieren Lonely", true));

    // обновление: у онгоинга без массового обхода серии берутся у его же источника, по его id
    w.lock().unwrap().rows[0].3 = 13;
    let cfg = CatalogConfig {
        refresh_after_secs: 0.0,
        ..CatalogConfig::default()
    };
    let saved = catalog::sync_unbulked_titles(&app.pool, &app.providers, &cfg)
        .await
        .unwrap();
    assert_eq!(
        saved, 1,
        "обновляется только онгоинг (завершённый тайтл не опрашивается)"
    );
    let total: Option<i32> = sqlx::query_scalar(
        "select t.episodes_total from catalog.titles t join catalog.title_external_ids e on e.title_id = t.id
         where e.provider = 'kitsu' and e.external_id = '100'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(total, Some(13));
}
