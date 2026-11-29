//! Франшиза как сущность каталога: привязка тайтлов, слияние франшиз, подтягивание уже известных тайтлов, привязка по составу AniLiberty.
//! Источники замоканы. Нужны DATABASE_URL и TEST_REDIS_URL.

mod common;

use anime_api::services::catalog::franchise_link;
use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    mock::{Mock, Reply},
    shiki::Fixture,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const SHIKI: &str = include_str!("fixtures/providers/shikimori_search.json");
const LIBERTY: &str = include_str!("fixtures/providers/anilibria_search.json");
const LIBERTY_FRANCHISE: &str = include_str!("fixtures/providers/anilibria_franchise.json");

const USER: i64 = 7901;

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

async fn franchise_of(app: &TestApp, title_id: i64) -> Option<i64> {
    sqlx::query_scalar("select franchise_id from catalog.franchise_titles where title_id = $1")
        .bind(title_id)
        .fetch_optional(&app.pool)
        .await
        .unwrap()
}

async fn keys_of(app: &TestApp, franchise: i64) -> Vec<String> {
    sqlx::query_scalar(
        "select provider || ':' || key from catalog.franchise_keys where franchise_id = $1 order by 1",
    )
    .bind(franchise)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn link(app: &TestApp, provider: &str, key: &str, titles: &[i64]) -> Option<i64> {
    let mut tx = app.pool.begin().await.unwrap();
    let id = franchise_link::link(&mut tx, provider, key, titles)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    id
}

async fn titles(app: &TestApp, n: usize) -> Vec<i64> {
    let mut out = Vec::new();
    for i in 0..n {
        out.push(
            app.seed(&Fixture::new(
                1000 + i as i64,
                &format!("Title {i}"),
                &format!("Тайтл {i}"),
                "released",
            ))
            .await,
        );
    }
    out
}

#[sqlx::test]
async fn linking_creates_attaches_is_idempotent_and_keeps_one_franchise_per_title(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    let t = titles(&app, 4).await;
    let a = link(&app, "shikimori", "slug", &[t[0], t[1]])
        .await
        .unwrap();
    assert_eq!(
        (
            franchise_of(&app, t[0]).await,
            franchise_of(&app, t[1]).await
        ),
        (Some(a), Some(a))
    );
    // повтор ничего не меняет; новый тайтл с тем же ключом подтягивается в ту же франшизу
    assert_eq!(
        link(&app, "shikimori", "slug", &[t[0], t[1]]).await,
        Some(a)
    );
    assert_eq!(link(&app, "shikimori", "slug", &[t[2]]).await, Some(a));
    assert_eq!(franchise_of(&app, t[2]).await, Some(a));
    assert_eq!(
        app.count("select count(*) from catalog.franchises").await,
        1
    );
    // пустой ключ и пустой список — без последствий
    assert_eq!(link(&app, "shikimori", "  ", &[t[3]]).await, None);
    assert_eq!(link(&app, "shikimori", "x", &[]).await, None);
    assert_eq!(franchise_of(&app, t[3]).await, None);
}

#[sqlx::test]
async fn franchises_that_share_a_title_or_a_key_are_merged_into_the_older_one(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    let t = titles(&app, 4).await;
    let a = link(&app, "shikimori", "a", &[t[0], t[1]]).await.unwrap();
    let b = link(&app, "anilibria", "uuid-b", &[t[2]]).await.unwrap();
    assert_ne!(a, b);
    // другой источник называет одной франшизой тайтлы из обеих: слияние в более раннюю (меньший id), ключи и тайтлы переезжают
    let merged = link(&app, "annict", "7", &[t[1], t[2], t[3]])
        .await
        .unwrap();
    assert_eq!(merged, a.min(b));
    for id in &t {
        assert_eq!(franchise_of(&app, *id).await, Some(merged), "title {id}");
    }
    assert_eq!(
        app.count("select count(*) from catalog.franchises").await,
        1,
        "лишняя франшиза удалена"
    );
    assert_eq!(
        keys_of(&app, merged).await,
        ["anilibria:uuid-b", "annict:7", "shikimori:a"]
    );
    // тот же ключ у другого источника уже привязан к слитой франшизе: новый тайтл попадает в неё
    let extra = app
        .seed(&Fixture::new(2000, "Extra", "Ещё", "released"))
        .await;
    assert_eq!(link(&app, "shikimori", "a", &[extra]).await, Some(merged));
}

#[sqlx::test]
async fn titles_added_from_shikimori_join_the_franchise_of_their_slug(pool: PgPool) {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)]);
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let first = add(&app, "shikimori", "52299").await;
    assert_eq!(first.status, StatusCode::CREATED, "{:?}", first.body);
    let t1 = first.body["entry"]["title"]["id"].as_i64().unwrap();
    let f = franchise_of(&app, t1)
        .await
        .expect("тайтл привязан к франшизе по слагу");
    assert_eq!(keys_of(&app, f).await, ["shikimori:solo_leveling"]);
    // следующий сезон того же слага — в ту же франшизу; повторное добавление франшизу не множит
    let second = add(&app, "shikimori", "59841").await;
    let t2 = second.body["entry"]["title"]["id"].as_i64().unwrap();
    assert_eq!(franchise_of(&app, t2).await, Some(f));
    add(&app, "shikimori", "59841").await;
    assert_eq!(
        app.count("select count(*) from catalog.franchises").await,
        1
    );
    assert_eq!(
        app.count("select count(*) from catalog.franchise_titles")
            .await,
        2
    );
}

#[sqlx::test]
async fn adding_from_anilibria_links_the_known_members_and_joins_franchises_of_both_sources(
    pool: PgPool,
) {
    // Shikimori относит 52299 и 59841 к разным франшизам; AniLiberty считает их одной: франшизы сливаются
    let mut doc: Value = serde_json::from_str(SHIKI).unwrap();
    doc["data"]["animes"][0]["franchise"] = json!("slug_a");
    doc["data"]["animes"][1]["franchise"] = json!("slug_b");
    let mut fr: Value = serde_json::from_str(LIBERTY_FRANCHISE).unwrap();
    let releases = fr[0]["franchise_releases"].as_array_mut().unwrap();
    let shiki_ids = [52299, 59841, 990001, 990002];
    for (i, r) in releases.iter_mut().enumerate() {
        r["release"]["shikimori"]["id"] = json!(shiki_ids[i]);
        r["release"]["mal"]["id"] = json!(shiki_ids[i]);
    }
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(&doc.to_string())])
        .on("GET /anime/releases/list", vec![Reply::json(LIBERTY)])
        .on(
            "GET /anime/franchises/release/9600",
            vec![Reply::json(&fr.to_string())],
        );
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let a = add(&app, "shikimori", "52299").await.body["entry"]["title"]["id"]
        .as_i64()
        .unwrap();
    let b = add(&app, "shikimori", "59841").await.body["entry"]["title"]["id"]
        .as_i64()
        .unwrap();
    let (fa, fb) = (
        franchise_of(&app, a).await.unwrap(),
        franchise_of(&app, b).await.unwrap(),
    );
    assert_ne!(fa, fb, "до AniLiberty франшизы разные");
    // AniLiberty 9600 — это 52299; его франшиза содержит и 59841, который каталог уже знает
    let r = add(&app, "anilibria", "9600").await;
    assert!(
        r.status == StatusCode::OK || r.status == StatusCode::CREATED,
        "{:?}",
        r.body
    );
    let merged = franchise_of(&app, a).await.unwrap();
    assert_eq!(franchise_of(&app, b).await, Some(merged));
    assert_eq!(
        app.count("select count(*) from catalog.franchises").await,
        1
    );
    let keys = keys_of(&app, merged).await;
    assert!(
        keys.iter().any(|k| k == "shikimori:slug_a")
            && keys.iter().any(|k| k == "shikimori:slug_b")
            && keys.iter().any(|k| k.starts_with("anilibria:")),
        "{keys:?}"
    );
    // участники AniLiberty, которых нет в каталоге, не создаются
    assert_eq!(app.count("select count(*) from catalog.titles").await, 2);
}

#[sqlx::test]
async fn the_migration_backfills_franchises_from_stored_shikimori_records_and_is_idempotent(
    pool: PgPool,
) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    let t = titles(&app, 3).await;
    // записи источника с слагом франшизы (как у синхронизированных до появления франшиз): у двух тайтлов один слаг, у третьего другой
    for (title, ext, slug) in [
        (t[0], "1000", "alpha"),
        (t[1], "1001", "alpha"),
        (t[2], "1002", "beta"),
    ] {
        sqlx::query(
            "insert into catalog.source_records (provider, media_type, external_id, title_id, payload, payload_hash)
             values ('shikimori', 'anime', $1, $2, $3, 'h')
             on conflict (provider, media_type, external_id) do update set payload = excluded.payload, title_id = excluded.title_id",
        )
        .bind(ext)
        .bind(title)
        .bind(json!({"franchise": slug}))
        .execute(&app.pool)
        .await
        .unwrap();
    }
    let sql = include_str!("../migrations/0014_franchises.sql");
    sqlx::raw_sql(sql).execute(&app.pool).await.unwrap();
    sqlx::raw_sql(sql).execute(&app.pool).await.unwrap(); // повторное применение безвредно
    let (a0, a1, b) = (
        franchise_of(&app, t[0]).await.unwrap(),
        franchise_of(&app, t[1]).await.unwrap(),
        franchise_of(&app, t[2]).await.unwrap(),
    );
    assert_eq!(a0, a1);
    assert_ne!(a0, b);
    assert_eq!(keys_of(&app, a0).await, ["shikimori:alpha"]);
    assert_eq!(
        app.count("select count(*) from catalog.franchises").await,
        2
    );
}

// ---------- список дневника по франшизам ----------

async fn diary_add(app: &TestApp, title: i64, status: &str) {
    let r = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            USER,
            json!({"title_id": title, "status": status}),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
}

async fn groups(app: &TestApp, query: &str) -> Value {
    let r = app
        .get(&format!("/v1/me/diary/groups?{query}"), TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

fn kinds(b: &Value) -> Vec<String> {
    b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(
            |i| match (i["franchise"].as_object(), i["entry"].as_object()) {
                (Some(f), None) => {
                    format!("F:{}:{}", f["name"].as_str().unwrap(), f["entries_count"])
                }
                (None, Some(e)) => format!("E:{}", e["title"]["name"].as_str().unwrap()),
                _ => "?".into(),
            },
        )
        .collect()
}

#[sqlx::test]
async fn the_diary_groups_two_or_more_entries_of_a_franchise_and_keeps_the_rest_as_rows(
    pool: PgPool,
) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 5).await; // Тайтл 0..4
    link(&app, "shikimori", "a", &[t[0], t[1], t[2]]).await;
    link(&app, "shikimori", "b", &[t[3]]).await; // франшиза из одного тайтла
    diary_add(&app, t[0], "completed").await;
    diary_add(&app, t[1], "watching").await;
    diary_add(&app, t[3], "planned").await;
    diary_add(&app, t[4], "planned").await; // вне франшиз
    let all = groups(&app, "sort=name").await;
    assert_eq!(
        kinds(&all),
        ["F:Тайтл 0:2", "E:Тайтл 3", "E:Тайтл 4"],
        "две записи франшизы — одна строка с названием первого сезона; одна запись франшизы — обычная строка: {all}"
    );
    let f = &all["items"][0]["franchise"];
    assert_eq!(
        (f["completed_count"].as_i64(), f["entries_count"].as_i64()),
        (Some(1), Some(2))
    );
    // вкладка статуса: группа видна, если в ней есть запись этого статуса; запись другого статуса во вкладку не попадает
    assert_eq!(
        kinds(&groups(&app, "status=watching").await),
        ["F:Тайтл 0:2"]
    );
    assert_eq!(
        kinds(&groups(&app, "status=completed").await),
        ["F:Тайтл 0:2"]
    );
    assert_eq!(
        kinds(&groups(&app, "status=planned&sort=name").await),
        ["E:Тайтл 3", "E:Тайтл 4"]
    );
    assert_eq!(
        kinds(&groups(&app, "status=dropped").await),
        Vec::<String>::new()
    );
    // запись, добавленная позже, подтягивается в группу сама
    diary_add(&app, t[2], "planned").await;
    assert_eq!(kinds(&groups(&app, "sort=name").await)[0], "F:Тайтл 0:3");
}

#[sqlx::test]
async fn the_grouped_list_pages_by_cursor_in_both_sorts_without_losing_or_repeating_rows(
    pool: PgPool,
) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 7).await;
    link(&app, "shikimori", "a", &[t[0], t[1]]).await;
    link(&app, "shikimori", "b", &[t[2], t[3]]).await;
    for id in &t {
        diary_add(&app, *id, "planned").await;
    }
    for sort in ["name", "recent"] {
        let mut seen: Vec<String> = Vec::new();
        let mut cursor = String::new();
        for _ in 0..6 {
            let q = if cursor.is_empty() {
                format!("sort={sort}&limit=2")
            } else {
                format!("sort={sort}&limit=2&cursor={cursor}")
            };
            let b = groups(&app, &q).await;
            seen.extend(kinds(&b));
            match b["next_cursor"].as_str() {
                Some(c) => cursor = c.to_string(),
                None => break,
            }
        }
        // 2 франшизы по 2 записи и 3 одиночные: 5 строк, каждая один раз
        assert_eq!(seen.len(), 5, "{sort}: {seen:?}");
        let mut uniq = seen.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), 5, "{sort}: повторы {seen:?}");
    }
    // испорченный курсор и размер страницы
    assert_eq!(
        app.get("/v1/me/diary/groups?cursor=%25%25", TOK_DIARY, USER)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        app.get("/v1/me/diary/groups?limit=0", TOK_DIARY, USER)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
}

#[sqlx::test]
async fn the_franchise_view_lists_the_users_entries_in_release_order_and_hides_foreign_franchises(
    pool: PgPool,
) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 4).await;
    let f = link(&app, "shikimori", "a", &[t[0], t[1], t[2]])
        .await
        .unwrap();
    diary_add(&app, t[1], "watching").await;
    diary_add(&app, t[0], "completed").await;
    let r = app
        .get(&format!("/v1/me/diary/franchises/{f}"), TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let names: Vec<&str> = r.body["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["title"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Тайтл 0", "Тайтл 1"], "{}", r.body);
    assert_eq!(
        (r.body["name"].as_str(), r.body["titles_total"].as_i64()),
        (Some("Тайтл 0"), Some(3))
    );
    // чужая (для этого пользователя пустая) и несуществующая франшиза — 404
    let g = link(&app, "shikimori", "c", &[t[3]]).await.unwrap();
    for id in [g, 999_999] {
        let r = app
            .get(&format!("/v1/me/diary/franchises/{id}"), TOK_DIARY, USER)
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{id}: {:?}", r.body);
    }
}

#[sqlx::test]
async fn adult_titles_do_not_count_in_groups_or_in_the_franchise_view(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 3).await;
    let f = link(&app, "shikimori", "a", &[t[0], t[1], t[2]])
        .await
        .unwrap();
    for id in &t {
        diary_add(&app, *id, "planned").await;
    }
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(t[1])
        .execute(&app.pool)
        .await
        .unwrap();
    let b = groups(&app, "sort=name").await;
    assert_eq!(kinds(&b), ["F:Тайтл 0:2"], "{b}");
    let v = app
        .get(&format!("/v1/me/diary/franchises/{f}"), TOK_DIARY, USER)
        .await;
    assert_eq!(v.body["entries"].as_array().unwrap().len(), 2);
    assert_eq!(v.body["titles_total"], 2);
}

#[sqlx::test]
async fn settings_keep_old_clients_working_and_validate_the_preferred_source(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    let d = app.get("/v1/me/diary/settings", TOK_DIARY, USER).await;
    assert_eq!(
        (
            d.body["group_franchises"].clone(),
            d.body["preferred_source"].clone()
        ),
        (json!(true), Value::Null)
    );
    // старая форма запроса: новые поля не затираются
    let put = |body: Value| {
        let app = &app;
        async move {
            app.put("/v1/me/diary/settings", TOK_DIARY, USER, body)
                .await
        }
    };
    let r = put(json!({"list_public": false, "notify_new_episodes": false, "group_franchises": false, "preferred_source": "anilibria"})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (
            r.body["group_franchises"].clone(),
            r.body["preferred_source"].clone()
        ),
        (json!(false), json!("anilibria"))
    );
    let old = put(json!({"list_public": true, "notify_new_episodes": false})).await;
    assert_eq!(
        (
            old.body["group_franchises"].clone(),
            old.body["preferred_source"].clone(),
            old.body["list_public"].clone()
        ),
        (json!(false), json!("anilibria"), json!(true)),
        "старый клиент не сбрасывает новые настройки"
    );
    // пустая строка сбрасывает источник; недопущенный и неизвестный — 400
    let cleared =
        put(json!({"list_public": true, "notify_new_episodes": false, "preferred_source": ""}))
            .await;
    assert_eq!(cleared.body["preferred_source"], Value::Null);
    for bad in ["mal", "nope"] {
        let r = put(
            json!({"list_public": true, "notify_new_episodes": false, "preferred_source": bad}),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
    }
}
