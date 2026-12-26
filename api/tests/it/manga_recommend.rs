//! Подбор «Что почитать» (`docs/manga/recommendations.md`): каталог наполняет воркер, новичку советуют по его аниме. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::{
    common::{TOK_DIARY, TestApp, shiki::MockShiki},
    friends::call,
    manga::{manga, reader},
};
use anime_api::{
    jobs::catalog::{CatalogConfig, sync_linked_manga, sync_manga_titles, sync_popular_page},
    services::recommend::co_watch_sync,
};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 7970;
const PATH: &str = "/v1/me/recommendations";

/// Манга источника: слаг истории, жанр и сколько людей держит её в списках.
fn title(id: i64, name: &str, series: Option<&str>, genre: &str, members: i64) -> Value {
    let mut m = manga(id, name, name);
    m["franchise"] = json!(series);
    m["genres"] =
        json!([{"id": genre.len().to_string(), "name": genre, "russian": genre, "kind": "genre"}]);
    m["statusesStats"] = json!([{"status": "completed", "count": members}]);
    m["score"] = json!(8.0);
    m
}

/// Каталог источника: «Берсерк» (2) с побочной историей (3), похожий на него «Клеймор» (4), популярная «Нана» (5), «Бродяга» (6) и хентай (7).
fn fill(mock: &MockShiki) {
    let mut st = mock.state.lock().unwrap();
    for m in [
        title(2, "Берсерк", Some("berserk"), "Action", 500),
        title(3, "Берсерк: пролог", Some("berserk"), "Action", 100),
        title(4, "Клеймор", None, "Action", 300),
        title(5, "Нана", Some("nana"), "Romance", 900),
        title(6, "Бродяга", None, "Action", 200),
        title(7, "Скрытое", None, "Hentai", 999),
    ] {
        st.mangas
            .insert(m["id"].as_str().unwrap().parse().unwrap(), m);
    }
    st.manga_similar.insert(2, vec![4, 777]);
}

async fn crawl(app: &TestApp) -> usize {
    sync_popular_page(&app.pool, &app.providers, &CatalogConfig::default())
        .await
        .unwrap()
}

async fn picks(app: &TestApp, query: &str) -> Vec<Value> {
    let r = app.get(&format!("{PATH}?{query}"), TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{query}: {:?}", r.body);
    r.body["items"].as_array().unwrap().clone()
}

fn names(items: &[Value]) -> Vec<&str> {
    items
        .iter()
        .map(|i| i["title"]["name"].as_str().unwrap())
        .collect()
}

/// Каталог наполнен, списки похожих загружены, у «Аниме два» та же история, что у «Берсерка».
pub(crate) async fn ready(pool: &PgPool, mock: &MockShiki) -> TestApp {
    let app = reader(pool, mock).await;
    fill(mock);
    let body = json!({"source": "shikimori", "external_id": "2", "media": "anime", "status": "completed", "rating": 9});
    let r = app
        .post("/v1/me/diary/entries/from-source", TOK_DIARY, USER, body)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    crawl(&app).await;
    co_watch_sync::refresh_manga(&app.pool, &app.providers, 50)
        .await
        .unwrap();
    sqlx::query(
        "with f as (insert into catalog.franchises default values returning id),
              k as (insert into catalog.franchise_keys (provider, key, franchise_id) select 'shikimori', 'berserk', id from f)
         insert into catalog.franchise_titles (title_id, franchise_id)
         select t.id, f.id from catalog.titles t, f where t.media_type = 'anime'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    app
}

#[sqlx::test]
async fn the_worker_fills_the_catalog_and_then_loads_similar_lists(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    fill(&mock);
    let refresh = || co_watch_sync::refresh_manga(&app.pool, &app.providers, 50);
    assert_eq!(refresh().await.unwrap(), 0, "каталог пуст, списки рано");

    // за проход — по странице каждого раздела: одно аниме и пять видимых манг
    assert_eq!(crawl(&app).await, 6);
    let series: Vec<(String, Option<String>)> = sqlx::query_as(
        "select name_ru, series_key from catalog.titles where media_type = 'manga' order by members desc",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let known: Vec<(&str, Option<&str>)> = series
        .iter()
        .map(|(n, s)| (n.as_str(), s.as_deref()))
        .collect();
    assert_eq!(
        known,
        [
            ("Нана", Some("nana")),
            ("Берсерк", Some("berserk")),
            ("Клеймор", None),
            ("Бродяга", None),
            ("Берсерк: пролог", Some("berserk")),
        ]
    );
    // во франшизы аниме манга не попала
    let linked: i64 = sqlx::query_scalar(
        "select count(*) from catalog.franchise_titles f join catalog.titles t on t.id = f.title_id where t.media_type = 'manga'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(linked, 0);

    // круг пройден: списки загружаются, повторно их не просят, номер 2 у аниме и манги не путается
    assert_eq!(refresh().await.unwrap(), 5);
    assert_eq!(refresh().await.unwrap(), 0);
    assert_eq!(mock.count("/api/mangas/2/similar"), 1);
    let links: Vec<(String, String)> = sqlx::query_as(
        "select a.name_ru, b.name_ru from catalog.title_similar s join catalog.titles a on a.id = s.title_id join catalog.titles b on b.id = s.similar_id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(links, [("Берсерк".to_string(), "Клеймор".to_string())]);
}

#[sqlx::test]
async fn without_the_manga_switch_nothing_is_loaded_or_shown(pool: PgPool) {
    let mock = MockShiki::start().await;
    fill(&mock);
    let app = TestApp::with_vars(
        pool,
        &[
            ("SHIKIMORI_BASE_URL", mock.url.as_str()),
            ("RECOMMENDATIONS_ENABLED", "true"),
        ],
    )
    .await;
    app.user_id(USER).await;
    crawl(&app).await;
    let titles: i64 =
        sqlx::query_scalar("select count(*) from catalog.titles where media_type = 'manga'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(titles, 0);
    for path in ["", "/facets", "/dismissed"] {
        let r = app
            .get(&format!("{PATH}{path}?media=manga"), TOK_DIARY, USER)
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{path}");
        let r = app.get(&format!("{PATH}{path}"), TOK_DIARY, USER).await;
        assert_eq!(r.status, StatusCode::OK, "{path}");
    }
}

#[sqlx::test]
async fn an_anime_viewer_gets_the_original_and_what_is_like_it(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = ready(&pool, &mock).await;
    let items = picks(&app, "media=manga").await;
    let shown = names(&items);
    assert_eq!(
        shown.len(),
        4,
        "у истории одна запись, хентая нет: {shown:?}"
    );
    let place = |n: &str| shown.iter().position(|x| *x == n).unwrap();
    assert!(place("Клеймор") < place("Бродяга"), "{shown:?}");
    assert!(place("Берсерк") < place("Бродяга"), "{shown:?}");
    let of = |n: &str| &items[place(n)];
    assert_eq!(of("Берсерк")["original_of"], "Аниме два");
    assert_eq!(of("Клеймор")["watched_with"], "Аниме два");
    assert!(of("Нана")["original_of"].is_null() && of("Нана")["watched_with"].is_null());
    assert!(of("Берсерк")["title"]["manga"].is_object());

    // разделы не смешиваются
    let anime = picks(&app, "").await;
    assert!(
        anime.iter().all(|i| i["title"]["manga"].is_null()),
        "{anime:?}"
    );
    let f = app
        .get(&format!("{PATH}/facets?media=manga"), TOK_DIARY, USER)
        .await
        .body;
    assert_eq!(f["kinds"], json!(["manga"]));
    assert_eq!((&f["moods"], &f["tones"]), (&json!([]), &json!([])));
    assert_eq!(
        names(&picks(&app, "media=manga&year_to=1980").await).len(),
        0
    );

    // после разметки у манги появляются теги и настроения, и настроение меняет порядок
    let manga: Vec<(i64, String)> = sqlx::query_as(
        "select id, coalesce(name_ru, name_orig) from catalog.titles where media_type = 'manga'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    for (id, name) in manga {
        let dark = if name == "Бродяга" { 3 } else { 0 };
        crate::common::tags::tagged(&app, id, "batch", &[("darkness", Some(dark))]).await;
    }
    let f = app
        .get(&format!("{PATH}/facets?media=manga"), TOK_DIARY, USER)
        .await
        .body;
    assert_eq!(f["tones"], json!(["light", "dark"]));
    assert_eq!(f["tags"][0]["key"], "darkness", "{f}");
    let place_in = async |mood: &str| {
        let items = picks(&app, &format!("media=manga&moods={mood}")).await;
        names(&items).iter().position(|n| *n == "Бродяга").unwrap()
    };
    assert!(place_in("dark").await < place_in("light").await);
}

#[sqlx::test]
async fn a_started_story_and_a_dismissed_one_leave_the_picks(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = ready(&pool, &mock).await;
    let items = picks(&app, "media=manga").await;
    let id = |n: &str| {
        let found = items.iter().find(|i| i["title"]["name"] == n);
        found.unwrap()["title"]["id"].as_i64().unwrap()
    };
    let (berserk, nana) = (id("Берсерк"), id("Нана"));

    // в планах — остаётся с пометкой, начата — уходит вместе с прологом
    let body = json!({"title_id": berserk, "status": "planned"});
    let r = app
        .post("/v1/me/diary/entries", TOK_DIARY, USER, body)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let items = picks(&app, "media=manga").await;
    let planned = items.iter().find(|i| i["title"]["name"] == "Берсерк");
    assert_eq!(planned.unwrap()["tag"], "in_plans");
    let path = format!("/v1/me/diary/entries/{berserk}");
    let r = call(
        &app,
        Method::PATCH,
        &path,
        USER,
        Some(json!({"status": "watching"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let items = picks(&app, "media=manga").await;
    assert!(
        !names(&items).iter().any(|n| n.starts_with("Берсерк")),
        "{:?}",
        names(&items)
    );

    let path = format!("{PATH}/dismissed/{nana}");
    let r = call(&app, Method::PUT, &path, USER, None).await;
    assert!(r.status.is_success(), "{:?}", r.body);
    assert!(!names(&picks(&app, "media=manga").await).contains(&"Нана"));
    for (query, want) in [("?media=manga", 1), ("", 0)] {
        let r = app
            .get(&format!("{PATH}/dismissed{query}"), TOK_DIARY, USER)
            .await;
        assert_eq!(r.body["items"].as_array().unwrap().len(), want, "{query}");
    }
}

/// «Гуль» (10) → «Гуль 2» (11) → «Гуль 3» (14, источник его знает, а обход популярного — нет) и спин-офф (12) той же истории.
async fn ghoul(pool: &PgPool, mock: &MockShiki) -> TestApp {
    let app = reader(pool, mock).await;
    {
        let mut st = mock.state.lock().unwrap();
        for (id, name, next) in [
            (10, "Гуль", Some("11")),
            (11, "Гуль 2", Some("14")),
            (12, "Гуль: Джек", None),
        ] {
            let mut m = title(id, name, Some("ghoul"), "Action", 100 * id);
            m["status"] = json!("released");
            m["related"] = next.map_or(json!([]), |n| {
                json!([{"relationKind": "sequel", "manga": {"id": n}}, {"relationKind": "spin_off", "manga": {"id": "12"}}])
            });
            st.mangas.insert(id, m);
        }
    }
    app.user_id(USER).await;
    crawl(&app).await;
    app
}

async fn mark(app: &TestApp, name: &str, body: Value) {
    let id: i64 = sqlx::query_scalar("select id from catalog.titles where name_ru = $1")
        .bind(name)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let path = format!("/v1/me/diary/entries/{id}");
    let mut r = call(app, Method::PATCH, &path, USER, Some(body.clone())).await;
    if r.status == StatusCode::NOT_FOUND {
        let mut body = body;
        body["title_id"] = json!(id);
        r = app
            .post("/v1/me/diary/entries", TOK_DIARY, USER, body)
            .await;
    }
    assert!(r.status.is_success(), "{name}: {:?}", r.body);
}

async fn continuations(app: &TestApp) -> Vec<(String, String, bool)> {
    let r = app
        .get(
            &format!("{PATH}/continuations?media=manga"),
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let name = |v: &Value| v["name"].as_str().unwrap().to_string();
    r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            let going = i["in_progress"].as_bool().unwrap();
            (name(&i["title"]), name(&i["after"]), going)
        })
        .collect()
}

/// Части истории «Гуль» в подборе с пометками.
async fn parts(app: &TestApp, query: &str) -> Vec<(String, String)> {
    picks(app, &format!("media=manga{query}"))
        .await
        .iter()
        .filter(|i| i["title"]["name"].as_str().unwrap().starts_with("Гуль"))
        .map(|i| {
            let text = |v: &Value| v.as_str().unwrap().to_string();
            (text(&i["title"]["name"]), text(&i["tag"]))
        })
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[sqlx::test]
async fn the_next_part_is_offered_after_the_one_you_read(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = ghoul(&pool, &mock).await;
    mark(&app, "Гуль", json!({"status": "watching"})).await;
    let next = |going| vec![("Гуль 2".to_string(), "Гуль".to_string(), going)];
    assert_eq!(continuations(&app).await, next(true));
    mark(&app, "Гуль", json!({"status": "completed"})).await;
    assert_eq!(continuations(&app).await, next(false));
    // спин-офф начатой истории не предлагается, соседняя часть — да
    assert_eq!(parts(&app, "").await, pairs(&[("Гуль 2", "sequel")]));
    // у аниме своих продолжений от этого не появилось
    let r = app
        .get(&format!("{PATH}/continuations"), TOK_DIARY, USER)
        .await;
    assert_eq!(r.body["items"], json!([]));

    // брошенное и нелюбимое продолжать не зовём
    for body in [
        json!({"status": "dropped"}),
        json!({"status": "completed", "rating": 2}),
    ] {
        mark(&app, "Гуль", body.clone()).await;
        assert!(continuations(&app).await.is_empty(), "{body}");
        assert!(parts(&app, "").await.is_empty(), "{body}");
    }
}

#[sqlx::test]
async fn whoever_started_from_the_second_part_is_told_about_the_first(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = ghoul(&pool, &mock).await;
    // в планах — ещё не начата: история предлагается целиком, одной записью
    mark(&app, "Гуль 2", json!({"status": "planned"})).await;
    assert_eq!(parts(&app, "").await.len(), 1);
    mark(&app, "Гуль 2", json!({"status": "watching"})).await;
    assert_eq!(parts(&app, "").await, pairs(&[("Гуль", "prequel")]));
    assert!(parts(&app, "&include_prequels=false").await.is_empty());
    assert!(continuations(&app).await.is_empty(), "это не продолжение");
}

#[sqlx::test]
async fn a_sequel_missing_from_the_catalog_is_fetched_for_readers(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = ghoul(&pool, &mock).await;
    let cfg = CatalogConfig {
        refresh_after_secs: 0.0,
        ..CatalogConfig::default()
    };
    let fetch = || sync_linked_manga(&app.pool, &app.providers, &cfg);
    let asked = || mock.count("/api/graphql");
    let before = asked();
    assert_eq!(fetch().await.unwrap(), 0);
    assert_eq!(asked(), before, "никто не читает — не просим");

    // источник номера не вернул: второй раз сразу не спрашиваем
    mark(&app, "Гуль 2", json!({"status": "completed"})).await;
    assert_eq!(fetch().await.unwrap(), 0);
    assert_eq!(fetch().await.unwrap(), 0);
    assert_eq!(asked(), before + 1);

    // источник упал — отметка снимается, и следующий прогон забирает продолжение
    sqlx::query("update catalog.manga_sequels set asked_at = now() - interval '31 days'")
        .execute(&app.pool)
        .await
        .unwrap();
    let mut third = title(14, "Гуль 3", Some("ghoul"), "Action", 5);
    third["related"] = json!([]);
    mock.state.lock().unwrap().mangas.insert(14, third);
    mock.fail_next(5, 500, None);
    assert_eq!(fetch().await.unwrap(), 0);
    mock.fail_next(0, 500, None);
    assert_eq!(fetch().await.unwrap(), 1);
    assert_eq!(
        continuations(&app).await,
        [("Гуль 3".to_string(), "Гуль 2".to_string(), false)]
    );

    // запись, принятая до появления связей, перезапрашивается, даже если манга закончена; принятая после — нет
    sqlx::query(
        "update catalog.source_records set payload = payload - 'sequels' where external_id = '10'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query("update catalog.titles set release_status = 'released'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        sync_manga_titles(&app.pool, &app.providers, &cfg)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sync_manga_titles(&app.pool, &app.providers, &cfg)
            .await
            .unwrap(),
        0
    );
}
