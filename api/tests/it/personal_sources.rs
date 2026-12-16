//! Источники тайтла и личный приоритет источника: подпись реальных источников, подмена названия, постера и описания записью выбранного источника.
//! Источники замоканы. Нужны DATABASE_URL и TEST_REDIS_URL.

use crate::common;

use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    mock::{Mock, Reply},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const SHIKI: &str = include_str!("../fixtures/providers/shikimori_search.json");
const LIBERTY: &str = include_str!("../fixtures/providers/anilibria_search.json");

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
    assert_eq!(before["score"], 8.14, "общая оценка — Shikimori");
    prefer(&app, "anilibria").await;
    let c = card(&app, title).await;
    assert_eq!(c["name"], "Имя из AniLiberty", "{c}");
    assert_eq!(c["score"], 9.49, "оценка выбранного источника, не общая");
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
    assert_eq!(e.body["title"]["score"], 9.49);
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
    let reset = card(&app, title).await;
    assert_eq!(reset["name"], before["name"]);
    assert_eq!(reset["score"], 8.14);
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

// ---------- источник конкретного тайтла ----------

async fn put_title_source(app: &TestApp, title: i64, source: Value) -> common::Resp {
    app.put(
        &format!("/v1/me/diary/titles/{title}/source"),
        TOK_DIARY,
        USER,
        json!({ "source": source }),
    )
    .await
}

#[sqlx::test]
async fn the_choice_in_a_card_applies_to_that_title_only_and_beats_the_global_one(pool: PgPool) {
    let (app, title) = two_source_title(pool).await;
    // второй тайтл с теми же двумя источниками: выбор в первом его не меняет
    let other = app
        .seed(&common::shiki::Fixture::new(
            1,
            "Other",
            "Другой",
            "released",
        ))
        .await;
    sqlx::query(
        "insert into catalog.source_records (provider, media_type, external_id, title_id, payload, payload_hash)
         select provider, media_type, 'other-' || provider, $2, payload, 'h' from catalog.source_records where title_id = $1",
    )
    .bind(title)
    .bind(other)
    .execute(&app.pool)
    .await
    .unwrap();
    let before = card(&app, title).await["name"].clone();
    let r = put_title_source(&app, title, json!("anilibria")).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["source"], "anilibria");
    assert_eq!(
        card(&app, title).await["name"],
        "Имя из AniLiberty",
        "у выбранного тайтла — имя источника"
    );
    // у другого тайтла остался общий приоритет
    let other_card = app
        .get(&format!("/v1/catalog/titles/{other}"), TOK_DIARY, USER)
        .await;
    assert_ne!(other_card.body["title"]["name"], "Имя из AniLiberty");
    // общий выбор в настройках не затирает выбор тайтла, а сброс возвращает общий
    prefer(&app, "shikimori").await;
    assert_eq!(card(&app, title).await["name"], "Имя из AniLiberty");
    let reset = put_title_source(&app, title, Value::Null).await;
    assert_eq!(reset.status, StatusCode::OK);
    assert_eq!(reset.body["source"], Value::Null);
    assert_eq!(card(&app, title).await["name"], before);
    // недопущенный источник и скрытый/несуществующий тайтл — 404 без подробностей
    assert_eq!(
        put_title_source(&app, title, json!("mal")).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put_title_source(&app, 999_999, json!("anilibria"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn after_a_choice_the_api_offers_the_franchise_and_applies_it_only_on_request(pool: PgPool) {
    let (app, title) = two_source_title(pool).await;
    let sibling = app
        .seed(&common::shiki::Fixture::new(
            2,
            "Season 2",
            "Сезон 2",
            "released",
        ))
        .await;
    let lonely = app
        .seed(&common::shiki::Fixture::new(
            3,
            "Lonely",
            "Одинокий",
            "released",
        ))
        .await;
    for t in [sibling, lonely] {
        sqlx::query(
            "insert into catalog.source_records (provider, media_type, external_id, title_id, payload, payload_hash)
             select 'anilibria', 'anime', 'sib-' || $2::text, $2, payload, 'h' from catalog.source_records where title_id = $1 and provider = 'anilibria'",
        )
        .bind(title)
        .bind(t)
        .execute(&app.pool)
        .await
        .unwrap();
    }
    // франшиза из двух сезонов; одинокий тайтл вне её
    let fr: i64 = sqlx::query_scalar("insert into catalog.franchises default values returning id")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    for t in [title, sibling] {
        sqlx::query(
            "insert into catalog.franchise_titles (title_id, franchise_id) values ($1, $2)
             on conflict (title_id) do update set franchise_id = excluded.franchise_id",
        )
        .bind(t)
        .bind(fr)
        .execute(&app.pool)
        .await
        .unwrap();
    }
    let r = put_title_source(&app, title, json!("anilibria")).await;
    assert_eq!(
        r.body["franchise"],
        json!({"id": fr, "titles": 1}),
        "{:?}",
        r.body
    );
    // сам вызов выбора франшизу не трогает
    let n: i64 = sqlx::query_scalar("select count(*) from diary.title_source_prefs")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
    // согласие человека: применить ко всей франшизе
    let all = app
        .put(
            &format!("/v1/me/diary/franchises/{fr}/source"),
            TOK_DIARY,
            USER,
            json!({"source": "anilibria"}),
        )
        .await;
    assert_eq!(all.status, StatusCode::OK, "{:?}", all.body);
    assert_eq!(all.body["updated"], 2);
    // повтор не плодит строк и больше не предлагает франшизу
    let again = put_title_source(&app, title, json!("anilibria")).await;
    assert_eq!(again.body["franchise"], Value::Null, "{:?}", again.body);
    // у тайтла без франшизы предложения нет; у франшизы без записей источника — тоже
    assert_eq!(
        put_title_source(&app, lonely, json!("anilibria"))
            .await
            .body["franchise"],
        Value::Null
    );
    let none = app
        .put(
            &format!("/v1/me/diary/franchises/{fr}/source"),
            TOK_DIARY,
            USER,
            json!({"source": "mal"}),
        )
        .await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    // сброс у всей франшизы
    let reset = app
        .put(
            &format!("/v1/me/diary/franchises/{fr}/source"),
            TOK_DIARY,
            USER,
            json!({"source": null}),
        )
        .await;
    assert_eq!(reset.body["updated"], 2);
    assert_eq!(
        app.put(
            "/v1/me/diary/franchises/999999/source",
            TOK_DIARY,
            USER,
            json!({"source": "anilibria"})
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
}

// ---------- выбор источника подтягивает данные тайтла ----------

#[sqlx::test]
async fn choosing_a_source_fetches_the_title_from_it_when_the_catalog_has_no_record(pool: PgPool) {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)])
        .on("GET /app/search/releases", vec![Reply::json(LIBERTY)])
        .on("GET /anime/releases/list", vec![Reply::json(LIBERTY)]);
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let first = add(&app, "shikimori", "52299").await;
    let title = first.body["entry"]["title"]["id"].as_i64().unwrap();
    let before: i64 = sqlx::query_scalar("select count(*) from catalog.source_records where title_id = $1 and provider = 'anilibria'")
        .bind(title)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(before, 0, "у тайтла только Shikimori");
    let r = put_title_source(&app, title, json!("anilibria")).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["has_data"], true, "{:?}", r.body);
    let after: i64 = sqlx::query_scalar("select count(*) from catalog.source_records where title_id = $1 and provider = 'anilibria'")
        .bind(title)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        after, 1,
        "запись AniLiberty подтянута и слита в тот же тайтл"
    );
    let c = card(&app, title).await;
    assert_eq!(c["chosen_source"], "anilibria");
    assert!(
        codes(&c["sources"]).contains(&"anilibria".to_string()),
        "{c}"
    );
    // повторный выбор не плодит записей и поисков
    assert_eq!(
        put_title_source(&app, title, json!("anilibria")).await.body["has_data"],
        true
    );
}

#[sqlx::test]
async fn a_source_that_does_not_know_the_title_keeps_the_choice_but_says_there_is_no_data(
    pool: PgPool,
) {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)])
        .on("GET /app/search/releases", vec![Reply::json("[]")]);
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let title = add(&app, "shikimori", "52299").await.body["entry"]["title"]["id"]
        .as_i64()
        .unwrap();
    let r = put_title_source(&app, title, json!("anilibria")).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (r.body["source"].as_str(), r.body["has_data"].as_bool()),
        (Some("anilibria"), Some(false))
    );
    assert_eq!(
        card(&app, title).await["chosen_source"],
        "anilibria",
        "выбор сохранён"
    );
}

#[sqlx::test]
async fn a_title_added_from_a_source_search_keeps_that_source_for_the_person(pool: PgPool) {
    let (app, title) = two_source_title(pool).await;
    // первый человек искал у Shikimori (источник по умолчанию) и ничего не закреплял
    assert_eq!(
        app.count("select count(*) from diary.title_source_prefs")
            .await,
        0
    );
    // второй искал у AniLiberty: у него источник этого тайтла — AniLiberty, у первого прежний
    let other = USER + 1;
    let other_id = app.user_id(other).await;
    let r = app
        .post(
            "/v1/me/diary/entries/from-source",
            TOK_DIARY,
            other,
            json!({"source": "anilibria", "external_id": "9600"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let pref: Option<String> = sqlx::query_scalar(
        "select source from diary.title_source_prefs where user_id = $1 and title_id = $2",
    )
    .bind(other_id)
    .bind(title)
    .fetch_optional(&app.pool)
    .await
    .unwrap();
    assert_eq!(pref.as_deref(), Some("anilibria"));
    let c = app
        .get(&format!("/v1/catalog/titles/{title}"), TOK_DIARY, other)
        .await;
    // данные тайтла у второго — из AniLiberty (оценка зрителей сайта), у первого — общие (Shikimori)
    assert_eq!(c.body["title"]["score"], 9.49, "{:?}", c.body);
    assert_eq!(
        c.body["title"]["chosen_source"], "anilibria",
        "{:?}",
        c.body
    );
    assert_eq!(card(&app, title).await["score"], 8.14);
    // повторное добавление уже имеющейся записи выбор не трогает
    let again = app
        .post(
            "/v1/me/diary/entries/from-source",
            TOK_DIARY,
            USER,
            json!({"source": "anilibria", "external_id": "9600"}),
        )
        .await;
    assert!(again.status.is_success(), "{:?}", again.body);
    assert_eq!(
        app.count("select count(*) from diary.title_source_prefs")
            .await,
        1
    );
}
