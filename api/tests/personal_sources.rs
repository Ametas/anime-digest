//! Источники тайтла и личный приоритет источника: подпись реальных источников, подмена названия, постера и описания записью выбранного источника.
//! Источники замоканы. Нужны DATABASE_URL и TEST_REDIS_URL.

mod common;

use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    mock::{Mock, Reply},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const SHIKI: &str = include_str!("fixtures/providers/shikimori_search.json");
const LIBERTY: &str = include_str!("fixtures/providers/anilibria_search.json");

const USER: i64 = 7951;

async fn app(pool: PgPool, m: &Mock) -> TestApp {
    TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "shikimori,anilibria"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
            ("SHIKIMORI_BASE_URL", m.url.as_str()),
            ("ANILIBRIA_BASE_URL", m.url.as_str()),
            ("SHIKIMORI_RPS", "5"),
            ("SHIKIMORI_RPM_API", "90"),
            ("ANILIBRIA_RPS", "5"),
            ("ANILIBRIA_RPM_API", "120"),
            ("SOURCE_SEARCH_PER_USER_PER_MIN", "100"),
        ],
    )
    .await
}

async fn add(app: &TestApp, source: &str, id: &str) -> common::Resp {
    app.post(
        "/v1/me/diary/entries/from-source",
        TOK_DIARY,
        USER,
        json!({"source": source, "external_id": id}),
    )
    .await
}

async fn prefer(app: &TestApp, source: &str) {
    let r = app
        .put(
            "/v1/me/diary/settings",
            TOK_DIARY,
            USER,
            json!({"list_public": false, "notify_new_episodes": false, "preferred_source": source}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

async fn card(app: &TestApp, title: i64) -> Value {
    let r = app
        .get(&format!("/v1/catalog/titles/{title}"), TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["title"].clone()
}

fn codes(sources: &Value) -> Vec<String> {
    sources
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["code"].as_str().unwrap().to_string())
        .collect()
}

/// Тайтл, добавленный из Shikimori и затем из AniLiberty: записи обоих источников есть, у AniLiberty подменяем данные известными значениями.
async fn two_source_title(pool: PgPool) -> (TestApp, i64) {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)])
        .on("GET /anime/releases/list", vec![Reply::json(LIBERTY)]);
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let first = add(&app, "shikimori", "52299").await;
    let title = first.body["entry"]["title"]["id"].as_i64().unwrap();
    let second = add(&app, "anilibria", "9600").await;
    assert_eq!(
        second.body["entry"]["title"]["id"], title,
        "{:?}",
        second.body
    );
    // запись AniLiberty с узнаваемыми данными
    sqlx::query(
        "update catalog.source_records set payload = jsonb_set(jsonb_set(jsonb_set(jsonb_set(payload,
             '{names}', $2::jsonb), '{poster_url}', '\"https://example.test/liberty.jpg\"'), '{description}', '\"Описание AniLiberty\"'), '{provider}', '\"anilibria\"')
         where provider = 'anilibria' and title_id = $1",
    )
    .bind(title)
    .bind(json!([
        {"name": "Имя из AniLiberty", "kind": "main", "lang": "ru"},
        {"name": "Liberty Orig", "kind": "orig"}
    ]))
    .execute(&app.pool)
    .await
    .unwrap();
    (app, title)
}

#[sqlx::test]
async fn the_card_and_entries_name_the_real_sources_of_the_title(pool: PgPool) {
    let (app, title) = two_source_title(pool).await;
    let c = card(&app, title).await;
    assert_eq!(codes(&c["sources"]), ["shikimori", "anilibria"], "{c}");
    assert_eq!(c["sources"][1]["name"], "AniLiberty");
    // запись дневника и списки несут те же источники
    let e = app
        .get(&format!("/v1/me/diary/entries/{title}"), TOK_DIARY, USER)
        .await;
    assert_eq!(
        codes(&e.body["title"]["sources"]),
        ["shikimori", "anilibria"]
    );
    let l = app.get("/v1/me/diary/entries", TOK_DIARY, USER).await;
    assert_eq!(
        codes(&l.body["items"][0]["title"]["sources"]),
        ["shikimori", "anilibria"]
    );
    let g = app.get("/v1/me/diary/groups", TOK_DIARY, USER).await;
    assert_eq!(
        codes(&g.body["items"][0]["entry"]["title"]["sources"]),
        ["shikimori", "anilibria"]
    );
    // источник, не допущенный политикой или выключенный, не называется
    let m2 = Mock::start().await;
    let app2 = TestApp::with_vars(
        app.pool.clone(),
        &[
            ("CATALOG_PROVIDERS", "shikimori"),
            ("SHIKIMORI_BASE_URL", m2.url.as_str()),
        ],
    )
    .await;
    let c2 = app2
        .get(&format!("/v1/catalog/titles/{title}"), TOK_DIARY, USER)
        .await
        .body["title"]
        .clone();
    assert_eq!(codes(&c2["sources"]), ["shikimori"], "{c2}");
}

#[sqlx::test]
async fn the_preferred_source_replaces_name_poster_and_description_everywhere_and_can_be_reset(
    pool: PgPool,
) {
    let (app, title) = two_source_title(pool).await;
    let before = card(&app, title).await;
    prefer(&app, "anilibria").await;
    let c = card(&app, title).await;
    assert_eq!(c["name"], "Имя из AniLiberty", "{c}");
    assert_eq!(c["name_orig"], "Liberty Orig");
    assert_eq!(c["poster_url"], "https://example.test/liberty.jpg");
    assert_eq!(c["description"], "Описание AniLiberty");
    // каталог не изменился
    let stored: String =
        sqlx::query_scalar("select coalesce(name_ru, name_orig) from catalog.titles where id = $1")
            .bind(title)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(stored, before["name"].as_str().unwrap());
    // запись, список, группированный список и экран франшизы показывают то же
    let e = app
        .get(&format!("/v1/me/diary/entries/{title}"), TOK_DIARY, USER)
        .await;
    assert_eq!(e.body["title"]["name"], "Имя из AniLiberty");
    let l = app.get("/v1/me/diary/entries", TOK_DIARY, USER).await;
    assert_eq!(
        l.body["items"][0]["title"]["poster_url"],
        "https://example.test/liberty.jpg"
    );
    let g = app.get("/v1/me/diary/groups", TOK_DIARY, USER).await;
    assert_eq!(
        g.body["items"][0]["entry"]["title"]["name"],
        "Имя из AniLiberty"
    );
    // сброс возвращает общий приоритет каталога
    prefer(&app, "").await;
    assert_eq!(card(&app, title).await["name"], before["name"]);
}

#[sqlx::test]
async fn a_title_without_a_record_of_the_preferred_source_keeps_the_common_values(pool: PgPool) {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)]);
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let title = add(&app, "shikimori", "52299").await.body["entry"]["title"]["id"]
        .as_i64()
        .unwrap();
    let before = card(&app, title).await;
    prefer(&app, "anilibria").await;
    let c = card(&app, title).await;
    assert_eq!(
        (
            c["name"].clone(),
            c["poster_url"].clone(),
            c["description"].clone()
        ),
        (
            before["name"].clone(),
            before["poster_url"].clone(),
            before["description"].clone()
        ),
        "у тайтла нет записи AniLiberty: общие значения"
    );
    assert_eq!(codes(&c["sources"]), ["shikimori"]);
}

#[sqlx::test]
async fn the_poster_of_a_source_without_image_rights_is_not_substituted(pool: PgPool) {
    let (app, title) = two_source_title(pool).await;
    prefer(&app, "anilibria").await;
    // политика источника запрещает показ изображений: имя подменяется, постер остаётся общим
    let m = Mock::start().await;
    let app2 = TestApp::with_vars(
        app.pool.clone(),
        &[
            ("CATALOG_PROVIDERS", "shikimori,anilibria"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
            ("SHIKIMORI_BASE_URL", m.url.as_str()),
            ("ANILIBRIA_BASE_URL", m.url.as_str()),
            ("ANILIBRIA_IMAGES", "none"),
        ],
    )
    .await;
    let c = app2
        .get(&format!("/v1/catalog/titles/{title}"), TOK_DIARY, USER)
        .await
        .body["title"]
        .clone();
    assert_eq!(c["name"], "Имя из AniLiberty");
    assert_ne!(c["poster_url"], "https://example.test/liberty.jpg", "{c}");
}
