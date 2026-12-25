//! Манга лежит в той же таблице, что и аниме (`docs/manga/README.md`), и не должна протекать в аниме. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::openapi::ApiDoc;
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::Value;
use sqlx::PgPool;
use std::collections::BTreeSet;
use utoipa::OpenApi;

const USER: i64 = 7940;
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
    assert_eq!(seen(&pool, title).await, BTreeSet::new(), "манга протекла");
}
