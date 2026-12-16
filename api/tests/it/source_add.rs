//! Карточка результата живого поиска и добавление из источника: сопоставление без дублей, происхождение, минимальные данные, лимит тарифа,
//! 18+, японские тайтлы, подписка на озвучку предлагается только там, где она есть. Источники замоканы. Нужны DATABASE_URL и TEST_REDIS_URL.

use crate::common;

use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    mock::{Mock, Reply},
    shiki::Fixture,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const SHIKI: &str = include_str!("../fixtures/providers/shikimori_search.json");
const ANILIST: &str = include_str!("../fixtures/providers/anilist_search.json");
const LIBERTY: &str = include_str!("../fixtures/providers/anilibria_search.json");

const USER: i64 = 7801;
const ALL: &str = "shikimori,anilist,anilibria";

async fn mock() -> Mock {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)])
        .on("GET /anime/releases/list", vec![Reply::json(LIBERTY)])
        .on("GET /app/search/releases", vec![Reply::json(LIBERTY)])
        .on("POST /", vec![Reply::json(ANILIST)]);
    m
}

async fn app(pool: PgPool, m: &Mock, extra: &[(&str, &str)]) -> TestApp {
    let mut vars: Vec<(&str, &str)> = vec![
        ("SHIKIMORI_BASE_URL", m.url.as_str()),
        ("ANILIST_BASE_URL", m.url.as_str()),
        ("ANILIBRIA_BASE_URL", m.url.as_str()),
        ("SHIKIMORI_RPS", "5"),
        ("SHIKIMORI_RPM_API", "90"),
        ("ANILIST_RPS", "2"),
        ("ANILIST_RPM_API", "90"),
        ("ANILIBRIA_RPS", "5"),
        ("ANILIBRIA_RPM_API", "120"),
        ("SOURCE_SEARCH_PER_USER_PER_MIN", "100"),
    ];
    vars.extend_from_slice(extra);
    TestApp::with_vars(pool, &vars).await
}

fn dev(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut v = vec![
        ("CATALOG_PROVIDERS", ALL),
        ("CATALOG_ALLOW_UNCONFIRMED", "true"),
    ];
    v.extend_from_slice(extra);
    v
}

async fn add(app: &TestApp, source: &str, id: &str, extra: Value) -> common::Resp {
    let mut body = json!({"source": source, "external_id": id});
    if let (Some(b), Some(e)) = (body.as_object_mut(), extra.as_object()) {
        b.extend(e.clone());
    }
    app.post("/v1/me/diary/entries/from-source", TOK_DIARY, USER, body)
        .await
}

async fn count(app: &TestApp, sql: &'static str) -> i64 {
    app.count(sql).await
}

fn requests(m: &Mock, path: &str) -> usize {
    m.seen().iter().filter(|s| s.path == path).count()
}

// ---------- добавление ----------

#[sqlx::test]
async fn adding_a_search_result_creates_the_title_the_entry_and_the_provenance(pool: PgPool) {
    let m = mock().await;
    let app = app(pool.clone(), &m, &[]).await;
    app.user_id(USER).await;
    let r = add(
        &app,
        "shikimori",
        "52299",
        json!({"status": "watching", "progress": 2}),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["created"], true);
    assert_eq!(r.body["entry"]["status"], "watching");
    let title_id = r.body["entry"]["title"]["id"].as_i64().unwrap();
    assert_eq!(
        r.body["entry"]["title"]["name_orig"],
        "Ore dake Level Up na Ken"
    );

    // происхождение: источник, идентификатор, время; идентификатор MAL пришёл по перекрёстной ссылке
    let origins: Vec<(String, String, String)> = sqlx::query_as(
        "select provider, external_id, origin from catalog.title_external_ids where title_id = $1 order by provider",
    )
    .bind(title_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        origins,
        vec![
            ("mal".into(), "52299".into(), "crossref".into()),
            ("shikimori".into(), "52299".into(), "diary_add".into()),
        ]
    );
    let stored: (String, String) = sqlx::query_as(
        "select provider, external_id from catalog.source_records where title_id = $1",
    )
    .bind(title_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, ("shikimori".into(), "52299".into()));
    // в каталог попал только добавленный тайтл, а не вся страница результатов (в фикстуре их три)
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 1);

    // событие и журнал называют источник; поле source по-прежнему «api»
    let ev: (String, String) = sqlx::query_as(
        "select payload->'data'->>'provider', payload->'data'->>'source' from hub.outbox where topic = 'diary.entry_added'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ev, ("shikimori".into(), "api".into()));
    let journal: Option<String> =
        sqlx::query_scalar("select payload->>'provider' from diary.events where kind = 'added'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(journal.as_deref(), Some("shikimori"));

    // повтор идемпотентен: запись не дублируется, событие одно
    let again = add(&app, "shikimori", "52299", json!({})).await;
    assert_eq!(
        (again.status, again.body["created"].clone()),
        (StatusCode::OK, json!(false))
    );
    assert_eq!(count(&app, "select count(*) from diary.entries").await, 1);
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 1);
    assert_eq!(app.events("diary.entry_added").await, 1);
    // обычное добавление по id остаётся без поля provider
    let t2 = app
        .seed(&Fixture::new(5, "Other", "Другое", "released"))
        .await;
    app.post(
        "/v1/me/diary/entries",
        TOK_DIARY,
        USER,
        json!({"title_id": t2}),
    )
    .await;
    let plain: Option<String> = sqlx::query_scalar(
        "select payload->'data'->>'provider' from hub.outbox where topic = 'diary.entry_added' and payload->'data'->>'title_id' = $1",
    )
    .bind(t2.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(plain.is_none());
}

#[sqlx::test]
async fn the_same_title_from_different_sources_never_makes_a_duplicate(pool: PgPool) {
    let m = mock().await;
    let app = app(pool.clone(), &m, &dev(&[])).await;
    app.user_id(USER).await;
    let a = add(&app, "shikimori", "52299", json!({})).await;
    assert_eq!(a.status, StatusCode::CREATED, "{:?}", a.body);
    let title = a.body["entry"]["title"]["id"].as_i64().unwrap();
    // тот же тайтл у AniList (перекрёстный idMal) и у AniLiberty (перекрёстный shikimori.id)
    let b = add(&app, "anilist", "151807", json!({})).await;
    let c = add(&app, "anilibria", "9600", json!({})).await;
    for r in [&b, &c] {
        assert_eq!(r.status, StatusCode::OK, "запись уже есть: {:?}", r.body);
        assert_eq!(r.body["created"], false);
        assert_eq!(r.body["entry"]["title"]["id"], title);
    }
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 1);
    assert_eq!(count(&app, "select count(*) from diary.entries").await, 1);
    // идентификаторы всех трёх источников привязаны к одному тайтлу
    let providers: Vec<String> = sqlx::query_scalar(
        "select provider from catalog.title_external_ids where title_id = $1 order by provider",
    )
    .bind(title)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(providers, ["anilibria", "anilist", "mal", "shikimori"]);
}

#[sqlx::test]
async fn a_source_that_cannot_create_titles_adds_through_a_cross_id_and_never_makes_a_second_title(
    pool: PgPool,
) {
    let m = mock().await;
    let app = app(pool.clone(), &m, &dev(&[])).await;
    app.user_id(USER).await;
    // AniLiberty первой: тайтл создаётся записью Shikimori по перекрёстному id, затем к нему привязывается AniLiberty
    let r = add(&app, "anilibria", "9600", json!({})).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let title = r.body["entry"]["title"]["id"].as_i64().unwrap();
    assert_eq!(
        r.body["entry"]["title"]["name"],
        "Поднятие уровня в одиночку"
    );
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 1);
    let providers: Vec<String> = sqlx::query_scalar(
        "select provider from catalog.title_external_ids where title_id = $1 order by provider",
    )
    .bind(title)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(providers, ["anilibria", "mal", "shikimori"]);
    // та же запись через Shikimori после этого дубля не создаёт
    let again = add(&app, "shikimori", "52299", json!({})).await;
    assert_eq!(again.body["entry"]["title"]["id"], title);
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 1);
}

#[sqlx::test]
async fn adding_is_refused_when_the_source_gives_no_way_to_store_the_title(pool: PgPool) {
    let m = mock().await;
    // только AniLiberty, которому создание запрещено: создающего источника нет
    let only = app(
        pool.clone(),
        &m,
        &[
            ("CATALOG_PROVIDERS", "anilibria"),
            ("ANILIBRIA_STATUS", "confirmed"),
            ("ANILIBRIA_CAN_CREATE", "false"),
        ],
    )
    .await;
    only.user_id(USER).await;
    let r = add(&only, "anilibria", "9600", json!({})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert!(
        r.body["detail"]
            .as_str()
            .unwrap()
            .contains("no_creatable_id")
    );
    // STORE_ON_ADD=false: нового тайтла из источника не сохранить, а уже известный добавить можно, не сохраняя ничего от источника
    let ns = app(pool.clone(), &m, &[("SHIKIMORI_STORE_ON_ADD", "false")]).await;
    ns.user_id(USER).await;
    let r = add(&ns, "shikimori", "52299", json!({})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert!(
        r.body["detail"]
            .as_str()
            .unwrap()
            .contains("store_on_add_disabled")
    );
    assert_eq!(count(&ns, "select count(*) from catalog.titles").await, 0);
    let known = ns
        .seed(&Fixture::new(52299, "Known", "Известный", "released"))
        .await;
    let before = count(&ns, "select count(*) from catalog.source_records").await;
    let ok = add(&ns, "shikimori", "52299", json!({})).await;
    assert_eq!(ok.status, StatusCode::CREATED, "{:?}", ok.body);
    assert_eq!(ok.body["entry"]["title"]["id"], known);
    assert_eq!(
        count(&ns, "select count(*) from catalog.source_records").await,
        before,
        "источнику запретили хранение: его запись не сохраняется"
    );
}

// ---------- 18+ ----------

#[sqlx::test]
async fn adult_titles_cannot_be_added_in_any_combination(pool: PgPool) {
    // Shikimori: 52299 помечен rx; AniList: нет флага вовсе у 151807 и 18+ у 184694
    let mut doc: Value = serde_json::from_str(SHIKI).unwrap();
    doc["data"]["animes"][0]["rating"] = json!("rx");
    let mut al: Value = serde_json::from_str(ANILIST).unwrap();
    al["data"]["Page"]["media"][0]
        .as_object_mut()
        .unwrap()
        .remove("isAdult");
    al["data"]["Page"]["media"][1]["isAdult"] = json!(true);
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(&doc.to_string())])
        .on("POST /", vec![Reply::json(&al.to_string())]);
    let app = app(pool.clone(), &m, &dev(&[])).await;
    app.user_id(USER).await;
    for (src, id) in [
        ("shikimori", "52299"),
        ("anilist", "151807"),
        ("anilist", "184694"),
    ] {
        let r = add(&app, src, id, json!({})).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{src}/{id}: {:?}", r.body);
    }
    assert_eq!(
        count(&app, "select count(*) from catalog.titles").await,
        0,
        "ничего не принято"
    );
    assert_eq!(count(&app, "select count(*) from diary.entries").await, 0);
    // каталог уже знает тайтл как 18+ (его пометил другой источник): добавление через безобидную запись другого источника тоже закрыто
    let m2 = mock().await;
    let app2 = self::app(pool, &m2, &dev(&[])).await;
    app2.user_id(USER).await;
    app2.seed(&Fixture::new(52299, "Hidden", "Скрытый", "released").rating("rx"))
        .await;
    let r = add(&app2, "anilist", "151807", json!({})).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    let card = app2
        .get("/v1/catalog/source-titles/anilist/151807", TOK_DIARY, USER)
        .await;
    assert_eq!(card.status, StatusCode::NOT_FOUND);
}

// ---------- лимит тарифа ----------

#[sqlx::test]
async fn the_plan_limit_is_checked_before_the_title_is_stored(pool: PgPool) {
    let m = mock().await;
    let app = app(pool.clone(), &m, &[]).await;
    let uid = app.user_id(USER).await;
    sqlx::query("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit) values ($1, 'diary.max_entries', true, 1)")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    let first = add(&app, "shikimori", "52299", json!({})).await;
    assert_eq!(first.status, StatusCode::CREATED, "{:?}", first.body);
    let titles = count(&app, "select count(*) from catalog.titles").await;
    let over = add(&app, "shikimori", "59841", json!({})).await;
    assert_eq!(
        over.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        over.body
    );
    assert_eq!(over.code(), "limit_exceeded");
    assert_eq!(
        count(&app, "select count(*) from catalog.titles").await,
        titles,
        "тайтл, не поместившийся в дневник, в каталог не попал"
    );
    // уже добавленный тайтл при полном лимите идемпотентен
    let again = add(&app, "shikimori", "52299", json!({})).await;
    assert_eq!(again.status, StatusCode::OK, "{:?}", again.body);
}

// ---------- японские тайтлы ----------

#[sqlx::test]
async fn a_japanese_title_without_a_russian_name_is_added_and_found_by_japanese_and_romaji(
    pool: PgPool,
) {
    // у источника только японское написание и ромадзи, русского названия нет
    let al = json!({"data": {"Page": {"pageInfo": {"hasNextPage": false}, "media": [{
        "id": 777, "idMal": null,
        "title": {"romaji": "Shingeki no Kyojin", "english": null, "native": "進撃の巨人"},
        "synonyms": [], "format": "TV", "status": "FINISHED", "episodes": 25, "duration": 24,
        "isAdult": false, "genres": ["Action"], "seasonYear": 2013,
        "startDate": {"year": 2013, "month": 4, "day": 7}, "averageScore": 84, "popularity": 1000,
        "description": "d", "coverImage": {"large": "https://example.test/p.png"},
        "nextAiringEpisode": null, "siteUrl": "https://anilist.co/anime/777"
    }]}}});
    let m = Mock::start().await;
    m.on("POST /", vec![Reply::json(&al.to_string())]);
    let app = app(pool.clone(), &m, &dev(&[])).await;
    let uid = app.user_id(USER).await;
    sqlx::query("update hub.users set language = 'ru' where id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    let hit = app
        .get(
            "/v1/catalog/source-search?source=anilist&q=Shingeki",
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(
        hit.body["items"][0]["display_name"], "Shingeki no Kyojin",
        "ромадзи, а не пустота"
    );
    let r = add(&app, "anilist", "777", json!({})).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let row: (String, Option<String>) =
        sqlx::query_as("select name_orig, name_ru from catalog.titles where id = $1")
            .bind(r.body["entry"]["title"]["id"].as_i64().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        row,
        ("Shingeki no Kyojin".to_string(), None),
        "русского названия может не быть"
    );
    // и по японскому, и по ромадзи тайтл находится в каталоге
    for q in ["進撃の巨人", "shingeki no kyojin", "shingeki"] {
        let r = app
            .get(
                &format!(
                    "/v1/catalog/search?q={}",
                    q.bytes().map(|b| format!("%{b:02X}")).collect::<String>()
                ),
                TOK_DIARY,
                USER,
            )
            .await;
        assert_eq!(
            r.body["items"].as_array().unwrap().len(),
            1,
            "«{q}»: {:?}",
            r.body
        );
    }
    // подписки на озвучку у такого тайтла нет и предлагать её нельзя
    let card = app
        .get("/v1/catalog/source-titles/anilist/777", TOK_DIARY, USER)
        .await;
    assert_eq!(card.body["dub_subscription_available"], false);
}

#[sqlx::test]
async fn dub_subscription_is_offered_only_where_it_exists(pool: PgPool) {
    let m = mock().await;
    // по умолчанию функция выключена: нигде не предлагается
    let off = app(pool.clone(), &m, &dev(&[])).await;
    off.user_id(USER).await;
    let r = off
        .get(
            "/v1/catalog/source-search?source=anilibria&q=solo",
            TOK_DIARY,
            USER,
        )
        .await;
    assert!(
        r.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["dub_subscription_available"] == false)
    );

    // включена и AniLiberty допущена: есть у её записей и у тайтлов, которые она знает; у остальных нет
    let on = app(pool, &m, &dev(&[("DUB_SUBSCRIPTIONS_ENABLED", "true")])).await;
    on.user_id(USER).await;
    let lib = on
        .get(
            "/v1/catalog/source-search?source=anilibria&q=solo",
            TOK_DIARY,
            USER,
        )
        .await;
    assert!(lib.body["items"][0]["dub_subscription_available"] == true);
    let al = on
        .get(
            "/v1/catalog/source-search?source=anilist&q=solo",
            TOK_DIARY,
            USER,
        )
        .await;
    assert!(
        al.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["dub_subscription_available"] == false),
        "тайтл ещё не связан с AniLiberty"
    );
    add(&on, "anilibria", "9600", json!({})).await;
    let al = on
        .get(
            "/v1/catalog/source-search?source=anilist&q=solo%202",
            TOK_DIARY,
            USER,
        )
        .await;
    let known = al.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["external_id"] == "151807")
        .unwrap();
    assert_eq!(
        known["dub_subscription_available"], true,
        "после привязки AniLiberty подписка возможна: {known}"
    );
    let other = al.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["external_id"] == "184694")
        .unwrap();
    assert_eq!(other["dub_subscription_available"], false);
}

// ---------- карточка ----------

#[sqlx::test]
async fn the_source_card_writes_nothing_and_uses_the_search_cache(pool: PgPool) {
    let m = mock().await;
    let app = app(pool, &m, &[]).await;
    app.user_id(USER).await;
    let page = app
        .get(
            "/v1/catalog/source-search?source=shikimori&q=solo",
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(page.body["status"], "ok");
    let requests_after_search = requests(&m, "/api/graphql");
    let card = app
        .get("/v1/catalog/source-titles/shikimori/52299", TOK_DIARY, USER)
        .await;
    assert_eq!(card.status, StatusCode::OK, "{:?}", card.body);
    assert_eq!(
        requests(&m, "/api/graphql"),
        requests_after_search,
        "запись из кеша поиска, источник не тронут"
    );
    for k in [
        "source",
        "external_id",
        "display_name",
        "names",
        "kind",
        "release_status",
        "year",
        "episodes_total",
        "episodes_aired",
        "duration_min",
        "score",
        "description",
        "genres",
        "age_rating",
        "image_url",
        "url",
        "title_id",
        "in_diary",
        "can_add",
        "can_add_reason",
        "dub_subscription_available",
        "attribution",
        "group_key",
    ] {
        assert!(card.body.get(k).is_some(), "нет поля {k}");
    }
    assert_eq!(card.body["can_add"], true);
    assert!(
        card.body["genres"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g == "Экшен"),
        "жанры на языке профиля: {}",
        card.body["genres"]
    );
    assert!(!card.body.to_string().to_lowercase().contains("torrent"));
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 0);
    assert_eq!(
        count(&app, "select count(*) from catalog.source_records").await,
        0
    );

    // вне кеша карточка спрашивает источник по идентификатору (ровно один запрос)
    let card = app
        .get("/v1/catalog/source-titles/shikimori/59841", TOK_DIARY, USER)
        .await;
    assert_eq!(card.status, StatusCode::OK);
    // нет такого тайтла у источника → 404; источник не допущен → 404
    assert_eq!(
        app.get(
            "/v1/catalog/source-titles/shikimori/424242",
            TOK_DIARY,
            USER
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get("/v1/catalog/source-titles/anilist/151807", TOK_DIARY, USER)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn source_failures_and_the_quota_are_reported_as_problems_for_a_single_title(pool: PgPool) {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::status(500)]);
    let app = app(pool.clone(), &m, &[]).await;
    app.user_id(USER).await;
    let r = app
        .get("/v1/catalog/source-titles/shikimori/1", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{:?}", r.body);
    assert_eq!(r.code(), "source_unavailable");
    let add = add(&app, "shikimori", "1", json!({})).await;
    assert_eq!(add.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 0);

    let m2 = Mock::start().await;
    m2.on("POST /api/graphql", vec![Reply::json(SHIKI)]);
    let quota = self::app(pool, &m2, &[("SOURCE_LOOKUP_PER_USER_PER_MIN", "1")]).await;
    quota.user_id(USER).await;
    let ok = quota
        .get("/v1/catalog/source-titles/shikimori/52299", TOK_DIARY, USER)
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
    let limited = quota
        .get("/v1/catalog/source-titles/shikimori/59841", TOK_DIARY, USER)
        .await;
    assert_eq!(
        limited.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        limited.body
    );
    assert!(limited.headers.get("retry-after").is_some());
}

#[sqlx::test]
async fn lookups_and_search_spend_separate_per_user_budgets(pool: PgPool) {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)]);
    let app = self::app(
        pool,
        &m,
        &[
            ("SOURCE_LOOKUP_PER_USER_PER_MIN", "2"),
            ("SOURCE_SEARCH_PER_USER_PER_MIN", "2"),
        ],
    )
    .await;
    app.user_id(USER).await;
    // два справочных запроса (запись тайтла при добавлении) исчерпывают свой бюджет, третий упирается в него
    for ext in ["52299", "59841"] {
        let r = app
            .get(
                &format!("/v1/catalog/source-titles/shikimori/{ext}"),
                TOK_DIARY,
                USER,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    let third = app
        .get("/v1/catalog/source-titles/shikimori/1", TOK_DIARY, USER)
        .await;
    assert_eq!(third.status, StatusCode::TOO_MANY_REQUESTS);
    // поиск при этом работает: его бюджет отдельный и не тронут
    for q in ["first", "second"] {
        let r = app
            .get(
                &format!("/v1/catalog/source-search?source=shikimori&q={q}"),
                TOK_DIARY,
                USER,
            )
            .await;
        assert_eq!(r.body["status"], "ok", "{:?}", r.body);
    }
    // и наоборот: бюджет поиска исчерпан, а справочные запросы уже исчерпаны своим — каждый считается отдельно
    let over = app
        .get(
            "/v1/catalog/source-search?source=shikimori&q=third",
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(over.body["status"], "rate_limited");
}

#[sqlx::test]
async fn anilibria_alone_creates_the_title_from_its_own_record(pool: PgPool) {
    let m = mock().await;
    let only = app(
        pool.clone(),
        &m,
        &[
            ("CATALOG_PROVIDERS", "anilibria"),
            ("ANILIBRIA_STATUS", "confirmed"),
        ],
    )
    .await;
    only.user_id(USER).await;
    let r = add(&only, "anilibria", "9600", json!({})).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(count(&only, "select count(*) from catalog.titles").await, 1);
}
