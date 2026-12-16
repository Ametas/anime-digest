//! Франшиза по связям Kitsu: тайтлы без id Shikimori, AniList и MAL собираются в состав, побочные (пересказ) помечаются, манга отбрасывается.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    extract::{Path, Query, State},
    response::{IntoResponse, Response},
};
use common::{TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 7761;

/// Аниме мока: (id, подзаголовок, вид, дата выхода).
const ANIME: [(&str, &str, &str, &str); 3] = [
    ("100", "Kitsu Saga", "TV", "2024-01-05"),
    ("101", "Kitsu Saga 2", "TV", "2025-01-05"),
    ("102", "Kitsu Saga Recap", "movie", "2024-09-01"),
];

/// Связи: (источник, роль, назначение, тип назначения).
const RELATIONS: [(&str, &str, &str, &str); 7] = [
    ("100", "sequel", "101", "anime"),
    ("100", "summary", "102", "anime"),
    ("100", "adaptation", "900", "manga"),
    ("101", "prequel", "100", "anime"),
    ("102", "full_story", "100", "anime"),
    ("101", "other", "555", "anime"),
    ("555", "other", "101", "anime"),
];

type Hits = Arc<Mutex<Vec<String>>>;

fn row(id: &str) -> Value {
    let (_, name, kind, start) = ANIME.iter().find(|a| a.0 == id).unwrap();
    json!({"id": id, "type": "anime",
        "attributes": {"canonicalTitle": name, "titles": {"en_jp": name}, "subtype": kind, "status": "finished",
                       "startDate": start, "episodeCount": 12, "ageRating": "PG", "nsfw": false},
        "relationships": {"mappings": {"data": []}}})
}

async fn one(State(h): State<Hits>, Path(id): Path<String>) -> Response {
    h.lock().unwrap().push(format!("anime/{id}"));
    axum::Json(json!({"data": row(&id)})).into_response()
}

async fn relations(State(h): State<Hits>, Path(id): Path<String>) -> Response {
    h.lock().unwrap().push(format!("relations/{id}"));
    let mut data = Vec::new();
    let mut included = Vec::new();
    for (i, (_, role, dest, kind)) in RELATIONS.iter().filter(|r| r.0 == id).enumerate() {
        data.push(json!({"id": format!("{id}-{i}"), "type": "mediaRelationships", "attributes": {"role": role},
            "relationships": {"destination": {"data": {"type": kind, "id": dest}}}}));
        if *kind == "anime" && ANIME.iter().any(|a| a.0 == *dest) {
            included.push(row(dest));
        }
    }
    axum::Json(json!({"data": data, "included": included, "links": {}})).into_response()
}

async fn many(State(h): State<Hits>, Query(q): Query<HashMap<String, String>>) -> Response {
    let ids = q.get("filter[id]").cloned().unwrap_or_default();
    h.lock().unwrap().push(format!("many/{ids}"));
    let data: Vec<Value> = ids
        .split(',')
        .filter(|i| ANIME.iter().any(|a| a.0 == *i))
        .map(row)
        .collect();
    axum::Json(json!({"data": data, "included": [], "links": {}})).into_response()
}

async fn start(hits: Hits) -> String {
    let app = Router::new()
        .route("/api/edge/anime", axum::routing::get(many))
        .route("/api/edge/anime/{id}", axum::routing::get(one))
        .route(
            "/api/edge/anime/{id}/media-relationships",
            axum::routing::get(relations),
        )
        .with_state(hits);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[sqlx::test]
async fn a_kitsu_franchise_is_walked_through_relations_without_any_other_source(pool: PgPool) {
    let hits: Hits = Hits::default();
    let url = start(hits.clone()).await;
    let app = TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "kitsu"),
            ("KITSU_BASE_URL", url.as_str()),
            ("KITSU_RPS", "5"),
            ("KITSU_RPM_API", "120"),
        ],
    )
    .await;
    app.user_id(USER).await;
    let r = app
        .get(
            "/v1/catalog/source-franchise?source=kitsu&external_id=101",
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(r.status, axum::http::StatusCode::OK, "{:?}", r.body);
    let items: Vec<(&str, bool)> = r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["external_id"].as_str().unwrap(),
                i["side_story"].as_bool().unwrap(),
            )
        })
        .collect();
    // порядок выхода; пересказ (102) побочный; манга и связь `other` в состав не входят
    assert_eq!(
        items,
        [("100", false), ("102", true), ("101", false)],
        "{}",
        r.body
    );
    // основная история по запросу: без пересказа
    let main = app
        .get(
            "/v1/catalog/source-franchise?source=kitsu&external_id=101&main_only=true",
            TOK_DIARY,
            USER,
        )
        .await
        .body;
    let ids: Vec<&str> = main["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["100", "101"], "{main}");
    let seen = hits.lock().unwrap().clone();
    assert_eq!(
        seen.iter().filter(|s| s.starts_with("relations/")).count(),
        3,
        "по запросу связей на каждого участника, второй показ из кеша: {seen:?}"
    );
}
