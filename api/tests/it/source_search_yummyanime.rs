//! Живой поиск по YummyAnime на моке: источник в списке, запрос уходит со страницей и порогом в 3 символа, результат сопоставляется
//! с каталогом и дневником через id Shikimori, запись без перекрёстного id добавить нельзя (источник тайтлы не создаёт).
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    mock::{Mock, Reply},
    shiki::Fixture,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 7731;

fn found() -> String {
    json!({"response": [
        {"anime_id": 111, "title": "Наруто", "year": 2002, "type": {"alias": "tv"},
         "anime_status": {"alias": "released"}, "min_age": {"title": "PG-13"},
         "remote_ids": {"shikimori_id": "20", "myanimelist_id": 20}, "genres": []},
        {"anime_id": 222, "title": "Без связей", "year": 2020, "type": {"alias": "ova"},
         "anime_status": {"alias": "released"}, "remote_ids": {"kp_id": 5}, "genres": []},
        {"anime_id": 333, "title": "Взрослое", "year": 2021, "type": {"alias": "tv"},
         "anime_status": {"alias": "released"}, "remote_ids": {"shikimori_id": "30"},
         "genres": [{"alias": "hentai", "title": "Хентай"}]}
    ]})
    .to_string()
}

async fn app(pool: PgPool, m: &Mock) -> TestApp {
    TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "shikimori,yummyanime"),
            ("YUMMYANIME_BASE_URL", m.url.as_str()),
            ("YUMMYANIME_RPS", "5"),
            ("YUMMYANIME_RPM_API", "120"),
        ],
    )
    .await
}

async fn search(app: &TestApp, q: &str, extra: &str) -> common::Resp {
    app.get(
        &format!("/v1/catalog/source-search?source=yummyanime&q={q}{extra}"),
        TOK_DIARY,
        USER,
    )
    .await
}

fn find(body: &Value, ext: &str) -> Option<Value> {
    body["items"]
        .as_array()?
        .iter()
        .find(|i| i["external_id"] == ext)
        .cloned()
}

#[sqlx::test]
async fn yummyanime_is_listed_and_a_result_is_matched_to_the_catalog_by_the_shikimori_id(
    pool: PgPool,
) {
    let m = Mock::start().await;
    m.on("GET /search", vec![Reply::json(&found())]);
    let app = app(pool, &m).await;
    let id = app
        .seed(&Fixture::new(20, "Naruto", "Наруто", "released"))
        .await;
    app.user_id(USER).await;
    assert_eq!(
        app.post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            USER,
            json!({"title_id": id, "status": "watching", "progress": 2}),
        )
        .await
        .status,
        StatusCode::CREATED
    );

    let sources = app.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    let listed = sources.body["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["code"] == "yummyanime")
        .unwrap_or_else(|| panic!("{:?}", sources.body))
        .clone();
    assert_eq!(listed["name"], "YummyAnime");
    assert_eq!(listed["policy"], "owner_accepted");

    let r = search(&app, "naruto", "").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let hit = find(&r.body, "111").unwrap();
    assert_eq!(hit["title_id"], id);
    assert_eq!(hit["in_diary"], "watching");
    assert_eq!(hit["can_add"], true);
    // запись без id Shikimori и MAL сама в каталог не попадёт
    let lone = find(&r.body, "222").unwrap();
    assert_eq!(lone["can_add"], false);
    assert_eq!(lone["can_add_reason"], "no_creatable_id");
    // хентай по жанру скрыт
    assert!(find(&r.body, "333").is_none(), "{:?}", r.body);

    let seen = m.seen();
    let req = seen.iter().find(|s| s.path == "/search").unwrap();
    assert!(
        req.query.contains("q=naruto")
            && req.query.contains("limit=")
            && req.query.contains("offset=0"),
        "{}",
        req.query
    );
    assert_eq!(
        app.count("select count(*) from catalog.titles").await,
        1,
        "поиск каталог не пополняет"
    );
}

#[sqlx::test]
async fn a_query_shorter_than_three_characters_gets_an_empty_page_without_a_request(pool: PgPool) {
    let m = Mock::start().await;
    m.on("GET /search", vec![Reply::json(&found())]);
    let app = app(pool, &m).await;
    let r = search(&app, "na", "").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["items"].as_array().unwrap().len(), 0);
    assert_eq!(m.count("GET /search"), 0, "сервер такой запрос отвергает");
}
