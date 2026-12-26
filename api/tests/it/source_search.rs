//! Живой поиск по источникам: допуск, единый формат, кеш, квота, объединение запросов, независимость сбоев, 18+, сопоставление с дневником,
//! каталог не пополняется. Источники замоканы локальным сервером с записанными ответами. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use std::time::Duration;

use anime_api::jobs::catalog::{self, CatalogConfig};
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
const ANNICT: &str = include_str!("../fixtures/providers/annict_works.json");

const USER: i64 = 7701;
const ALL: &str = "shikimori,anilist,anilibria";

async fn mock() -> Mock {
    let m = Mock::start().await;
    // шаблоны проверяются по порядку и по вхождению: «/api/graphql» раньше «POST /»
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)])
        .on("GET /app/search/releases", vec![Reply::json(LIBERTY)])
        .on("POST /", vec![Reply::json(ANILIST)]);
    m
}

fn source_requests(m: &Mock, path: &str) -> usize {
    m.seen().iter().filter(|s| s.path == path).count()
}

/// Приложение: адреса источников — на заглушку, лимиты на пределе допустимого (тесты не ждут лимитер).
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

async fn search(app: &TestApp, source: &str, q: &str, extra: &str) -> common::Resp {
    app.get(
        &format!(
            "/v1/catalog/source-search?source={source}&q={}{extra}",
            q.replace(' ', "%20")
        ),
        TOK_DIARY,
        USER,
    )
    .await
}

async fn ok(app: &TestApp, source: &str, q: &str) -> Value {
    let r = search(app, source, q, "").await;
    assert_eq!(r.status, StatusCode::OK, "{source}: {:?}", r.body);
    r.body
}

async fn count(app: &TestApp, sql: &'static str) -> i64 {
    app.count(sql).await
}

// ---------- где искать ----------

#[sqlx::test]
async fn an_empty_catalog_sends_the_query_to_the_default_source_only_when_none_is_named(
    pool: PgPool,
) {
    let m = mock().await;
    let app = app(pool, &m, &[]).await;
    let named = ok(&app, "catalog", "bebop").await;
    assert_eq!(
        (&named["source"], &named["status"]),
        (&json!("catalog"), &json!("empty"))
    );
    assert!(m.seen().is_empty(), "каталог просили явно");
    let path = "/v1/catalog/source-search?q=bebop";
    let r = app.get(path, TOK_DIARY, USER).await;
    assert_eq!(
        (&r.body["source"], &r.body["status"]),
        (&json!("shikimori"), &json!("ok")),
        "{:?}",
        r.body
    );
    // человек выбрал в настройках другой источник: дальше каталога ищем в нём
    let app = app_dev(app.pool.clone(), &m).await;
    let r = app
        .put("/v1/me/diary/settings", TOK_DIARY, USER, json!({"list_public": false, "notify_new_episodes": false, "preferred_source": "anilibria"}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = app.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    assert_eq!(r.body["default_source"], "anilibria");
    assert_eq!(
        app.get(path, TOK_DIARY, USER).await.body["source"],
        "anilibria"
    );
    let short = app
        .get("/v1/catalog/source-search?q=b", TOK_DIARY, USER)
        .await;
    assert_eq!(short.status, StatusCode::BAD_REQUEST);
}

// ---------- допуск ----------

#[sqlx::test]
async fn by_default_only_the_allowed_source_is_listed_and_searchable(pool: PgPool) {
    let m = mock().await;
    let app = app(pool, &m, &[]).await;
    let r = app.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let list = r.body["sources"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{:?}", r.body);
    assert_eq!(list[0]["code"], "shikimori");
    assert_eq!(list[0]["policy"], "owner_accepted");
    assert_eq!(list[0]["name"], "Shikimori");
    assert_eq!(r.body["default_source"], "shikimori");
    // остальные источники и «все сразу» недоступны
    for src in ["anilist", "mal", "anilibria", "nope"] {
        let r = search(&app, src, "bebop", "").await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{src}: {:?}", r.body);
    }
    let all = search(&app, "all", "bebop", "").await;
    assert_eq!(all.status, StatusCode::BAD_REQUEST, "all зарезервирован");
    assert_eq!(
        m.seen().len(),
        0,
        "недопущенные источники не получили ни одного запроса"
    );
}

#[sqlx::test]
async fn enabling_by_config_works_without_code_changes_and_a_blocked_source_stays_blocked(
    pool: PgPool,
) {
    let m = mock().await;
    // перечислены в CATALOG_PROVIDERS, но без допуска (AniList: needs_permission, AniLiberty: unknown): заблокированы
    let blocked = app(pool.clone(), &m, &[("CATALOG_PROVIDERS", ALL)]).await;
    let list = blocked.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    assert_eq!(list.body["sources"].as_array().unwrap().len(), 1);
    let health = blocked
        .call(
            axum::http::Method::GET,
            "/v1/admin/catalog/providers",
            Some(common::TOK_ADMIN),
            None,
            None,
        )
        .await;
    let by = |code: &str| {
        health.body["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["provider"] == code)
            .unwrap()
            .clone()
    };
    assert_eq!(by("anilist")["blocked_by_policy"], true);
    assert_eq!(by("anilist")["policy"], "needs_permission");
    assert_eq!(by("anilibria")["enabled"], false);
    assert_eq!(by("shikimori")["policy"], "owner_accepted");

    // решение владельца принято: статус в конфиге, правки кода нет
    let allowed = app(
        pool.clone(),
        &m,
        &[("CATALOG_PROVIDERS", ALL), ("ANILIST_STATUS", "confirmed")],
    )
    .await;
    let list = allowed.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    let codes: Vec<&str> = list.body["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["shikimori", "anilist"]);
    assert_eq!(
        search(&allowed, "anilist", "solo", "").await.status,
        StatusCode::OK
    );
    assert_eq!(
        search(&allowed, "anilibria", "solo", "").await.status,
        StatusCode::NOT_FOUND
    );

    // выключение отдельного режима поиска и источник по умолчанию тоже конфигом
    let cfg = app(
        pool,
        &m,
        &dev(&[
            ("ANILIST_LIVE_SEARCH", "false"),
            ("SEARCH_DEFAULT_SOURCE", "anilibria"),
        ]),
    )
    .await;
    let list = cfg.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    let codes: Vec<&str> = list.body["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["shikimori", "anilibria"]);
    assert_eq!(list.body["default_source"], "anilibria");
}

#[sqlx::test]
async fn a_blocked_source_is_not_synced_either(pool: PgPool) {
    let m = mock().await;
    let app = app(pool.clone(), &m, &[("CATALOG_PROVIDERS", ALL)]).await;
    catalog::sync_ongoing(&pool, &app.providers, &CatalogConfig::default())
        .await
        .unwrap();
    catalog::sync_schedule(&pool, &app.providers).await.unwrap();
    assert!(
        source_requests(&m, "/api/graphql") >= 1,
        "допущенный Shikimori синхронизируется"
    );
    assert_eq!(
        source_requests(&m, "/"),
        0,
        "AniList заблокирован политикой: синхронизации нет"
    );
    assert_eq!(
        source_requests(&m, "/app/search/releases") + source_requests(&m, "/anime/schedule/week"),
        0,
        "AniLiberty заблокирована политикой: синхронизации нет"
    );
    // в явном режиме разработки они работают
    let dev_app = app_dev(pool.clone(), &m).await;
    catalog::sync_ongoing(&pool, &dev_app.providers, &CatalogConfig::default())
        .await
        .unwrap();
    assert!(
        source_requests(&m, "/") >= 1,
        "с явным флагом разработки AniList синхронизируется"
    );
}

async fn app_dev(pool: PgPool, m: &Mock) -> TestApp {
    app(pool, m, &dev(&[])).await
}

// ---------- единый формат ----------

const ITEM_KEYS: [&str; 14] = [
    "source",
    "external_id",
    "display_name",
    "names",
    "kind",
    "year",
    "episodes_total",
    "age_rating",
    "image_url",
    "title_id",
    "in_diary",
    "can_add",
    "can_add_reason",
    "group_key",
];

#[sqlx::test]
async fn every_source_returns_the_same_format_and_nothing_is_stored(pool: PgPool) {
    let m = mock().await;
    let app = app(
        pool,
        &m,
        &dev(&[("SHIKIMORI_ATTRIBUTION_TEXT", "Data: Shikimori")]),
    )
    .await;
    app.user_id(USER).await;
    for src in ["shikimori", "anilist", "anilibria"] {
        let b = ok(&app, src, "solo leveling").await;
        assert_eq!(b["status"], "ok", "{src}");
        assert_eq!(b["source"], src);
        assert_eq!(
            (b["page"].as_i64(), b["retryable"].as_bool()),
            (Some(1), Some(false))
        );
        let items = b["items"].as_array().unwrap();
        assert!(!items.is_empty(), "{src}");
        for it in items {
            for k in ITEM_KEYS {
                assert!(it.get(k).is_some(), "{src}: нет поля {k}: {it}");
            }
            assert_eq!(it["source"], src);
            assert!(!it["display_name"].as_str().unwrap().is_empty());
            assert!(!it["names"].as_array().unwrap().is_empty());
            assert_eq!(it["in_diary"], Value::Null);
            // ключ группы есть только у источника, который отдаёт франшизы
            assert_eq!(it["group_key"].is_null(), src != "shikimori", "{src}: {it}");
        }
        // ни потоковых ссылок, ни торрентов в формате нет
        let text = b.to_string().to_lowercase();
        assert!(
            !text.contains("torrent") && !text.contains("stream"),
            "{src}"
        );
    }
    let sh = ok(&app, "shikimori", "solo leveling").await;
    assert_eq!(
        sh["attribution"]["text"], "Data: Shikimori",
        "атрибуция передаётся данными"
    );
    assert!(ok(&app, "anilist", "solo leveling").await["attribution"].is_null());
    // каталог живым поиском не пополняется
    for table in [
        "catalog.titles",
        "catalog.title_external_ids",
        "catalog.source_records",
        "catalog.quarantine",
        "catalog.title_names",
    ] {
        let n: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("select count(*) from {table}")))
                .fetch_one(&app.pool)
                .await
                .unwrap();
        assert_eq!(n, 0, "{table} пуста: поиск ничего не сохраняет");
    }
}

#[sqlx::test]
async fn the_display_name_follows_the_users_language_with_romaji_then_original_fallback(
    pool: PgPool,
) {
    let m = mock().await;
    let app = app(pool, &m, &[]).await;
    let uid = app.user_id(USER).await;
    for (lang, want) in [
        ("ru", "Поднятие уровня в одиночку"),
        ("en", "Solo Leveling"),
        ("de", "Ore dake Level Up na Ken"),
    ] {
        sqlx::query("update hub.users set language = $1 where id = $2")
            .bind(lang)
            .bind(uid)
            .execute(&app.pool)
            .await
            .unwrap();
        // другая строка запроса на каждый язык: кеш не должен подменять отображаемое имя
        let b = ok(&app, "shikimori", &format!("solo {lang}")).await;
        assert_eq!(b["items"][0]["display_name"], want, "язык {lang}");
    }
    let names = ok(&app, "shikimori", "solo ru").await["items"][0]["names"].clone();
    assert!(
        names
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["lang"] == "ja" && n["name"] == "俺だけレベルアップな件"),
        "японское написание сохраняется с языком: {names}"
    );
}

#[sqlx::test]
async fn images_follow_the_source_policy(pool: PgPool) {
    let m = mock().await;
    let with = app(pool.clone(), &m, &[]).await;
    assert!(ok(&with, "shikimori", "solo").await["items"][0]["image_url"].is_string());
    let sources = with.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    assert_eq!(sources.body["sources"][0]["images"], true);
    let without = app(pool, &m, &[("SHIKIMORI_IMAGES", "none")]).await;
    assert!(ok(&without, "shikimori", "solo").await["items"][0]["image_url"].is_null());
    let sources = without.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    assert_eq!(sources.body["sources"][0]["images"], false);
}

#[sqlx::test]
async fn invalid_requests_are_rejected(pool: PgPool) {
    let m = mock().await;
    let app = app(pool, &m, &[]).await;
    for extra in ["&page=0", "&page=11", "&limit=0", "&limit=21"] {
        let r = search(&app, "shikimori", "solo", extra).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{extra}");
    }
    assert_eq!(
        search(&app, "shikimori", "a", "").await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(m.seen().len(), 0);
}

// ---------- кеш, квота, объединение ----------

#[sqlx::test]
async fn repeats_and_switching_back_are_served_from_the_cache(pool: PgPool) {
    let m = mock().await;
    let app = app(pool, &m, &dev(&[])).await;
    let first = ok(&app, "shikimori", "Solo Leveling").await;
    assert_eq!(first["cached"], false);
    ok(&app, "anilist", "Solo Leveling").await;
    // переключение назад и повтор с другим регистром и пробелами: источник не трогаем
    let back = ok(&app, "shikimori", "  solo   LEVELING ").await;
    assert_eq!(back["cached"], true);
    assert_eq!(ok(&app, "anilist", "solo leveling").await["cached"], true);
    // второй запрос к Shikimori — проверка жанров найденного в AniList, одна на страницу
    assert_eq!(source_requests(&m, "/api/graphql"), 2);
    assert_eq!(source_requests(&m, "/"), 1);
    // другая страница — новый запрос
    let p2 = search(&app, "shikimori", "solo leveling", "&page=2").await;
    assert_eq!(p2.status, StatusCode::OK);
    assert_eq!(source_requests(&m, "/api/graphql"), 3);
}

#[sqlx::test]
async fn a_zero_ttl_means_no_caching(pool: PgPool) {
    let m = mock().await;
    let app = app(pool, &m, &[("SHIKIMORI_CACHE_TTL_SECS", "0")]).await;
    ok(&app, "shikimori", "solo").await;
    let again = ok(&app, "shikimori", "solo").await;
    assert_eq!(again["cached"], false);
    assert_eq!(source_requests(&m, "/api/graphql"), 2);
}

#[sqlx::test]
async fn the_per_user_quota_counts_only_cache_misses(pool: PgPool) {
    let m = mock().await;
    let app = app(pool, &m, &[("SOURCE_SEARCH_PER_USER_PER_MIN", "2")]).await;
    ok(&app, "shikimori", "alpha one").await;
    ok(&app, "shikimori", "beta two").await;
    let over = ok(&app, "shikimori", "gamma three").await;
    assert_eq!(over["status"], "rate_limited");
    assert_eq!(over["retryable"], true);
    let wait = over["retry_after_secs"].as_u64().unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
    assert!(over["items"].as_array().unwrap().is_empty());
    assert_eq!(
        source_requests(&m, "/api/graphql"),
        2,
        "сверх квоты в источник не ходим"
    );
    // повтор уже искомого берётся из кеша и квоты не тратит
    assert_eq!(ok(&app, "shikimori", "alpha one").await["status"], "ok");
    // квота у каждого пользователя своя
    let other = app
        .get(
            "/v1/catalog/source-search?source=shikimori&q=gamma%20three",
            TOK_DIARY,
            USER + 1,
        )
        .await;
    assert_eq!(other.body["status"], "ok");
}

#[sqlx::test]
async fn identical_concurrent_queries_hit_the_source_once(pool: PgPool) {
    let m = Mock::start().await;
    m.on(
        "POST /api/graphql",
        vec![Reply::json(SHIKI).slow(Duration::from_millis(500))],
    );
    let app = app(pool, &m, &[("SOURCE_SEARCH_PER_USER_PER_MIN", "50")]).await;
    let mut tasks = Vec::new();
    for i in 0..6 {
        let a = app.clone_for_tasks();
        tasks.push(tokio::spawn(async move {
            a.get(
                "/v1/catalog/source-search?source=shikimori&q=solo%20leveling",
                TOK_DIARY,
                USER + i,
            )
            .await
        }));
    }
    for t in tasks {
        let r = t.await.unwrap();
        assert_eq!(r.body["status"], "ok", "{:?}", r.body);
    }
    assert_eq!(
        source_requests(&m, "/api/graphql"),
        1,
        "один запрос в источник на шестерых"
    );
}

// ---------- независимость сбоев ----------

#[sqlx::test]
async fn failures_are_reported_per_source_and_do_not_break_the_others(pool: PgPool) {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::status(500)])
        .on("GET /app/search/releases", vec![Reply::too_many(7)])
        .on("POST /", vec![Reply::json(ANILIST)]);
    let app = app(pool, &m, &dev(&[])).await;
    let sh = ok(&app, "shikimori", "solo").await;
    assert_eq!(
        (sh["status"].as_str(), sh["retryable"].as_bool()),
        (Some("unavailable"), Some(true))
    );
    let lib = ok(&app, "anilibria", "solo").await;
    assert_eq!(lib["status"], "rate_limited");
    assert_eq!(lib["retry_after_secs"], 7);
    // сбой не кешируется: повтор снова идёт в источник (первый поиск сделал три короткие попытки)
    assert_eq!(source_requests(&m, "/api/graphql"), 3);
    // AniList при этом работает, хотя жанры найденного проверить не у кого
    assert_eq!(ok(&app, "anilist", "solo").await["status"], "ok");
    ok(&app, "shikimori", "solo").await;
    assert!(
        source_requests(&m, "/api/graphql") > 3,
        "повтор не взят из кеша"
    );
    // заглушка защиты вместо JSON — тоже «недоступен», а не падение
    let html = Mock::start().await;
    html.on("POST /api/graphql", vec![Reply::html()]);
    let app2 = app_for_html(&html, &app).await;
    assert_eq!(
        ok(&app2, "shikimori", "solo").await["status"],
        "unavailable"
    );
}

async fn app_for_html(m: &Mock, like: &TestApp) -> TestApp {
    let pool = like.pool.clone();
    app(pool, m, &[]).await
}

#[sqlx::test]
async fn a_source_with_no_matches_is_empty_not_an_error(pool: PgPool) {
    let m = Mock::start().await;
    m.on(
        "POST /api/graphql",
        vec![Reply::json(r#"{"data":{"animes":[]}}"#)],
    );
    let app = app(pool, &m, &[]).await;
    let b = ok(&app, "shikimori", "zzzzqqqq").await;
    assert_eq!(
        (b["status"].as_str(), b["retryable"].as_bool()),
        (Some("empty"), Some(false))
    );
}

// ---------- 18+ ----------

#[sqlx::test]
async fn adult_titles_are_hidden_for_every_kind_of_signal(pool: PgPool) {
    // Shikimori: rx, отметка о цензуре у тайтла без жанров и жанр Hentai. Отметка при обычных жанрах («Тетрадь смерти») не признак
    let mut doc: Value = serde_json::from_str(SHIKI).unwrap();
    let animes = doc["data"]["animes"].as_array_mut().unwrap();
    animes[0]["rating"] = json!("rx");
    animes[1]["isCensored"] = json!(true);
    animes[1]["genres"] = json!([]);
    animes[2]["isCensored"] = json!(true);
    let mut third = animes[2].clone();
    third["id"] = json!("700");
    third["malId"] = json!("700");
    third["genres"] = json!([{"id": "12", "name": "Hentai", "russian": "Хентай", "kind": "genre"}]);
    animes.push(third);
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(&doc.to_string())]);
    let app = app(pool.clone(), &m, &[]).await;
    let b = ok(&app, "shikimori", "solo").await;
    let ids: Vec<&str> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["64546"],
        "остался только тайтл без признаков 18+: {b}"
    );

    // AniList: источник не дал флага вовсе — осторожное правило скрывает
    let mut al: Value = serde_json::from_str(ANILIST).unwrap();
    al["data"]["Page"]["media"][0]
        .as_object_mut()
        .unwrap()
        .remove("isAdult");
    al["data"]["Page"]["media"][1]["isAdult"] = json!(true);
    let m2 = Mock::start().await;
    m2.on("POST /", vec![Reply::json(&al.to_string())]);
    let app2 = app_dev_with(pool.clone(), &m2).await;
    let b = ok(&app2, "anilist", "solo").await;
    let ids: Vec<&str> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["213846"], "без флага и с флагом 18+ скрыты: {b}");
    assert_eq!(b["status"], "ok");
}

async fn app_dev_with(pool: PgPool, m: &Mock) -> TestApp {
    app(pool, m, &dev(&[])).await
}

#[sqlx::test]
async fn a_title_the_catalog_knows_as_adult_is_hidden_even_if_the_source_says_otherwise(
    pool: PgPool,
) {
    let m = mock().await;
    let app = app(pool, &m, &[]).await;
    // в каталоге 52299 уже 18+ (рейтинг rx), а источник в этот раз отдаёт его без пометки
    app.seed(&Fixture::new(52299, "Hidden", "Скрытый", "released").rating("rx"))
        .await;
    let b = ok(&app, "shikimori", "solo").await;
    let ids: Vec<&str> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert!(!ids.contains(&"52299"), "{ids:?}");
    assert_eq!(ids.len(), 2);
}

// ---------- сопоставление с дневником и can_add ----------

#[sqlx::test]
async fn in_diary_is_decided_by_identifiers_across_sources_not_by_name(pool: PgPool) {
    let m = mock().await;
    let app = app(pool, &m, &dev(&[])).await;
    // тайтл с id Shikimori 52299 (он же id MAL) под совершенно другим названием
    let id = app
        .seed(&Fixture::new(
            52299,
            "Unrelated Name",
            "Совсем другое",
            "released",
        ))
        .await;
    app.user_id(USER).await;
    let add = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            USER,
            json!({"title_id": id, "status": "watching", "progress": 3}),
        )
        .await;
    assert_eq!(add.status, StatusCode::CREATED, "{:?}", add.body);

    let find = |b: &Value, ext: &str| -> Value {
        b["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["external_id"] == ext)
            .unwrap()
            .clone()
    };
    // Shikimori: свой идентификатор; AniList: перекрёстный idMal; AniLiberty: перекрёстный shikimori.id
    let sh = find(&ok(&app, "shikimori", "solo").await, "52299");
    let al = find(&ok(&app, "anilist", "solo").await, "151807");
    let lib = find(&ok(&app, "anilibria", "solo").await, "9600");
    for (src, it) in [("shikimori", &sh), ("anilist", &al), ("anilibria", &lib)] {
        assert_eq!(it["title_id"], id, "{src}");
        assert_eq!(it["in_diary"], "watching", "{src}");
        assert_eq!(it["can_add"], true, "{src}");
    }
    // соседний тайтл, которого нет в дневнике, не помечен
    let other = find(&ok(&app, "anilist", "solo").await, "184694");
    assert!(other["in_diary"].is_null() && other["title_id"].is_null());
}

#[sqlx::test]
async fn can_add_and_the_reason_are_known_in_advance(pool: PgPool) {
    let m = mock().await;
    let find = |b: &Value, ext: &str| -> Value {
        b["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["external_id"] == ext)
            .unwrap()
            .clone()
    };
    // AniLiberty сама тайтлы не создаёт; Shikimori включён, у записи есть его id: добавить можно
    let a = app(pool.clone(), &m, &dev(&[])).await;
    let lib = find(&ok(&a, "anilibria", "solo").await, "9600");
    assert_eq!(
        (lib["can_add"].as_bool(), lib["can_add_reason"].is_null()),
        (Some(true), true)
    );

    // только AniLiberty: создающего источника нет, перекрёстный id некому разрешить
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
    let lib = find(&ok(&only, "anilibria", "solo").await, "9600");
    assert_eq!(lib["can_add"], false);
    assert_eq!(lib["can_add_reason"], "no_creatable_id");

    // STORE_ON_ADD=false: нового тайтла из источника не сохранить
    let ns = app(pool.clone(), &m, &[("SHIKIMORI_STORE_ON_ADD", "false")]).await;
    let sh = find(&ok(&ns, "shikimori", "solo").await, "52299");
    assert_eq!(sh["can_add"], false);
    assert_eq!(sh["can_add_reason"], "store_on_add_disabled");
    let sources = ns.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    assert_eq!(sources.body["sources"][0]["store_on_add"], false);

    // а тайтл, который уже есть в каталоге, добавить можно всегда
    ns.seed(&Fixture::new(52299, "Known", "Известный", "released"))
        .await;
    let again = ok(&ns, "shikimori", "solo known").await;
    let sh = find(&again, "52299");
    assert_eq!(sh["can_add"], true);
    assert!(sh["can_add_reason"].is_null());
    assert!(find(&again, "59841")["can_add_reason"] == "store_on_add_disabled");
}

// ---------- прежний запасной поиск ----------

#[sqlx::test]
async fn the_old_remote_fill_is_off_by_default(pool: PgPool) {
    let m = mock().await;
    let app = app(pool, &m, &[]).await;
    let r = app
        .get("/v1/catalog/search?q=solo%20leveling", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["from_remote"], false);
    assert_eq!(m.seen().len(), 0, "поиск по каталогу источники не трогает");
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 0);
}

// ---------- Annict ----------

/// Приложение с Annict: условия API подтверждены, поэтому он включается токеном и перечислением в `CATALOG_PROVIDERS` без флага разработки.
async fn with_annict(pool: PgPool, m: &Mock, extra: &[(&str, &str)]) -> TestApp {
    let mut vars: Vec<(&str, &str)> = vec![
        ("CATALOG_PROVIDERS", "shikimori,annict"),
        ("ANNICT_TOKEN", "test-annict-token"),
        ("ANNICT_BASE_URL", m.url.as_str()),
        ("ANNICT_RPS", "5"),
        ("ANNICT_RPM_API", "600"),
    ];
    vars.extend_from_slice(extra);
    app(pool, m, &vars).await
}

async fn annict_mock(shikimori: &str) -> Mock {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(shikimori)])
        .on("GET /v1/works", vec![Reply::json(ANNICT)]);
    m
}

fn ids(b: &Value) -> Vec<String> {
    b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test]
async fn annict_is_the_fifth_source_but_the_first_search_stays_with_shikimori(pool: PgPool) {
    let m = annict_mock(SHIKI).await;
    let app = with_annict(pool, &m, &[]).await;
    let r = app.get("/v1/catalog/sources", TOK_DIARY, USER).await;
    let codes: Vec<&str> = r.body["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["shikimori", "annict"]);
    assert_eq!(
        r.body["default_source"], "shikimori",
        "первоначальный поиск — по Shikimori"
    );
    let annict = &r.body["sources"][1];
    assert_eq!(
        (
            annict["name"].as_str(),
            annict["policy"].as_str(),
            annict["images"].as_bool()
        ),
        (Some("Annict"), Some("confirmed"), Some(false))
    );
    assert_eq!(annict["capabilities"]["adult_flag"], false);
    // без токена и без перечисления Annict недоступен
    let off = TestApp::with_vars(app.pool.clone(), &[("ANNICT_BASE_URL", m.url.as_str())]).await;
    assert_eq!(
        search(&off, "annict", "solo", "").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn annict_results_need_a_confirmed_age_flag_from_another_source_and_keep_both_names(
    pool: PgPool,
) {
    let m = annict_mock(SHIKI).await;
    let app = with_annict(pool, &m, &[]).await;
    app.user_id(USER).await;
    let b = ok(&app, "annict", "solo leveling").await;
    // 9001 и 9004 подтверждены Shikimori (id MAL 52299 и 59841), 9002 без id MAL и 9003, которого Shikimori не знает, скрыты осторожным правилом
    assert_eq!(ids(&b), ["9001", "9004"], "{b}");
    let first = &b["items"][0];
    let names = first["names"].as_array().unwrap();
    assert!(
        names
            .iter()
            .any(|n| n["name"] == "Solo Leveling" && n["lang"] == "en"),
        "английское название: {names:?}"
    );
    assert!(
        names
            .iter()
            .any(|n| n["name"] == "俺だけレベルアップな件" && n["lang"] == "ja")
    );
    assert!(
        first["image_url"].is_null(),
        "изображения Annict не отдаются"
    );
    assert_eq!(
        first["can_add"], true,
        "создать тайтл можно через Shikimori по id MAL"
    );
    // язык профиля: английский и японский берутся из названий Annict
    let uid = app.user_id(USER).await;
    for (lang, want) in [("en", "Solo Leveling"), ("ja", "俺だけレベルアップな件")] {
        sqlx::query("update hub.users set language = $1 where id = $2")
            .bind(lang)
            .bind(uid)
            .execute(&app.pool)
            .await
            .unwrap();
        let b = ok(&app, "annict", &format!("solo {lang}")).await;
        assert_eq!(b["items"][0]["display_name"], want, "язык {lang}");
    }
    // проверка возраста попала в кеш вместе с записью: повторные показы Shikimori не трогают
    let before = source_requests(&m, "/api/graphql");
    let again = ok(&app, "annict", "solo leveling").await;
    assert_eq!(
        (again["cached"].clone(), ids(&again)),
        (json!(true), vec!["9001".to_string(), "9004".to_string()])
    );
    assert_eq!(source_requests(&m, "/api/graphql"), before);
    assert_eq!(
        app.count("select count(*) from catalog.titles").await,
        0,
        "каталог поиск не пополняет"
    );
}

#[sqlx::test]
async fn annict_results_stay_hidden_when_the_check_says_adult_or_cannot_be_made(pool: PgPool) {
    // Shikimori считает 52299 взрослым: запись Annict скрыта
    let mut doc: Value = serde_json::from_str(SHIKI).unwrap();
    doc["data"]["animes"][0]["rating"] = json!("rx");
    let m = annict_mock(&doc.to_string()).await;
    let app = with_annict(pool.clone(), &m, &[]).await;
    assert_eq!(ids(&ok(&app, "annict", JA_QUERY).await), ["9004"]);
    // Shikimori недоступен: проверить нечем, скрыто всё (а не показано без проверки)
    let down = Mock::start().await;
    down.on("POST /api/graphql", vec![Reply::status(500)])
        .on("GET /v1/works", vec![Reply::json(ANNICT)]);
    let app2 = with_annict(pool.clone(), &down, &[]).await;
    let b = ok(&app2, "annict", JA_QUERY).await;
    assert_eq!(
        (b["status"].as_str(), ids(&b).len()),
        (Some("empty"), 0),
        "{b}"
    );
    // каталог уже знает тайтл и он 18+: скрыт без запроса к Shikimori
    let m3 = annict_mock(SHIKI).await;
    let app3 = with_annict(pool, &m3, &[]).await;
    app3.seed(&Fixture::new(52299, "Known", "Известный", "released").rating("rx"))
        .await;
    let before = source_requests(&m3, "/api/graphql");
    assert_eq!(ids(&ok(&app3, "annict", JA_QUERY).await), ["9004"]);
    assert!(
        source_requests(&m3, "/api/graphql") <= before + 1,
        "для 52299 вердикт даёт каталог, спрашивается только 59841"
    );
}

#[sqlx::test]
async fn adding_an_annict_result_creates_the_title_through_shikimori_and_links_annict(
    pool: PgPool,
) {
    let m = annict_mock(SHIKI).await;
    let app = with_annict(pool.clone(), &m, &[]).await;
    app.user_id(USER).await;
    let r = app
        .post(
            "/v1/me/diary/entries/from-source",
            TOK_DIARY,
            USER,
            json!({"source": "annict", "external_id": "9001", "status": "planned"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let title = r.body["entry"]["title"]["id"].as_i64().unwrap();
    // в каталоге данные берутся у Shikimori: у Annict нет ни статуса выхода, ни русских названий
    let stored: Option<String> =
        sqlx::query_scalar("select name_ru from catalog.titles where id = $1")
            .bind(title)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored.as_deref(), Some("Поднятие уровня в одиночку"));
    // а у человека, искавшего у Annict, источник этого тайтла — Annict (он не первый в приоритете каталога)
    assert_eq!(r.body["entry"]["title"]["name"], "Solo Leveling");
    let providers: Vec<(String, String)> = sqlx::query_as("select provider, origin from catalog.title_external_ids where title_id = $1 order by provider")
        .bind(title)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        providers,
        vec![
            ("annict".to_string(), "diary_add".to_string()),
            ("mal".to_string(), "crossref".to_string()),
            ("shikimori".to_string(), "diary_add".to_string())
        ]
    );
    assert_eq!(app.count("select count(*) from catalog.titles").await, 1);
    // японские и английские названия Annict сохранены и находятся в локальном поиске
    let r = app
        .get(
            "/v1/catalog/search?q=%E4%BF%BA%E3%81%A0%E3%81%91%E3%83%AC%E3%83%99%E3%83%AB",
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(r.body["items"].as_array().unwrap().len(), 1, "{:?}", r.body);
    // скрытая проверкой запись (без id MAL) не добавляется
    let hidden = app
        .post(
            "/v1/me/diary/entries/from-source",
            TOK_DIARY,
            USER,
            json!({"source": "annict", "external_id": "9002"}),
        )
        .await;
    assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{:?}", hidden.body);
}

#[sqlx::test]
async fn a_slow_source_is_cut_off_before_the_bots_own_timeout_and_reported_as_unavailable(
    pool: PgPool,
) {
    let m = Mock::start().await;
    m.on(
        "POST /api/graphql",
        vec![Reply::json(SHIKI).slow(Duration::from_secs(4))],
    );
    let app = app(pool, &m, &[("PROVIDER_API_TIMEOUT_SECS", "1")]).await;
    app.user_id(USER).await;
    let started = std::time::Instant::now();
    let b = ok(&app, "shikimori", "solo").await;
    let took = started.elapsed();
    assert_eq!(
        (b["status"].as_str(), b["retryable"].as_bool()),
        (Some("unavailable"), Some(true)),
        "{b}"
    );
    assert!(
        took < Duration::from_secs(3),
        "ответ не ждёт медленный источник: {took:?}"
    );
    // без настройки бюджет запроса человека — 8 секунд вместе с повторами, меньше таймаута клиента бота (10 с)
    let default = TestApp::with_vars(app.pool.clone(), &[]).await;
    assert!(
        default
            .providers
            .config()
            .settings("shikimori")
            .unwrap()
            .gate
            .api_timeout
            <= Duration::from_secs(8)
    );
}

// ---------- франшизы ----------

const FRANCHISE: &str = include_str!("../fixtures/providers/shikimori_franchise.json");

async fn franchise_mock() -> Mock {
    let m = mock().await;
    m.on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(FRANCHISE)],
    );
    m
}

async fn franchise(app: &TestApp, source: &str, id: &str, extra: &str) -> common::Resp {
    app.get(
        &format!("/v1/catalog/source-franchise?source={source}&external_id={id}{extra}"),
        TOK_DIARY,
        USER,
    )
    .await
}

#[sqlx::test]
async fn search_results_carry_the_franchise_key_and_the_page_grouped_by_franchise(pool: PgPool) {
    let m = franchise_mock().await;
    let app = app_dev(pool, &m).await;
    app.user_id(USER).await;
    let b = ok(&app, "shikimori", "solo leveling").await;
    let items = b["items"].as_array().unwrap();
    assert!(items.len() >= 2, "{b}");
    // ключ группы — франшиза источника (с кодом источника: у разных источников свои ключи)
    assert!(
        items
            .iter()
            .all(|i| i["group_key"] == "shikimori:solo_leveling"),
        "{b}"
    );
    let groups = b["franchises"].as_array().unwrap();
    assert_eq!(
        groups.len(),
        1,
        "три тайтла одной франшизы — одна группа: {b}"
    );
    let g = &groups[0];
    assert_eq!(g["group_key"], "shikimori:solo_leveling");
    assert_eq!(g["titles"].as_i64(), Some(items.len() as i64));
    assert_eq!(g["source"], "shikimori");
    assert_eq!(
        g["external_id"], items[0]["external_id"],
        "открывать по первому тайтлу группы"
    );
    assert_eq!(g["name"], items[0]["display_name"]);
    // источники без франшиз: каждый тайтл — своя группа без ключа
    let al = ok(&app, "anilist", "solo leveling").await;
    let n = al["items"].as_array().unwrap().len();
    assert_eq!(al["franchises"].as_array().unwrap().len(), n, "{al}");
    assert!(
        al["franchises"]
            .as_array()
            .unwrap()
            .iter()
            .all(|g| g["group_key"].is_null())
    );
}

#[sqlx::test]
async fn the_franchise_lists_its_members_in_release_order_and_pages(pool: PgPool) {
    let m = franchise_mock().await;
    let app = app_dev(pool, &m).await;
    app.user_id(USER).await;
    let r = franchise(&app, "shikimori", "52299", "").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let b = &r.body;
    assert_eq!(b["status"], "ok", "{b}");
    assert_eq!(
        (b["page"].as_i64(), b["has_more"].as_bool()),
        (Some(1), Some(false))
    );
    // участники из записанного ответа источника: порядок выхода (по дате), общий формат результатов
    let ids: Vec<&str> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["52299", "59841", "64546"], "{b}");
    assert_eq!(b["total"], 3);
    assert!(b["name"].as_str().is_some_and(|n| !n.is_empty()), "{b}");
    for it in b["items"].as_array().unwrap() {
        for k in ITEM_KEYS {
            assert!(it.get(k).is_some(), "нет поля {k}: {it}");
        }
    }
    // страницы
    let p1 = franchise(&app, "shikimori", "52299", "&limit=2").await.body;
    assert_eq!(
        (
            p1["items"].as_array().unwrap().len(),
            p1["has_more"].as_bool()
        ),
        (2, Some(true)),
        "{p1}"
    );
    let p2 = franchise(&app, "shikimori", "52299", "&limit=2&page=2")
        .await
        .body;
    assert_eq!(
        (
            p2["items"].as_array().unwrap().len(),
            p2["has_more"].as_bool()
        ),
        (1, Some(false)),
        "{p2}"
    );
    assert_eq!(p2["items"][0]["external_id"], "64546");
    // каталог не пополняется
    assert_eq!(count(&app, "select count(*) from catalog.titles").await, 0);
}

#[sqlx::test]
async fn the_franchise_is_cached_and_does_not_hit_the_source_twice(pool: PgPool) {
    let m = franchise_mock().await;
    let app = app_dev(pool, &m).await;
    app.user_id(USER).await;
    for _ in 0..3 {
        assert_eq!(
            franchise(&app, "shikimori", "52299", "").await.status,
            StatusCode::OK
        );
    }
    assert_eq!(
        source_requests(&m, "/api/animes/52299/franchise"),
        1,
        "состав берётся один раз"
    );
    assert_eq!(
        source_requests(&m, "/api/graphql"),
        2,
        "записи участников — одним пакетом и связи для основной истории — вторым, оба раз на кеш"
    );
}

#[sqlx::test]
async fn the_franchise_hides_adult_members_and_does_not_count_them(pool: PgPool) {
    // участник франшизы с рейтингом 18+ у источника не показывается и не входит в total
    let mut doc: Value = serde_json::from_str(SHIKI).unwrap();
    doc["data"]["animes"][1]["rating"] = json!("rx");
    let m = Mock::start().await;
    m.on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(FRANCHISE)],
    )
    .on("POST /api/graphql", vec![Reply::json(&doc.to_string())]);
    let app = app_dev(pool, &m).await;
    app.user_id(USER).await;
    let b = franchise(&app, "shikimori", "52299", "").await.body;
    let ids: Vec<&str> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["52299", "64546"], "18+ скрыт: {b}");
    assert_eq!(b["total"], 2, "скрытые не считаются");
}

#[sqlx::test]
async fn franchise_errors_are_explicit(pool: PgPool) {
    let m = franchise_mock().await;
    let app = app_dev(pool, &m).await;
    app.user_id(USER).await;
    // неизвестный и недопущенный источник — 404 (франшизы отдают все источники, у каждого свой способ); плохой запрос — 400
    for src in ["nope", "mal"] {
        let r = franchise(&app, src, "1", "").await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{src}: {:?}", r.body);
    }
    for (id, extra) in [
        ("abc", ""),
        ("", ""),
        ("52299", "&page=0"),
        ("52299", "&limit=99"),
    ] {
        let r = franchise(&app, "shikimori", id, extra).await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "{id}{extra}: {:?}",
            r.body
        );
    }
    // у источника нет такого тайтла: пустой ответ, а не сбой источника
    let none = franchise(&app, "shikimori", "1", "").await;
    assert_eq!(none.status, StatusCode::OK, "{:?}", none.body);
    assert_eq!(
        (
            none.body["status"].as_str(),
            none.body["retryable"].as_bool()
        ),
        (Some("empty"), Some(false)),
        "{:?}",
        none.body
    );
}

#[sqlx::test]
async fn a_failing_source_gives_unavailable_with_retry_not_an_error(pool: PgPool) {
    let m = mock().await;
    m.on("GET /api/animes/52299/franchise", vec![Reply::status(500)]);
    let app = app_dev(pool, &m).await;
    app.user_id(USER).await;
    let r = franchise(&app, "shikimori", "52299", "").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (r.body["status"].as_str(), r.body["retryable"].as_bool()),
        (Some("unavailable"), Some(true)),
        "{:?}",
        r.body
    );
    assert_eq!(r.body["items"].as_array().unwrap().len(), 0);
}

const LIBERTY_FRANCHISE: &str = include_str!("../fixtures/providers/anilibria_franchise.json");

#[sqlx::test]
async fn anilibria_franchise_needs_no_second_request_and_search_results_can_open_it(pool: PgPool) {
    let m = mock().await;
    m.on(
        "GET /anime/franchises/release/9000",
        vec![Reply::json(LIBERTY_FRANCHISE)],
    )
    .on("GET /anime/franchises/release/777", vec![Reply::json("[]")]);
    let app = app_dev(pool, &m).await;
    app.user_id(USER).await;
    // состав в порядке просмотра, название — у самой франшизы, записи уже в ответе источника
    let r = franchise(&app, "anilibria", "9000", "").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let b = &r.body;
    assert_eq!(b["name"], "Истории монстров", "{b}");
    assert_eq!(b["total"], 4);
    let ids: Vec<&str> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["8896", "8998", "9000", "6180"], "{b}");
    // у AniLiberty есть год релиза, а не дата: он и показывается
    assert_eq!(b["items"][0]["year"], 2009, "{b}");
    assert_eq!(source_requests(&m, "/anime/releases/list"), 0);
    // повтор — из кеша
    franchise(&app, "anilibria", "9000", "").await;
    assert_eq!(source_requests(&m, "/anime/franchises/release/9000"), 1);
    // релиз без франшизы: пусто, а не сбой
    let none = franchise(&app, "anilibria", "777", "").await.body;
    assert_eq!(
        (none["status"].as_str(), none["retryable"].as_bool()),
        (Some("empty"), Some(false)),
        "{none}"
    );
    // в результатах поиска ключа франшизы нет: каждая группа помечена «открыть по запросу»; у Shikimori, где ключ есть, пометки нет
    let al = ok(&app, "anilibria", "solo leveling").await;
    let groups = al["franchises"].as_array().unwrap();
    assert!(
        !groups.is_empty()
            && groups
                .iter()
                .all(|g| g["group_key"].is_null() && g["lookup"] == true),
        "{al}"
    );
    let sh = ok(&app, "shikimori", "solo leveling").await;
    assert!(
        sh["franchises"]
            .as_array()
            .unwrap()
            .iter()
            .all(|g| g["lookup"] == false),
        "{sh}"
    );
}

/// Японский запрос: Annict понимает его как есть, перекрёстный поиск через Shikimori не включается (тесты, считающие запросы к Shikimori).
const JA_QUERY: &str = "俺だけレベルアップな件";

const ANNICT_SERIES: &str = include_str!("../fixtures/providers/annict_franchise.json");
const ANNICT_SERIES_WORKS: &str = include_str!("../fixtures/providers/annict_works_series.json");

/// Ответ Shikimori на проверку возраста: каждому id MAL из `mal_ids` — тайтл без признаков 18+ (копия первой записи фикстуры).
fn shiki_for_mal(mal_ids: &[&str]) -> String {
    let mut doc: Value = serde_json::from_str(SHIKI).unwrap();
    let first = doc["data"]["animes"][0].clone();
    let animes: Vec<Value> = mal_ids
        .iter()
        .map(|id| {
            let mut a = first.clone();
            a["id"] = json!(id);
            a["malId"] = json!(id);
            a
        })
        .collect();
    doc["data"]["animes"] = json!(animes);
    doc.to_string()
}

#[sqlx::test]
async fn annict_franchise_is_the_graphql_series_with_records_from_rest_and_age_checked_through_mal(
    pool: PgPool,
) {
    let m = Mock::start().await;
    m.on("POST /graphql", vec![Reply::json(ANNICT_SERIES)])
        .on("GET /v1/works", vec![Reply::json(ANNICT_SERIES_WORKS)])
        .on(
            "POST /api/graphql",
            vec![Reply::json(&shiki_for_mal(&[
                "32615", "34742", "37055", "49236", "64577", "49233",
            ]))],
        );
    let app = with_annict(pool, &m, &[]).await;
    app.user_id(USER).await;
    let r = franchise(&app, "annict", "5056", "").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let b = &r.body;
    // порядок серии Annict (по сезонам), название — английское название серии, записи — как в поиске Annict
    assert_eq!(
        ids(b),
        ["5056", "5118", "5674", "8645", "17643", "8632"],
        "{b}"
    );
    assert_eq!(
        (b["name"].as_str(), b["total"].as_i64()),
        (Some("Youjo Senki"), Some(6)),
        "{b}"
    );
    // дата выхода у этих работ пуста: год берётся из сезона (`2017-winter`, `2026-summer`)
    let years: Vec<Option<i64>> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["year"].as_i64())
        .collect();
    assert_eq!(
        years,
        [
            Some(2017),
            Some(2017),
            Some(2019),
            Some(2021),
            Some(2026),
            Some(2026)
        ],
        "{b}"
    );
    assert!(
        b["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["source"] == "annict" && i["image_url"].is_null())
    );
    // один запрос GraphQL за составом и один пакет REST за записями; повтор — из кеша
    franchise(&app, "annict", "5056", "").await;
    assert_eq!(source_requests(&m, "/graphql"), 1);
    assert_eq!(source_requests(&m, "/v1/works"), 1);
    assert_eq!(app.count("select count(*) from catalog.titles").await, 0);
}

#[sqlx::test]
async fn annict_franchise_members_without_a_confirmed_age_stay_hidden(pool: PgPool) {
    // Shikimori подтверждает не всех: остальные скрыты осторожным правилом и не входят в total
    let m = Mock::start().await;
    m.on("POST /graphql", vec![Reply::json(ANNICT_SERIES)])
        .on("GET /v1/works", vec![Reply::json(ANNICT_SERIES_WORKS)])
        .on(
            "POST /api/graphql",
            vec![Reply::json(&shiki_for_mal(&["32615", "37055"]))],
        );
    let app = with_annict(pool, &m, &[]).await;
    app.user_id(USER).await;
    let b = franchise(&app, "annict", "5056", "").await.body;
    assert_eq!(ids(&b), ["5056", "5674"], "{b}");
    assert_eq!(b["total"], 2);
}

#[sqlx::test]
async fn annict_has_no_franchise_key_in_search_so_groups_open_on_demand(pool: PgPool) {
    let m = annict_mock(SHIKI).await;
    let app = with_annict(pool, &m, &[]).await;
    app.user_id(USER).await;
    let b = ok(&app, "annict", "solo leveling").await;
    let groups = b["franchises"].as_array().unwrap();
    assert!(
        !groups.is_empty()
            && groups
                .iter()
                .all(|g| g["group_key"].is_null() && g["lookup"] == true),
        "{b}"
    );
    // у работы нет серии: пустой ответ, а не сбой
    let m2 = Mock::start().await;
    m2.on(
        "POST /graphql",
        vec![Reply::json(
            r#"{"data":{"searchWorks":{"nodes":[{"annictId":1,"seriesList":{"nodes":[]}}]}}}"#,
        )],
    );
    let app2 = with_annict(app.pool.clone(), &m2, &[]).await;
    let none = franchise(&app2, "annict", "1", "").await.body;
    assert_eq!(
        (none["status"].as_str(), none["retryable"].as_bool()),
        (Some("empty"), Some(false)),
        "{none}"
    );
}

// ---------- перекрёстный поиск Annict через японское название Shikimori ----------

fn annict_filter_titles(m: &Mock) -> Vec<String> {
    m.seen()
        .iter()
        .filter(|s| s.path == "/v1/works")
        .map(|s| {
            let raw = s
                .query
                .split('&')
                .find_map(|p| p.strip_prefix("filter_title="))
                .unwrap_or_default()
                .replace('+', " ");
            percent_decode(&raw)
        })
        .collect()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() + 1 {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

#[sqlx::test]
async fn annict_search_by_a_non_japanese_query_uses_the_shortest_japanese_title_from_shikimori(
    pool: PgPool,
) {
    let m = annict_mock(SHIKI).await;
    let app = with_annict(pool, &m, &[]).await;
    app.user_id(USER).await;
    // русский, английский и ромадзи: Annict их не понимает, поэтому идёт японское название; самое короткое — название первого сезона (находит все сезоны)
    for q in ["Поднятие уровня в одиночку", "Solo Leveling"] {
        let b = ok(&app, "annict", q).await;
        assert_eq!(b["status"], "ok", "{q}: {b}");
    }
    assert_eq!(
        annict_filter_titles(&m),
        ["俺だけレベルアップな件", "俺だけレベルアップな件"],
        "в Annict ушло японское название, а не исходный запрос"
    );
    assert_eq!(
        source_requests(&m, "/api/graphql"),
        4,
        "на каждый запрос: поиск японского названия у Shikimori и проверка возраста результатов Annict"
    );
    // повтор того же запроса целиком из кеша: ни Shikimori, ни Annict не трогаются
    let (sh, an) = (
        source_requests(&m, "/api/graphql"),
        source_requests(&m, "/v1/works"),
    );
    ok(&app, "annict", "Solo Leveling").await;
    assert_eq!(
        (
            source_requests(&m, "/api/graphql"),
            source_requests(&m, "/v1/works")
        ),
        (sh, an)
    );
}

#[sqlx::test]
async fn annict_search_keeps_japanese_queries_and_falls_back_to_the_original_when_the_resolver_cannot_help(
    pool: PgPool,
) {
    // японский запрос идёт как есть и Shikimori не трогает
    let m = annict_mock(SHIKI).await;
    let app = with_annict(pool.clone(), &m, &[]).await;
    app.user_id(USER).await;
    ok(&app, "annict", "幼女戦記").await;
    assert_eq!(annict_filter_titles(&m), ["幼女戦記"]);
    assert_eq!(
        source_requests(&m, "/api/graphql"),
        1,
        "только проверка возраста результатов"
    );
    // Shikimori недоступен: запрос остаётся прежним, а не падает
    let m2 = Mock::start().await;
    m2.on("POST /api/graphql", vec![Reply::status(500)])
        .on("GET /v1/works", vec![Reply::json(ANNICT)]);
    let app2 = with_annict(pool.clone(), &m2, &[]).await;
    ok(&app2, "annict", "Solo Leveling").await;
    assert_eq!(annict_filter_titles(&m2), ["Solo Leveling"]);
    // у резолвера нет японского названия: тот же запрос
    let mut doc: Value = serde_json::from_str(SHIKI).unwrap();
    for a in doc["data"]["animes"].as_array_mut().unwrap() {
        a["japanese"] = Value::Null;
    }
    let m3 = annict_mock(&doc.to_string()).await;
    let app3 = with_annict(pool, &m3, &[]).await;
    ok(&app3, "annict", "Solo Leveling").await;
    assert_eq!(annict_filter_titles(&m3), ["Solo Leveling"]);
}

#[test]
fn japanese_text_is_recognised_by_kana_and_kanji() {
    use anime_api::services::catalog::source_search::looks_japanese;
    for s in ["幼女戦記", "ようじょせんき", "ヨウジョセンキ", "Re:ゼロ"] {
        assert!(looks_japanese(s), "{s}");
    }
    for s in ["Solo Leveling", "Поднятие уровня", "Youjo Senki 2", ""] {
        assert!(!looks_japanese(s), "{s}");
    }
}

// ---------- режим «по франшизам» у источников без ключа франшизы в поиске ----------

#[sqlx::test]
async fn group_mode_merges_search_rows_of_one_anilibria_franchise_with_one_lookup(pool: PgPool) {
    // состав франшизы — все релизы страницы поиска: они склеиваются в одну группу одним запросом состава
    let found: Value = serde_json::from_str(LIBERTY).unwrap();
    let releases: Vec<Value> = found.as_array().unwrap().clone();
    let members: Vec<Value> = releases
        .iter()
        .enumerate()
        .map(|(i, r)| json!({"sort_order": i + 1, "release_id": r["id"], "release": r}))
        .collect();
    let franchise = json!([{"id": "uuid-1", "name": "Франшиза", "franchise_releases": members}]);
    let m = mock().await;
    m.on(
        "GET /anime/franchises/release/",
        vec![Reply::json(&franchise.to_string())],
    );
    let app = app_dev(pool, &m).await;
    app.user_id(USER).await;
    // без режима состав не запрашивается: каждая строка — группа «открыть по запросу»
    let plain = ok(&app, "anilibria", "solo leveling").await;
    assert_eq!(
        source_requests(&m, "/anime/franchises/release/9600")
            + source_requests(&m, "/anime/franchises/release/9601"),
        0
    );
    assert!(
        plain["franchises"]
            .as_array()
            .unwrap()
            .iter()
            .all(|g| g["lookup"] == true && g["group_key"].is_null()),
        "{plain}"
    );
    // в режиме «по франшизам» — одна группа на всех, ключ с кодом источника, `lookup` снят
    let r = search(&app, "anilibria", "solo leveling", "&group=true").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let groups = r.body["franchises"].as_array().unwrap();
    assert_eq!(groups.len(), 1, "{}", r.body);
    assert_eq!(groups[0]["group_key"], "anilibria:uuid-1");
    assert_eq!(groups[0]["titles"].as_i64(), Some(releases.len() as i64));
    assert_eq!(groups[0]["lookup"], false);
    let asked: usize = m
        .seen()
        .iter()
        .filter(|s| s.path.starts_with("/anime/franchises/release/"))
        .count();
    assert_eq!(asked, 1, "один запрос состава на всю страницу");
    // у источника с ключом франшизы в поиске (Shikimori) режим ничего не запрашивает
    let sh = search(&app, "shikimori", "solo leveling", "&group=true").await;
    assert_eq!(sh.status, StatusCode::OK);
    assert_eq!(
        m.seen()
            .iter()
            .filter(|s| s.path.starts_with("/anime/franchises/"))
            .count(),
        1
    );
}

#[sqlx::test]
async fn digest_calendar_is_fetched_once_across_workers(pool: PgPool) {
    let m = mock().await;
    m.on("GET /api/calendar",vec![Reply::json(r#"[{"anime":{"id":61578},"next_episode":11,"next_episode_at":"2099-12-19T18:55:00+03:00"}]"#)]);
    let app = app(pool.clone(), &m, &[("CATALOG_PROVIDERS", "shikimori")]).await;
    let (a, b) = tokio::join!(
        catalog::sync_schedule(&pool, &app.providers),
        catalog::sync_schedule(&pool, &app.providers)
    );
    a.unwrap();
    b.unwrap();
    assert_eq!(m.count("GET /api/calendar"), 1);
    sqlx::query("update catalog.sync_state set updated_at=now()-interval '25 hours' where key='shikimori:calendar'").execute(&pool).await.unwrap();
    catalog::sync_schedule(&pool, &app.providers).await.unwrap();
    assert_eq!(m.count("GET /api/calendar"), 2);
}
