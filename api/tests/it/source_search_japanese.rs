//! Японское название для источников, ищущих только по нему (Annict), берётся не только у Shikimori: без него резолвером служит Kitsu.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use common::{
    TOK_DIARY, TestApp,
    mock::{Mock, Reply},
};
use serde_json::json;
use sqlx::PgPool;

const USER: i64 = 7751;
const ANNICT: &str = include_str!("../fixtures/providers/annict_works.json");

fn kitsu() -> String {
    json!({"data": [
        {"id": "1", "type": "anime",
         "attributes": {"canonicalTitle": "Solo Leveling Season 2",
                        "titles": {"en_jp": "Ore dake Level Up na Ken: Season 2", "ja_jp": "俺だけレベルアップな件 Season 2"},
                        "subtype": "TV", "status": "finished", "startDate": "2025-01-05", "ageRating": "PG", "nsfw": false}},
        {"id": "2", "type": "anime",
         "attributes": {"canonicalTitle": "Solo Leveling",
                        "titles": {"en_jp": "Ore dake Level Up na Ken", "ja_jp": "俺だけレベルアップな件"},
                        "subtype": "TV", "status": "finished", "startDate": "2024-01-07", "ageRating": "PG", "nsfw": false}}
    ], "included": [], "links": {}})
    .to_string()
}

fn annict_titles(m: &Mock) -> Vec<String> {
    m.seen()
        .iter()
        .filter(|s| s.path == "/v1/works")
        .filter_map(|s| {
            s.query
                .split('&')
                .find_map(|p| p.strip_prefix("filter_title="))
                .map(|t| t.to_string())
        })
        .collect()
}

#[sqlx::test]
async fn without_shikimori_the_japanese_title_for_annict_comes_from_kitsu(pool: PgPool) {
    let m = Mock::start().await;
    m.on("GET /api/edge/anime", vec![Reply::json(&kitsu())])
        .on("GET /v1/works", vec![Reply::json(ANNICT)]);
    let app = TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "kitsu,annict"),
            ("KITSU_BASE_URL", m.url.as_str()),
            ("KITSU_RPS", "5"),
            ("KITSU_RPM_API", "120"),
            ("ANNICT_TOKEN", "test-annict-token"),
            ("ANNICT_BASE_URL", m.url.as_str()),
            ("ANNICT_RPS", "5"),
            ("ANNICT_RPM_API", "600"),
        ],
    )
    .await;
    app.user_id(USER).await;
    let r = app
        .get(
            "/v1/catalog/source-search?source=annict&q=Solo%20Leveling",
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(r.status, axum::http::StatusCode::OK, "{:?}", r.body);
    // самое короткое японское название первого сезона находит все сезоны
    let sent = annict_titles(&m);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(
        sent[0].contains("%E4%BF%BA") && !sent[0].contains("Season") && !sent[0].contains("Solo"),
        "в Annict ушло японское название, а не исходный запрос: {sent:?}"
    );
}
