//! Франшиза как сущность каталога: привязка тайтлов, слияние франшиз, подтягивание уже известных тайтлов, привязка по составу AniLiberty.
//! Источники замоканы. Нужны DATABASE_URL и TEST_REDIS_URL.

use crate::common;

use anime_api::services::catalog::franchise_link;
use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    mock::{Mock, Reply},
    shiki::Fixture,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const SHIKI: &str = include_str!("../fixtures/providers/shikimori_search.json");
const LIBERTY: &str = include_str!("../fixtures/providers/anilibria_search.json");
const LIBERTY_FRANCHISE: &str = include_str!("../fixtures/providers/anilibria_franchise.json");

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
    let sql = include_str!("../../migrations/0014_franchises.sql");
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
async fn a_franchise_row_carries_the_average_of_the_rated_entries_only(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    let user = app.user_id(USER).await;
    let t = titles(&app, 5).await;
    link(&app, "shikimori", "a", &[t[0], t[1], t[2]]).await;
    link(&app, "shikimori", "b", &[t[3], t[4]]).await;
    for id in [t[0], t[1], t[2], t[3], t[4]] {
        diary_add(&app, id, "completed").await;
    }
    for (title, rating) in [(t[0], 8_i16), (t[1], 9)] {
        sqlx::query("update diary.entries set rating = $1 where user_id = $2 and title_id = $3")
            .bind(rating)
            .bind(user)
            .bind(title)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    let all = groups(&app, "sort=name").await;
    let avg = |i: usize| all["items"][i]["franchise"]["avg_rating"].as_f64();
    assert_eq!(
        avg(0),
        Some(8.5),
        "неоценённая запись в среднее не входит: {all}"
    );
    assert_eq!(avg(1), None, "ни одной оценки — поля нет: {all}");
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
    // счётчики вкладок по строкам: франшиза — одна строка в каждом статусе, где у неё есть запись; счётчики записей прежние
    let sum = app.get("/v1/me/diary/summary", TOK_DIARY, USER).await.body;
    assert_eq!(sum["total"], 4, "{sum}");
    assert_eq!(
        (
            sum["counts"]["planned"].as_i64(),
            sum["counts"]["watching"].as_i64(),
            sum["counts"]["completed"].as_i64()
        ),
        (Some(2), Some(1), Some(1))
    );
    assert_eq!(sum["grouped_total"], 3, "{sum}");
    assert_eq!(
        (
            sum["grouped"]["planned"].as_i64(),
            sum["grouped"]["watching"].as_i64(),
            sum["grouped"]["completed"].as_i64()
        ),
        (Some(2), Some(1), Some(1)),
        "{sum}"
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
    // все тайтлы франшизы в порядке выхода с отметками дневника: у не добавленных `status` пуст
    let titles: Vec<(String, Option<String>)> = r.body["titles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["name"].as_str().unwrap().to_string(),
                x["status"].as_str().map(str::to_string),
            )
        })
        .collect();
    assert_eq!(
        titles,
        [
            ("Тайтл 0".to_string(), Some("completed".to_string())),
            ("Тайтл 1".to_string(), Some("watching".to_string())),
            ("Тайтл 2".to_string(), None)
        ]
    );
    // франшиза без записей пользователя тоже открывается (экран из карточки тайтла); несуществующая — 404
    let g = link(&app, "shikimori", "c", &[t[3]]).await.unwrap();
    let foreign = app
        .get(&format!("/v1/me/diary/franchises/{g}"), TOK_DIARY, USER)
        .await;
    assert_eq!(foreign.status, StatusCode::OK, "{:?}", foreign.body);
    assert_eq!(foreign.body["entries"].as_array().unwrap().len(), 0);
    assert_eq!(foreign.body["titles"].as_array().unwrap().len(), 1);
    let missing = app
        .get("/v1/me/diary/franchises/999999", TOK_DIARY, USER)
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND, "{:?}", missing.body);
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
    // «только основная история»: по умолчанию выкл, старая форма запроса значение не сбрасывает
    assert_eq!(d.body["main_story_only"], false);
    let on =
        put(json!({"list_public": true, "notify_new_episodes": false, "main_story_only": true}))
            .await;
    assert_eq!(on.body["main_story_only"], true);
    let old_form = put(json!({"list_public": true, "notify_new_episodes": false})).await;
    assert_eq!(
        old_form.body["main_story_only"], true,
        "старый клиент не сбрасывает настройку"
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

#[sqlx::test]
async fn a_title_exposes_its_franchise_only_when_the_franchise_has_two_visible_titles(
    pool: PgPool,
) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 4).await;
    let f = link(&app, "shikimori", "a", &[t[0], t[1], t[2]])
        .await
        .unwrap();
    link(&app, "shikimori", "b", &[t[3]]).await;
    for id in [t[0], t[3]] {
        diary_add(&app, id, "planned").await;
    }
    let card = |id: i64| {
        let app = &app;
        async move {
            app.get(&format!("/v1/catalog/titles/{id}"), TOK_DIARY, USER)
                .await
                .body["title"]["franchise_id"]
                .clone()
        }
    };
    assert_eq!(card(t[0]).await, json!(f));
    assert_eq!(card(t[2]).await, json!(f), "и у тайтла вне дневника");
    assert_eq!(
        card(t[3]).await,
        Value::Null,
        "франшиза из одного тайтла экрана не имеет"
    );
    let e = app
        .get(&format!("/v1/me/diary/entries/{}", t[0]), TOK_DIARY, USER)
        .await;
    assert_eq!(e.body["title"]["franchise_id"], json!(f));
    // скрытые тайтлы не считаются: остался один видимый — кнопки нет
    for id in [t[1], t[2]] {
        sqlx::query("update catalog.titles set is_hidden = true where id = $1")
            .bind(id)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    assert_eq!(card(t[0]).await, Value::Null);
}

// ---------- добавить весь состав ----------

const FRANCHISE_JSON: &str = include_str!("../fixtures/providers/shikimori_franchise.json");

async fn franchise_mock() -> Mock {
    let m = Mock::start().await;
    m.on("POST /api/graphql", vec![Reply::json(SHIKI)]).on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(FRANCHISE_JSON)],
    );
    m
}

async fn add_all(app: &TestApp, franchise: i64, body: Value) -> common::Resp {
    app.post(
        &format!("/v1/me/diary/franchises/{franchise}/add-all"),
        TOK_DIARY,
        USER,
        body,
    )
    .await
}

#[sqlx::test]
async fn add_all_adds_the_missing_titles_of_the_franchise_once_and_is_idempotent(pool: PgPool) {
    let m = franchise_mock().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let first = add(&app, "shikimori", "52299").await;
    let t1 = first.body["entry"]["title"]["id"].as_i64().unwrap();
    let f = franchise_of(&app, t1).await.unwrap();
    let r = add_all(&app, f, json!({"status": "watching"})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (
            r.body["source"].as_str(),
            r.body["added"].as_i64(),
            r.body["existing"].as_i64(),
            r.body["skipped"].as_i64(),
            r.body["limit_reached"].as_bool()
        ),
        (Some("shikimori"), Some(2), Some(1), Some(0), Some(false)),
        "{:?}",
        r.body
    );
    // записи с запрошенным статусом; все тайтлы в одной франшизе, дублей нет
    assert_eq!(app.count("select count(*) from diary.entries").await, 3);
    assert_eq!(
        app.count("select count(*) from diary.entries where status = 'watching'")
            .await,
        2
    );
    assert_eq!(
        app.count("select count(*) from catalog.franchise_titles")
            .await,
        3
    );
    assert_eq!(
        app.count("select count(*) from catalog.franchises").await,
        1
    );
    // повтор: всё уже в дневнике
    let again = add_all(&app, f, json!({})).await;
    assert_eq!(
        (
            again.body["added"].as_i64(),
            again.body["existing"].as_i64()
        ),
        (Some(0), Some(3)),
        "{:?}",
        again.body
    );
    assert_eq!(app.count("select count(*) from diary.entries").await, 3);
    // несуществующая франшиза
    let missing = add_all(&app, 999_999, json!({})).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND, "{:?}", missing.body);
}

#[sqlx::test]
async fn add_all_stops_at_the_plan_limit_and_keeps_what_was_added(pool: PgPool) {
    let m = franchise_mock().await;
    let app = app(pool.clone(), &m).await;
    let uid = app.user_id(USER).await;
    let first = add(&app, "shikimori", "52299").await;
    let f = franchise_of(&app, first.body["entry"]["title"]["id"].as_i64().unwrap())
        .await
        .unwrap();
    // лимит 2: первая запись уже есть, добавится ещё одна, на следующей остановка
    sqlx::query("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit) values ($1, 'diary.max_entries', true, 2)")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    let r = add_all(&app, f, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (r.body["added"].as_i64(), r.body["limit_reached"].as_bool()),
        (Some(1), Some(true)),
        "{:?}",
        r.body
    );
    assert_eq!(app.count("select count(*) from diary.entries").await, 2);
}

#[sqlx::test]
async fn add_all_needs_a_source_that_knows_the_franchise(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    // франшиза из тайтлов, у которых нет идентификатора источника с франшизами
    let t = titles(&app, 2).await;
    sqlx::query("delete from catalog.title_external_ids where title_id = any($1)")
        .bind(&t)
        .execute(&app.pool)
        .await
        .unwrap();
    let f = link(&app, "shikimori", "x", &t).await.unwrap();
    let r = add_all(&app, f, json!({})).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    assert_eq!(app.count("select count(*) from diary.entries").await, 0);
}

// ---------- админ: разъединение ошибочно слитых франшиз ----------

async fn admin(
    app: &TestApp,
    method: axum::http::Method,
    path: &str,
    body: Option<Value>,
) -> common::Resp {
    app.call(method, path, Some(common::TOK_ADMIN), None, body)
        .await
}

/// Слаг Shikimori в сохранённой записи тайтла (из него пересобирается франшиза после роспуска).
async fn set_slug(app: &TestApp, title: i64, ext: &str, slug: &str) {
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

#[sqlx::test]
async fn an_admin_splits_a_franchise_wrongly_merged_through_one_title(pool: PgPool) {
    use axum::http::Method;
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    let t = titles(&app, 4).await; // a1 a2 b1 b2
    for (i, (ext, slug)) in [("1000", "a"), ("1001", "a"), ("1002", "b"), ("1003", "b")]
        .iter()
        .enumerate()
    {
        set_slug(&app, t[i], ext, slug).await;
    }
    link(&app, "shikimori", "a", &[t[0], t[1]]).await;
    link(&app, "shikimori", "b", &[t[2], t[3]]).await;
    // другой источник ошибочно считает a1 и b1 одной франшизой: всё слилось
    let merged = link(&app, "anilibria", "bad", &[t[0], t[2]]).await.unwrap();
    for id in &t {
        assert_eq!(franchise_of(&app, *id).await, Some(merged));
    }
    // b1 — тайтл-мост: его вынимают и блокируют (повтор безвреден)
    let body = json!({"title_id": t[2]});
    let d = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/franchises/detach",
        Some(body.clone()),
    )
    .await;
    assert_eq!(d.status, StatusCode::OK, "{:?}", d.body);
    assert_eq!(
        (d.body["franchise_id"].as_i64(), d.body["blocked"].as_bool()),
        (Some(merged), Some(true))
    );
    let again = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/franchises/detach",
        Some(body),
    )
    .await;
    assert_eq!(again.status, StatusCode::OK);
    assert_eq!(again.body["franchise_id"], Value::Null);
    assert_eq!(franchise_of(&app, t[2]).await, None);
    // роспуск: a1 и a2 по слагу a вместе, b2 по слагу b отдельно, заблокированный b1 вне франшиз
    let r = admin(
        &app,
        Method::POST,
        &format!("/v1/admin/catalog/franchises/{merged}/dissolve"),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (r.body["titles"].as_i64(), r.body["rebuilt"].as_i64()),
        (Some(3), Some(2)),
        "{:?}",
        r.body
    );
    let (fa1, fa2, fb2) = (
        franchise_of(&app, t[0]).await.unwrap(),
        franchise_of(&app, t[1]).await.unwrap(),
        franchise_of(&app, t[3]).await.unwrap(),
    );
    assert_eq!(fa1, fa2);
    assert_ne!(fa1, fb2);
    assert_eq!(
        franchise_of(&app, t[2]).await,
        None,
        "заблокированный тайтл остаётся вне франшиз"
    );
    // блокировка держится: ни слаг, ни состав другого источника его не привязывают и мостом он не служит
    assert_eq!(link(&app, "shikimori", "b", &[t[2]]).await, None);
    let still = link(&app, "anilibria", "bad", &[t[0], t[2]]).await.unwrap();
    assert_eq!(franchise_of(&app, t[0]).await, Some(still));
    assert_ne!(
        franchise_of(&app, t[3]).await,
        Some(still),
        "франшиза b не склеилась снова"
    );
    // снятие запрета возвращает тайтл в его франшизу по слагу
    let allow = admin(
        &app,
        Method::DELETE,
        &format!("/v1/admin/catalog/franchises/blocks/{}", t[2]),
        None,
    )
    .await;
    assert_eq!(allow.status, StatusCode::NO_CONTENT, "{:?}", allow.body);
    assert_eq!(
        franchise_of(&app, t[2]).await,
        franchise_of(&app, t[3]).await
    );
    // аудит всех трёх действий
    for action in [
        "catalog.franchise_detach",
        "catalog.franchise_dissolve",
        "catalog.franchise_allow",
    ] {
        let n: i64 = sqlx::query_scalar("select count(*) from hub.audit_log where action = $1")
            .bind(action)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert!(n >= 1, "{action}");
    }
}

#[sqlx::test]
async fn franchise_admin_endpoints_need_the_admin_scope_and_report_missing_things(pool: PgPool) {
    use axum::http::Method;
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    let t = titles(&app, 1).await;
    // токен бота — 403
    let r = app
        .call(
            Method::POST,
            "/v1/admin/catalog/franchises/detach",
            Some(TOK_DIARY),
            None,
            Some(json!({"title_id": t[0]})),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let bad = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/franchises/detach",
        Some(json!({"title_id": 999_999})),
    )
    .await;
    assert_eq!(bad.status, StatusCode::NOT_FOUND, "{:?}", bad.body);
    let missing = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/franchises/999999/dissolve",
        None,
    )
    .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND, "{:?}", missing.body);
    let unknown = admin(
        &app,
        Method::DELETE,
        "/v1/admin/catalog/franchises/blocks/999999",
        None,
    )
    .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{:?}", unknown.body);
    // отсоединение тайтла, не состоящего во франшизе, только блокирует
    let d = admin(
        &app,
        Method::POST,
        "/v1/admin/catalog/franchises/detach",
        Some(json!({"title_id": t[0]})),
    )
    .await;
    assert_eq!(
        (d.status, d.body["franchise_id"].clone()),
        (StatusCode::OK, Value::Null)
    );
}

#[sqlx::test]
async fn the_franchise_is_named_after_its_main_series_not_an_earlier_clip(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 3).await;
    link(&app, "shikimori", "a", &[t[0], t[1], t[2]]).await;
    // самый ранний — промо-ролик (как «Эхо» у Solo Leveling), потом ТВ-сериал и его фильм
    for (id, kind, date) in [
        (t[0], "pv", "2023-12-01"),
        (t[1], "tv", "2024-01-07"),
        (t[2], "movie", "2024-11-29"),
    ] {
        sqlx::query("update catalog.titles set kind = $2, aired_on = $3::date where id = $1")
            .bind(id)
            .bind(kind)
            .bind(date)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    for id in &t {
        diary_add(&app, *id, "planned").await;
    }
    let g = groups(&app, "sort=name").await;
    assert_eq!(g["items"][0]["franchise"]["name"], "Тайтл 1", "{g}");
    let f = g["items"][0]["franchise"]["id"].as_i64().unwrap();
    let v = app
        .get(&format!("/v1/me/diary/franchises/{f}"), TOK_DIARY, USER)
        .await;
    assert_eq!(v.body["name"], "Тайтл 1", "{}", v.body);
    // в порядке выхода ролик по-прежнему первый в списке, но имя франшизе он не даёт
    assert_eq!(v.body["titles"][0]["name"], "Тайтл 0");
    // без ТВ-сериала имя даёт фильм, без него — самый ранний
    sqlx::query("update catalog.titles set kind = 'special' where id = $1")
        .bind(t[1])
        .execute(&app.pool)
        .await
        .unwrap();
    let v2 = app
        .get(&format!("/v1/me/diary/franchises/{f}"), TOK_DIARY, USER)
        .await;
    assert_eq!(v2.body["name"], "Тайтл 2", "{}", v2.body);
}

// ---------- только основная история ----------

const SHIKI_STORY: &str = include_str!("../fixtures/providers/shikimori_story.json");

/// Shikimori с настоящими связями Solo Leveling: первый запрос GraphQL — связи участников, остальные — их записи (SHIKI: 52299, 59841, 64546).
async fn story_mock() -> Mock {
    let m = Mock::start().await;
    m.on(
        "POST /api/graphql",
        vec![Reply::json(SHIKI_STORY), Reply::json(SHIKI)],
    )
    .on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(FRANCHISE_JSON)],
    );
    m
}

async fn franchise_page(app: &TestApp, source: &str, id: &str, extra: &str) -> common::Resp {
    app.get(
        &format!("/v1/catalog/source-franchise?source={source}&external_id={id}{extra}"),
        TOK_DIARY,
        USER,
    )
    .await
}

fn source_requests(m: &Mock, path: &str) -> usize {
    m.seen().iter().filter(|s| s.path == path).count()
}

async fn put_main_only(app: &TestApp, on: bool) {
    let r = app
        .put(
            "/v1/me/diary/settings",
            TOK_DIARY,
            USER,
            json!({"list_public": false, "notify_new_episodes": false, "main_story_only": on}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["main_story_only"], on);
}

#[sqlx::test]
async fn the_composition_marks_side_stories_and_shows_only_the_main_story_on_request_or_by_setting(
    pool: PgPool,
) {
    let m = story_mock().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let all = franchise_page(&app, "shikimori", "52299", "").await.body;
    let side: Vec<(&str, bool)> = all["items"]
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
    // 59841 — фильм-пересказ (ReAwakening): побочный; сезон 1 и фильм-продолжение — основные
    assert_eq!(
        side,
        [("52299", false), ("59841", true), ("64546", false)],
        "{all}"
    );
    assert_eq!(
        (
            all["main_only"].as_bool(),
            all["side_total"].as_i64(),
            all["total"].as_i64()
        ),
        (Some(false), Some(1), Some(3))
    );
    // по запросу: побочные скрыты, общий счёт и сводка относятся к основной истории
    let main = franchise_page(&app, "shikimori", "52299", "&main_only=true")
        .await
        .body;
    let ids: Vec<&str> = main["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["52299", "64546"], "{main}");
    assert_eq!(
        (
            main["main_only"].as_bool(),
            main["total"].as_i64(),
            main["side_total"].as_i64(),
            main["in_diary"].as_i64()
        ),
        (Some(true), Some(2), Some(1), Some(0))
    );
    let kinds: Vec<(Option<&str>, i64)> = main["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| (k["kind"].as_str(), k["count"].as_i64().unwrap()))
        .collect();
    assert_eq!(kinds.iter().map(|k| k.1).sum::<i64>(), 2);
    assert!(main["year_from"].as_i64() <= main["year_to"].as_i64());
    // настройка пользователя действует без параметра, явный параметр её перекрывает
    put_main_only(&app, true).await;
    let by_setting = franchise_page(&app, "shikimori", "52299", "").await.body;
    assert_eq!(
        (
            by_setting["main_only"].as_bool(),
            by_setting["total"].as_i64()
        ),
        (Some(true), Some(2)),
        "{by_setting}"
    );
    let forced_all = franchise_page(&app, "shikimori", "52299", "&main_only=false")
        .await
        .body;
    assert_eq!(forced_all["total"], 3);
    // связи запрошены один раз (кеш состава), записи — один раз
    assert_eq!(source_requests(&m, "/api/graphql"), 2);
}

#[sqlx::test]
async fn add_from_source_adds_a_franchise_missing_in_the_catalog_and_respects_main_only(
    pool: PgPool,
) {
    let m = story_mock().await;
    let me = app(pool, &m).await;
    me.user_id(USER).await;
    let post = |body: Value| {
        let me = &me;
        async move {
            me.post("/v1/me/diary/franchises/from-source", TOK_DIARY, USER, body)
                .await
        }
    };
    // франшизы в каталоге ещё нет: только основная история — две записи, пересказ не добавлен
    assert_eq!(me.count("select count(*) from catalog.franchises").await, 0);
    let r = post(json!({"source": "shikimori", "external_id": "52299", "main_only": true, "status": "watching"})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (r.body["added"].as_i64(), r.body["existing"].as_i64()),
        (Some(2), Some(0)),
        "{:?}",
        r.body
    );
    assert_eq!(me.count("select count(*) from diary.entries").await, 2);
    assert_eq!(
        me.count("select count(*) from diary.entries where status = 'watching'")
            .await,
        2
    );
    assert_eq!(
        me.count("select count(*) from catalog.franchises").await,
        1,
        "франшиза создана при добавлении"
    );
    // без фильтра добавляется и побочное, ранее добавленное считается как уже было
    let all =
        post(json!({"source": "shikimori", "external_id": "52299", "main_only": false})).await;
    assert_eq!(
        (all.body["added"].as_i64(), all.body["existing"].as_i64()),
        (Some(1), Some(2)),
        "{:?}",
        all.body
    );
    assert_eq!(me.count("select count(*) from diary.entries").await, 3);
    // настройка работает, когда поле не задано
    let m2 = story_mock().await;
    let app2 = app(me.pool.clone(), &m2).await;
    sqlx::query("delete from diary.entries")
        .execute(&app2.pool)
        .await
        .unwrap();
    put_main_only(&app2, true).await;
    let by_setting = app2
        .post(
            "/v1/me/diary/franchises/from-source",
            TOK_DIARY,
            USER,
            json!({"source": "shikimori", "external_id": "52299"}),
        )
        .await;
    assert_eq!(by_setting.body["added"], 2, "{:?}", by_setting.body);
    // источник без франшиз и мусорный идентификатор
    let bad = post(json!({"source": "nope", "external_id": "1"})).await;
    assert_eq!(bad.status, StatusCode::NOT_FOUND, "{:?}", bad.body);
    let junk = post(json!({"source": "shikimori", "external_id": "x"})).await;
    assert_eq!(junk.status, StatusCode::BAD_REQUEST, "{:?}", junk.body);
}

#[sqlx::test]
async fn add_all_by_catalog_franchise_respects_main_only_too(pool: PgPool) {
    let m = story_mock().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    // состав открывается первым: он тянет связи и записи (порядок ответов мока) и кладёт записи в кеш, по которому идёт добавление
    franchise_page(&app, "shikimori", "52299", "").await;
    let first = add(&app, "shikimori", "52299").await;
    let f = franchise_of(&app, first.body["entry"]["title"]["id"].as_i64().unwrap())
        .await
        .unwrap();
    let r = add_all(&app, f, json!({"main_only": true})).await;
    assert_eq!(
        (r.body["added"].as_i64(), r.body["existing"].as_i64()),
        (Some(1), Some(1)),
        "{:?}",
        r.body
    );
    assert_eq!(
        app.count("select count(*) from diary.entries").await,
        2,
        "пересказ не добавлен"
    );
}

/// Мок, который отвечает один раз, а потом «падает» (500): так воспроизводится источник, недоступный, когда кеш состава уже протух.
async fn flaky_story_mock() -> Mock {
    let m = Mock::start().await;
    m.on(
        "POST /api/graphql",
        vec![
            Reply::json(SHIKI_STORY),
            Reply::json(SHIKI),
            Reply::status(500),
        ],
    )
    .on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(FRANCHISE_JSON), Reply::status(500)],
    );
    m
}

/// Забыть кеш состава в Redis (как будто TTL истёк).
async fn expire_composition_cache(app: &TestApp) {
    let mut conn = app.redis.clone();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}srcfr:*", app.config.rate.prefix))
        .query_async(&mut conn)
        .await
        .unwrap();
    for k in keys {
        let _: () = redis::cmd("DEL")
            .arg(k)
            .query_async(&mut conn)
            .await
            .unwrap();
    }
}

async fn diary_view(app: &TestApp, f: i64, q: &str) -> Value {
    app.get(&format!("/v1/me/diary/franchises/{f}{q}"), TOK_DIARY, USER)
        .await
        .body
}

/// Каталог с тремя тайтлами франшизы (52299, 59841 — пересказ, 64546); пересказ в дневнике не нужен. Возвращает франшизу.
async fn story_franchise_in_catalog(app: &TestApp) -> i64 {
    franchise_page(app, "shikimori", "52299", "").await;
    let first = add(app, "shikimori", "52299").await;
    let f = franchise_of(app, first.body["entry"]["title"]["id"].as_i64().unwrap())
        .await
        .unwrap();
    let r = add_all(app, f, json!({"main_only": false})).await;
    assert_eq!(r.body["added"].as_i64(), Some(2), "{:?}", r.body);
    sqlx::query(
        "delete from diary.entries where title_id =
           (select title_id from catalog.title_external_ids where external_id = '59841' limit 1)",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    f
}

#[sqlx::test]
async fn the_diary_franchise_view_hides_side_titles_not_in_the_diary_when_main_only(pool: PgPool) {
    let m = story_mock().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let f = story_franchise_in_catalog(&app).await;
    let all = diary_view(&app, f, "").await;
    assert_eq!(
        (
            all["titles"].as_array().unwrap().len(),
            all["main_only"].as_bool(),
            all["hidden"].as_i64()
        ),
        (3, Some(false), Some(0)),
        "по умолчанию настройка выключена — весь состав: {all}"
    );
    let main = diary_view(&app, f, "?main_only=true").await;
    assert_eq!(
        (
            main["titles"].as_array().unwrap().len(),
            main["titles_total"].as_i64(),
            main["main_only"].as_bool(),
            main["approximate"].as_bool(),
            main["hidden"].as_i64()
        ),
        (2, Some(2), Some(true), Some(false), Some(1)),
        "побочный тайтл вне дневника скрыт: {main}"
    );
    // по настройке — то же самое без параметра
    put_main_only(&app, true).await;
    let by_setting = diary_view(&app, f, "").await;
    assert_eq!(by_setting["hidden"].as_i64(), Some(1), "{by_setting}");
    // свои записи не прячем: добавили пересказ обратно — он виден даже с фильтром
    add_all(&app, f, json!({"main_only": false})).await;
    let with_mine = diary_view(&app, f, "").await;
    assert_eq!(
        (
            with_mine["titles"].as_array().unwrap().len(),
            with_mine["hidden"].as_i64()
        ),
        (3, Some(0)),
        "{with_mine}"
    );
}

/// Регрессия: кеш состава протух, а источник не отвечает — экран франшизы дневника всё равно обязан отфильтровать побочные тайтлы
/// (раньше он молча показывал весь состав). Признак «побочная история» хранится в каталоге.
#[sqlx::test]
async fn the_main_story_filter_of_the_diary_survives_an_expired_cache_and_a_dead_source(
    pool: PgPool,
) {
    let m = flaky_story_mock().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let f = story_franchise_in_catalog(&app).await;
    // признак сохранён в каталоге при чтении состава
    assert_eq!(
        app.count("select count(*) from catalog.franchise_titles where side_story is not null")
            .await,
        3
    );
    expire_composition_cache(&app).await;
    let calls_before = m.count("/api/");
    let main = diary_view(&app, f, "?main_only=true").await;
    assert_eq!(
        (
            main["titles"].as_array().unwrap().len(),
            main["hidden"].as_i64(),
            main["main_only"].as_bool(),
            main["approximate"].as_bool()
        ),
        (2, Some(1), Some(true), Some(false)),
        "фильтр работает без источника: {main}"
    );
    assert_eq!(
        m.count("/api/"),
        calls_before,
        "при известных признаках источник не спрашивают"
    );
}

#[sqlx::test]
async fn without_stored_flags_and_with_a_dead_source_the_filter_still_applies_by_kind_and_says_so(
    pool: PgPool,
) {
    let m = flaky_story_mock().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let f = story_franchise_in_catalog(&app).await;
    sqlx::query("update catalog.franchise_titles set side_story = null")
        .execute(&app.pool)
        .await
        .unwrap();
    expire_composition_cache(&app).await;
    let main = diary_view(&app, f, "?main_only=true").await;
    // по виду пересказ-фильм считается основным, поэтому скрывать нечего; важно, что фильтр включён и ответ честно «приблизительный»
    assert_eq!(
        (main["main_only"].as_bool(), main["approximate"].as_bool()),
        (Some(true), Some(true)),
        "{main}"
    );
}

#[sqlx::test]
async fn a_failed_relations_lookup_is_not_cached_for_the_whole_ttl(pool: PgPool) {
    // GraphQL связей падает на всех трёх коротких попытках, записи участников приходят: состав показываем, но в кеш он попадает ненадолго
    // и признаки в каталог не пишутся
    let m = Mock::start().await;
    m.on(
        "POST /api/graphql",
        vec![
            Reply::status(500),
            Reply::status(500),
            Reply::status(500),
            Reply::json(SHIKI),
        ],
    )
    .on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(FRANCHISE_JSON)],
    );
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let page = franchise_page(&app, "shikimori", "52299", "").await;
    assert_eq!(page.status, StatusCode::OK, "{:?}", page.body);
    let mut conn = app.redis.clone();
    let key = format!("{}srcfr:shikimori:52299", app.config.rate.prefix);
    let ttl: i64 = redis::cmd("TTL")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .unwrap();
    assert!(
        (1..=60).contains(&ttl),
        "состав без связей кешируется не дольше минуты, TTL = {ttl}"
    );
}

#[sqlx::test]
async fn neighbors_are_the_users_entries_of_the_same_franchise_in_release_order(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 5).await;
    link(&app, "shikimori", "n", &[t[0], t[1], t[2], t[3]])
        .await
        .unwrap();
    // в дневнике три из четырёх тайтлов франшизы и ещё один вне франшизы
    for id in [t[0], t[1], t[3], t[4]] {
        diary_add(&app, id, "watching").await;
    }
    let get = |title: i64| {
        let app = &app;
        async move {
            app.get(
                &format!("/v1/me/diary/entries/{title}/neighbors"),
                TOK_DIARY,
                USER,
            )
            .await
            .body
        }
    };
    let mid = get(t[1]).await;
    assert_eq!(
        (
            mid["prev_title_id"].as_i64(),
            mid["next_title_id"].as_i64(),
            mid["index"].as_i64(),
            mid["total"].as_i64()
        ),
        (Some(t[0]), Some(t[3]), Some(2), Some(3)),
        "t[2] не в дневнике, поэтому следующий — t[3]: {mid}"
    );
    // все записи франшизы в порядке выхода: по номеру можно перейти сразу на нужную запись
    let ids: Vec<i64> = mid["title_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    assert_eq!(ids, vec![t[0], t[1], t[3]], "{mid}");
    assert_eq!(
        ids[mid["index"].as_i64().unwrap() as usize - 1],
        t[1],
        "title_ids[index - 1] — эта запись"
    );
    let first = get(t[0]).await;
    assert_eq!(
        (first["prev_title_id"].as_i64(), first["index"].as_i64()),
        (None, Some(1)),
        "{first}"
    );
    let last = get(t[3]).await;
    assert_eq!(last["next_title_id"].as_i64(), None, "{last}");
    // вне франшизы и неизвестный тайтл — без соседей
    for title in [t[4], 987_654_321] {
        let r = get(title).await;
        assert_eq!(
            (
                r["total"].as_i64(),
                r["prev_title_id"].as_i64(),
                r["next_title_id"].as_i64()
            ),
            (Some(0), None, None),
            "{r}"
        );
        assert!(r["title_ids"].as_array().unwrap().is_empty(), "{r}");
    }
}

// ---------- франшизы для фильтра над списком ----------

async fn chips(app: &TestApp, query: &str) -> Value {
    let r = app
        .get(&format!("/v1/me/diary/franchises?{query}"), TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

fn chip_rows(b: &Value) -> Vec<String> {
    b["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            format!(
                "{}:{}/{}",
                i["name"].as_str().unwrap(),
                i["matching_count"],
                i["entries_count"]
            )
        })
        .collect()
}

#[sqlx::test]
async fn the_franchise_filter_lists_groups_of_two_or_more_entries_with_counts_per_status(
    pool: PgPool,
) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 6).await;
    link(&app, "shikimori", "a", &[t[0], t[1], t[2]]).await;
    link(&app, "shikimori", "b", &[t[3], t[4]]).await;
    diary_add(&app, t[0], "completed").await;
    diary_add(&app, t[1], "watching").await;
    diary_add(&app, t[3], "planned").await;
    diary_add(&app, t[4], "planned").await;
    diary_add(&app, t[5], "planned").await; // вне франшиз
    assert_eq!(
        chip_rows(&chips(&app, "").await),
        ["Тайтл 0:2/2", "Тайтл 3:2/2"],
        "без статуса считаются все записи; одиночная запись и вне франшиз в список не попадают"
    );
    assert_eq!(
        chip_rows(&chips(&app, "status=watching").await),
        ["Тайтл 0:1/2", "Тайтл 3:0/2"],
        "франшиза без записей нужного статуса остаётся, со счётчиком 0 (вкладка пуста)"
    );
    // тот же состав, что у сгруппированного списка: id франшиз совпадают
    let from_groups: Vec<i64> = groups(&app, "sort=name").await["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["franchise"]["id"].as_i64())
        .collect();
    let from_chips: Vec<i64> = chips(&app, "").await["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_i64().unwrap())
        .collect();
    assert_eq!(from_groups, from_chips);
}

#[sqlx::test]
async fn the_franchise_filter_ignores_other_users_hidden_titles_and_bad_status(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    app.user_id(USER + 1).await;
    let t = titles(&app, 3).await;
    link(&app, "shikimori", "a", &[t[0], t[1], t[2]]).await;
    diary_add(&app, t[0], "watching").await;
    let other = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            USER + 1,
            json!({"title_id": t[1], "status": "planned"}),
        )
        .await;
    assert!(other.status.is_success());
    assert!(
        chips(&app, "").await["items"]
            .as_array()
            .unwrap()
            .is_empty(),
        "одна запись пользователя в франшизе — не группа; чужие записи не считаются"
    );
    diary_add(&app, t[2], "planned").await;
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(t[2])
        .execute(&app.pool)
        .await
        .unwrap();
    assert!(
        chips(&app, "").await["items"]
            .as_array()
            .unwrap()
            .is_empty(),
        "18+ не считается в группе"
    );
    let bad = app
        .get("/v1/me/diary/franchises?status=nope", TOK_DIARY, USER)
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn catalog_search_results_carry_their_franchise_so_the_site_can_group_them(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 4).await;
    let f = link(&app, "shikimori", "a", &[t[0], t[1], t[2]])
        .await
        .unwrap();
    link(&app, "shikimori", "b", &[t[3]]).await;
    let r = app
        .get("/v1/catalog/search?q=Title&limit=20", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let items = r.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 4, "{:?}", r.body);
    let franchise_of_item = |id: i64| {
        items
            .iter()
            .find(|i| i["id"] == json!(id))
            .map(|i| i["franchise_id"].clone())
            .unwrap()
    };
    for id in [t[0], t[1], t[2]] {
        assert_eq!(franchise_of_item(id), json!(f));
    }
    assert_eq!(
        franchise_of_item(t[3]),
        Value::Null,
        "франшиза из одного тайтла не считается"
    );
}

#[sqlx::test]
async fn the_common_search_answers_from_the_catalog_and_groups_its_franchises(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    app.user_id(USER).await;
    let t = titles(&app, 4).await;
    let f = link(&app, "shikimori", "a", &[t[0], t[1], t[2]])
        .await
        .unwrap();
    let r = app
        .get("/v1/catalog/source-search?q=Title&limit=3", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    // источник не назван: нашлось в каталоге, к чужим сайтам не ходим
    assert_eq!(
        (&r.body["source"], &r.body["status"], &r.body["has_more"]),
        (&json!("catalog"), &json!("ok"), &json!(true))
    );
    assert!(m.seen().is_empty(), "{:?}", m.seen());
    let next = app
        .get(
            "/v1/catalog/source-search?source=catalog&q=Title&limit=3&page=2",
            TOK_DIARY,
            USER,
        )
        .await;
    let ids: std::collections::BTreeSet<i64> = [&r, &next]
        .iter()
        .flat_map(|p| p.body["items"].as_array().unwrap())
        .map(|i| i["title_id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, t.iter().copied().collect(), "страницы не повторяются");
    let all = app
        .get(
            "/v1/catalog/source-search?q=Title&limit=20",
            TOK_DIARY,
            USER,
        )
        .await;
    let groups = all.body["franchises"].as_array().unwrap();
    assert_eq!(groups.len(), 2, "{groups:?}");
    let franchise = groups.iter().find(|g| g["titles"] == 3).unwrap();
    assert_eq!(franchise["franchise_id"], json!(f));
    let single = groups.iter().find(|g| g["titles"] == 1).unwrap();
    assert!(single["franchise_id"].is_null() && single["title_id"] == json!(t[3]));
}
