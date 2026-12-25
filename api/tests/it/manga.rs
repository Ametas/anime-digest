//! Манга лежит в той же таблице, что и аниме (`docs/manga/README.md`), и не должна протекать в аниме. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::jobs::catalog::{CatalogConfig, sync_manga_titles};
use anime_api::openapi::ApiDoc;
use axum::http::{Method, StatusCode};
use common::{
    TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::BTreeSet;
use utoipa::OpenApi;

pub(crate) const USER: i64 = 7940;
const NAME: &str = "Лазутчик";

/// Все ручки чтения для людей из спецификации: новая попадёт в проверку сама. Админские пропускаем: администратору видно всё.
fn readers(title: i64) -> Vec<String> {
    let doc: Value = serde_json::to_value(ApiDoc::openapi()).unwrap();
    let mut out = vec![];
    for (path, methods) in doc["paths"].as_object().unwrap() {
        let get = &methods["get"];
        if get.is_null() || path.contains("/admin") {
            continue;
        }
        let mut path = path
            .replace("{title_id}", &title.to_string())
            .replace("titles/{id}", &format!("titles/{title}"));
        if path.contains('{') {
            continue;
        }
        let params = get["parameters"].as_array().cloned().unwrap_or_default();
        let query: Vec<String> = params
            .iter()
            .filter(|p| p["in"] == "query")
            .filter_map(|p| match p["name"].as_str().unwrap() {
                "q" => Some(format!("q={}", NAME.to_lowercase())),
                "source" => Some("source=catalog".into()),
                "title" | "title_id" => Some(format!("{}={title}", p["name"].as_str().unwrap())),
                _ => None,
            })
            .collect();
        if !query.is_empty() {
            path = format!("{path}?{}", query.join("&"));
        }
        out.push(path);
    }
    out
}

/// Ручки, в ответе которых есть наш тайтл. Каждый проход — новый процесс: публичные страницы держат ответ в памяти 10 минут.
async fn seen(pool: &PgPool, title: i64) -> BTreeSet<String> {
    let app = TestApp::with_vars(
        pool.clone(),
        &[
            ("CATALOG_PROVIDERS", "shikimori,anilibria"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
            ("DUB_SUBSCRIPTIONS_ENABLED", "true"),
            ("RECOMMENDATIONS_ENABLED", "true"),
        ],
    )
    .await;
    let mut found = BTreeSet::new();
    for path in readers(title) {
        let r = app.get(&path, TOK_DIARY, USER).await;
        assert!(r.status.as_u16() < 500, "{path}: {} {:?}", r.status, r.body);
        if r.body.to_string().contains(NAME) {
            found.insert(path);
        }
    }
    found
}

#[sqlx::test]
async fn manga_is_invisible_everywhere_until_it_is_asked_for(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let user = app.user_id(USER).await;
    let mut fixture = Fixture::new(5114, "Lazutchik", NAME, "ongoing").episodes(12, 5);
    fixture.members = 900_000;
    let title = app.seed(&fixture).await;
    // второго в дневнике нет: такие предлагает подбор
    let mut other = Fixture::new(
        5115,
        "Lazutchik 2",
        &format!("{NAME} возвращается"),
        "released",
    );
    other.members = 800_000;
    let titles = [title, app.seed(&other).await];
    // тайтл заметен отовсюду: смотрят, оценили, подписались, скрыли из подбора, серия выходит сегодня
    for sql in [
        "insert into diary.entries (user_id, title_id, status, progress, rating) values ($1, $2, 'watching', 3, 9)",
        "insert into notify.subscriptions (user_id, title_id) values ($1, $2)",
        "insert into diary.recommendation_dismissals (user_id, title_id) values ($1, $2)",
        "insert into diary.dub_subscriptions (user_id, title_id) values ($1, $2)",
    ] {
        sqlx::query(sql)
            .bind(user)
            .bind(title)
            .execute(&app.pool)
            .await
            .unwrap_or_else(|e| panic!("{sql}: {e}"));
    }
    sqlx::query("insert into catalog.schedule_events (title_id, provider, kind, episode, at) values ($1, 'shikimori', 'air_jp', 6, now() + interval '1 hour')")
        .bind(title)
        .execute(&app.pool)
        .await
        .unwrap();

    let anime = seen(&pool, title).await;
    // проверка сама себя: пока это аниме, его видно, иначе «манги нигде нет» ничего не доказывает
    for path in [
        "/v1/catalog/search?q=лазутчик",
        "/v1/me/diary/entries",
        "/v1/me/diary/dub-subscriptions",
        "/v1/me/notify/subscriptions",
        "/v1/me/recommendations",
        "/v1/me/recommendations/dismissed",
        "/v1/me/schedule",
        "/v1/public/titles/popular",
        "/v1/site/popular",
    ] {
        assert!(anime.contains(path), "{path} не проверен: {anime:#?}");
    }

    for sql in [
        "update catalog.titles set media_type = 'manga' where id = any($1)",
        "update catalog.title_external_ids set media_type = 'manga' where title_id = any($1)",
        "update catalog.source_records set media_type = 'manga' where title_id = any($1)",
    ] {
        sqlx::query(sql)
            .bind(titles.as_slice())
            .execute(&app.pool)
            .await
            .unwrap();
    }
    // Карточка и своя запись по номеру тайтла остаются доступными: человек сам её открыл. Без входа — нет.
    let own = BTreeSet::from([
        format!("/v1/catalog/titles/{title}"),
        format!("/v1/me/diary/entries/{title}"),
    ]);
    assert_eq!(seen(&pool, title).await, own, "манга протекла");
}

const FROM_SOURCE: &str = "/v1/me/diary/entries/from-source";

pub(crate) fn manga(id: i64, name: &str, russian: &str) -> Value {
    json!({
        "id": id.to_string(), "malId": id.to_string(), "name": name, "russian": russian, "kind": "manga", "score": 9.4,
        "status": "ongoing", "chapters": 0, "volumes": 0, "airedOn": {"date": "1989-08-25"}, "isCensored": false,
        "genres": [{"id": "56", "name": "Action", "russian": "Экшен", "kind": "genre"}], "franchise": "berserk", "related": []
    })
}

/// Приложение с включённой мангой. На Shikimori под номером 2 есть и аниме, и манга: это разные тайтлы.
pub(crate) async fn reader(pool: &PgPool, mock: &MockShiki) -> TestApp {
    mock.add(Fixture::new(2, "Anime Two", "Аниме два", "released"));
    mock.state
        .lock()
        .unwrap()
        .mangas
        .insert(2, manga(2, "Berserk", "Берсерк"));
    TestApp::with_vars(
        pool.clone(),
        &[
            ("SHIKIMORI_BASE_URL", mock.url.as_str()),
            ("SHIKIMORI_RPS", "5"),
            ("MANGA_ENABLED", "true"),
            ("RECOMMENDATIONS_ENABLED", "true"),
        ],
    )
    .await
}

fn from_shikimori(media: &str) -> Value {
    json!({"source": "shikimori", "external_id": "2", "media": media, "status": "watching"})
}

#[sqlx::test]
async fn manga_is_added_from_the_source_and_read_by_chapters_and_volumes(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    let anime = app
        .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("anime"))
        .await;
    assert_eq!(anime.status, StatusCode::CREATED, "{:?}", anime.body);
    let r = app
        .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("manga"))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let entry = &r.body["entry"];
    assert_eq!(entry["title"]["name"], "Берсерк");
    assert_ne!(entry["title"]["id"], anime.body["entry"]["title"]["id"]);
    assert_eq!(
        entry["title"]["manga"],
        json!({"chapters_total": null, "volumes_total": null})
    );
    assert_eq!(anime.body["entry"]["title"]["manga"], Value::Null);
    let path = format!("/v1/me/diary/entries/{}", entry["title"]["id"]);

    // выходящую мангу можно отмечать, хотя сколько в ней глав, источник не знает
    let patch = |body| {
        app.call(
            Method::PATCH,
            &path,
            Some(TOK_DIARY),
            Some(USER),
            Some(body),
        )
    };
    let r = patch(json!({"progress": 386})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = patch(json!({"progress_volumes": 43})).await;
    assert_eq!(
        (
            &r.body["progress"],
            &r.body["progress_volumes"],
            &r.body["status"]
        ),
        (&json!(386), &json!(43), &json!("watching"))
    );
    let journal: Vec<String> = sqlx::query_scalar("select e.kind from diary.events e join catalog.titles t on t.id = e.title_id where t.media_type = 'manga' order by e.id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(journal, ["added", "progress", "volumes"]);

    // манга закончилась: число глав приходит само, последний том завершает запись
    {
        let mut st = mock.state.lock().unwrap();
        let berserk = st.mangas.get_mut(&2).unwrap();
        berserk["status"] = json!("released");
        berserk["chapters"] = json!(400);
        berserk["volumes"] = json!(45);
    }
    let cfg = CatalogConfig {
        refresh_after_secs: 0.0,
        ..CatalogConfig::default()
    };
    let refreshed = sync_manga_titles(&pool, &app.providers, &cfg).await;
    assert_eq!(refreshed.unwrap(), 1);
    let r = patch(json!({"progress_volumes": 46})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    let r = patch(json!({"progress_volumes": 45})).await;
    assert_eq!(
        (&r.body["progress"], &r.body["status"]),
        (&json!(400), &json!("completed"))
    );
    let again = sync_manga_titles(&pool, &app.providers, &cfg).await;
    assert_eq!(again.unwrap(), 0, "законченную больше не спрашиваем");

    // аниме с тем же номером не задето, во франшизу манга не попала, в списке дневника аниме её нет
    let r = app.get("/v1/me/diary/entries", TOK_DIARY, USER).await;
    assert_eq!(r.body["items"].as_array().unwrap().len(), 1, "{:?}", r.body);
    assert_eq!(
        app.count("select count(*) from catalog.franchise_titles")
            .await,
        0
    );
    let volumes = json!({"progress_volumes": 1});
    let anime_path = format!(
        "/v1/me/diary/entries/{}",
        anime.body["entry"]["title"]["id"]
    );
    let r = app
        .call(
            Method::PATCH,
            &anime_path,
            Some(TOK_DIARY),
            Some(USER),
            Some(volumes),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
}

#[sqlx::test]
async fn manga_has_its_own_limit(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    let state = async || -> Vec<(String, Option<i64>, i64)> {
        let r = app.get("/v1/me/entitlements", TOK_DIARY, USER).await;
        let mut out: Vec<_> = r.body["features"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["key"].as_str().unwrap().starts_with("diary.max_"))
            .map(|f| {
                (
                    f["key"].as_str().unwrap().to_string(),
                    f["limit"].as_i64(),
                    f["used"].as_i64().unwrap(),
                )
            })
            .collect();
        out.sort();
        out
    };
    let used = |anime, manga| {
        vec![
            ("diary.max_entries".to_string(), Some(300), anime),
            ("diary.max_manga_entries".to_string(), Some(500), manga),
        ]
    };
    assert_eq!(state().await, used(0, 0));
    let r = app
        .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("manga"))
        .await;
    assert_eq!(state().await, used(0, 1));
    app.call(
        Method::DELETE,
        &format!("/v1/me/diary/entries/{}", r.body["entry"]["title"]["id"]),
        Some(TOK_DIARY),
        Some(USER),
        None,
    )
    .await;
    assert_eq!(state().await, used(0, 0));

    // место под мангу кончилось: аниме добавляется, манга — нет
    sqlx::query("update billing.plan_features set int_limit = 0 where feature_key = 'diary.max_manga_entries' and plan_code = 'free'")
        .execute(&pool)
        .await
        .unwrap();
    let r = app
        .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("manga"))
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{:?}", r.body);
    let r = app
        .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("anime"))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

#[sqlx::test]
async fn yaoi_and_hentai_manga_cannot_be_added_and_nothing_works_when_switched_off(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    // яой — по жанру; свежая манхва без оценок — по отметке: жанры у неё заглушка
    for (genre, score) in [("Yaoi", 9.4), ("Adventure", 0.0)] {
        {
            let mut st = mock.state.lock().unwrap();
            let m = st.mangas.get_mut(&2).unwrap();
            m["isCensored"] = json!(true);
            m["score"] = json!(score);
            m["genres"] = json!([{"id": "1", "name": genre, "russian": genre, "kind": "genre"}]);
        }
        let r = app
            .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("manga"))
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{genre}: {:?}", r.body);
    }
    let r = app
        .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("manga"))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    assert_eq!(app.count("select count(*) from catalog.titles").await, 0);

    mock.state.lock().unwrap().mangas.get_mut(&2).unwrap()["isCensored"] = json!(false);
    let off = TestApp::with_shiki(pool, &mock).await;
    let r = off
        .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("manga"))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    for path in ["/v1/me/entitlements", "/v1/plans"] {
        let r = off.get(path, TOK_DIARY, USER).await;
        assert_eq!(r.status, StatusCode::OK);
        assert!(
            !r.body.to_string().contains("manga"),
            "{path}: {:?}",
            r.body
        );
    }
}

#[sqlx::test]
async fn manga_has_its_own_search_lists_and_card(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    let get = async |path: &str| -> Value {
        let r = app.get(path, TOK_DIARY, USER).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
        r.body
    };
    let sources = get("/v1/catalog/sources").await;
    assert_eq!(sources["manga"], true);
    assert_eq!(sources["sources"][0]["manga"], true);

    // в каталоге манги ещё нет: API сам идёт к источнику, у которого она есть
    let path = "/v1/catalog/source-search?q=берсерк&media=manga";
    let found = get(path).await;
    assert_eq!(found["source"], "shikimori", "{found:?}");
    let hit = &found["items"][0];
    assert_eq!(
        (&hit["kind"], &hit["title_id"]),
        (&json!("manga"), &Value::Null)
    );
    assert_eq!(
        hit["manga"],
        json!({"chapters_total": null, "volumes_total": null})
    );
    assert_eq!(hit["group_key"], Value::Null, "слаг франшизы общий с аниме");
    let card = get("/v1/catalog/source-titles/shikimori/2?media=manga").await;
    assert_eq!(card["display_name"], "Берсерк");
    let same_id = get("/v1/catalog/source-titles/shikimori/2").await;
    assert_eq!(same_id["display_name"], "Аниме два");

    // добавили: дальше ищем уже у себя, и в поиске аниме манги нет
    for media in ["manga", "anime"] {
        let r = app
            .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori(media))
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    let found = get(path).await;
    assert_eq!(
        (&found["source"], &found["items"][0]["in_diary"]),
        (&json!("catalog"), &json!("watching"))
    );
    let anime = get("/v1/catalog/source-search?q=берсерк&source=catalog").await;
    assert_eq!(anime["status"], "empty");

    // каждый раздел дневника видит только своё
    for (media, name, limit) in [("anime", "Аниме два", 300), ("manga", "Берсерк", 500)]
    {
        for path in ["entries", "groups"] {
            let page = get(&format!(
                "/v1/me/diary/{path}?media={media}&status=watching&sort=name"
            ))
            .await;
            let items = page["items"].as_array().unwrap();
            assert_eq!(items.len(), 1, "{path} {media}: {page:?}");
            assert!(page.to_string().contains(name), "{path} {media}: {page:?}");
        }
        let summary = get(&format!("/v1/me/diary/summary?media={media}")).await;
        assert_eq!(
            (
                &summary["total"],
                &summary["grouped"]["watching"],
                &summary["limit"],
                &summary["used"]
            ),
            (&json!(1), &json!(1), &json!(limit), &json!(1))
        );
        let facets = get(&format!("/v1/me/diary/facets?media={media}")).await;
        assert_eq!(facets["total"], 1);
    }

    let id = found["items"][0]["title_id"].as_i64().unwrap();
    let card = get(&format!("/v1/catalog/titles/{id}")).await;
    assert_eq!(card["title"]["manga"]["chapters_total"], Value::Null);
    assert_eq!(card["entry"]["progress_volumes"], 0);
    let guest = app
        .get(&format!("/v1/public/titles/{id}"), TOK_DIARY, USER)
        .await;
    assert_eq!(guest.status, StatusCode::OK);

    // манга выключена: раздела и страниц для гостей нет
    let off = TestApp::with_shiki(pool.clone(), &mock).await;
    let guest = off
        .get(&format!("/v1/public/titles/{id}"), TOK_DIARY, USER)
        .await;
    assert_eq!(guest.status, StatusCode::NOT_FOUND);
    assert_eq!(
        off.get("/v1/catalog/sources", TOK_DIARY, USER).await.body["manga"],
        false
    );
    assert_eq!(
        off.get(path, TOK_DIARY, USER).await.status,
        StatusCode::NOT_FOUND
    );
}

/// Законченная манга, скрытая одной отметкой `isCensored`, после миграции 0091 возвращается: обычно законченную источник больше не спрашивает.
#[sqlx::test]
async fn finished_manga_hidden_by_the_mark_alone_comes_back(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    {
        let mut st = mock.state.lock().unwrap();
        let m = st.mangas.get_mut(&2).unwrap();
        m["isCensored"] = json!(true);
        m["status"] = json!("released");
    }
    let r = app
        .post(FROM_SOURCE, TOK_DIARY, USER, from_shikimori("manga"))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    for sql in [
        "update catalog.source_records set payload = jsonb_set(payload, '{adult}', 'true')",
        "update catalog.titles set is_adult = true",
        include_str!("../../migrations/0091_adult_by_genres.sql"),
    ] {
        sqlx::raw_sql(sql).execute(&pool).await.unwrap();
    }
    let list = "/v1/me/diary/entries?media=manga";
    let hidden = app.get(list, TOK_DIARY, USER).await.body;
    assert_eq!(hidden["items"], json!([]));
    let n = sync_manga_titles(&pool, &app.providers, &CatalogConfig::default()).await;
    assert_eq!(n.unwrap(), 1);
    let back = app.get(list, TOK_DIARY, USER).await.body;
    assert_eq!(back["items"][0]["title"]["name"], "Берсерк");
}
