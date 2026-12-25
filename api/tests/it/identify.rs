//! «Что за аниме»: кадр уходит поисковому сервису (заглушка), ответ группируется по тайтлу и проверяется по каталогу; взрослое и скрытое не показывается, повтор берётся
//! из кеша, суточная квота пользователя и выключенная функция отвечают по правилам. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    mock::{Mock, Reply},
    shiki::Fixture,
};
use serde_json::json;
use sqlx::PgPool;

const USER: i64 = 8821;
const PATH: &str = "/v1/me/identify";

/// Заголовок JPEG и немного байтов: сервису-заглушке содержимое не важно, а наш разбор по содержимому пройти должен.
fn jpeg(tag: u8) -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16];
    v.extend(std::iter::repeat_n(tag, 64));
    v
}

fn hit(
    mal: i64,
    name: &str,
    ep: i64,
    from: f64,
    similarity: f64,
    adult: bool,
) -> serde_json::Value {
    json!({"anilist": {"id": mal + 1000, "idMal": mal, "title": {"romaji": name, "native": name}, "isAdult": adult},
           "episode": ep, "from": from, "similarity": similarity})
}

fn answer(hits: Vec<serde_json::Value>) -> Reply {
    Reply::json(&json!({"frameCount": 1, "error": "", "result": hits}).to_string())
}

async fn app(pool: PgPool, mock: &Mock, per_day: &str) -> TestApp {
    TestApp::with_vars(
        pool,
        &[
            ("IDENTIFY_ENABLED", "true"),
            ("TRACEMOE_BASE_URL", mock.url.as_str()),
            ("TRACEMOE_API_KEY", "key-1"),
            ("SHIKIMORI_BASE_URL", mock.url.as_str()),
            ("IDENTIFY_USER_PER_DAY", per_day),
        ],
    )
    .await
}

async fn title(app: &TestApp, id: i64, name: &str) -> i64 {
    let t = app.seed(&Fixture::new(id, name, name, "released")).await;
    sqlx::query("update catalog.titles set mal_id = $2 where id = $1")
        .bind(t)
        .bind(id)
        .execute(&app.pool)
        .await
        .unwrap();
    t
}

#[sqlx::test]
async fn a_frame_finds_a_catalog_title_with_episode_time_and_confidence(pool: PgPool) {
    let mock = Mock::start().await;
    let app = app(pool, &mock, "20").await;
    app.user_id(USER).await;
    let id = title(&app, 63053, "Kyoufu Collector").await;
    mock.on(
        "POST /search",
        vec![answer(vec![
            hit(63053, "Kyoufu Collector", 9, 1044.0, 0.976, false),
            hit(63053, "Kyoufu Collector", 10, 514.4, 0.988, false),
            hit(41169, "Love Live", 2, 962.0, 0.973, false),
            hit(555, "Not In Catalog", 1, 5.0, 0.4, false),
        ])],
    );

    let st = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(st.status, StatusCode::OK, "{:?}", st.body);
    assert_eq!(
        (st.body["per_day"].as_i64(), st.body["left"].as_i64()),
        (Some(20), Some(20))
    );

    let r = app.post_raw(PATH, TOK_DIARY, USER, jpeg(1)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["status"], "found", "{:?}", r.body);
    let first = &r.body["items"][0];
    assert_eq!(first["confidence"], "sure");
    assert_eq!(
        (first["episode"].as_str(), first["at_seconds"].as_i64()),
        (Some("10"), Some(514))
    );
    assert_eq!(first["title"]["id"], id);
    // второй тайтл есть у сервиса, но слабый и в каталоге его нет: показан без карточки как «возможно»
    assert_eq!(r.body["items"][1]["confidence"], "maybe");
    assert!(r.body["items"][1]["title"].is_null());

    // запрос ушёл с ключом и на путь поиска с данными о тайтле
    let seen = mock.seen();
    let to_service = seen.iter().filter(|s| s.path == "/search").count();
    assert_eq!(to_service, 1);
    assert!(seen[0].query.contains("anilistInfo"));
    assert!(
        seen[0]
            .headers
            .iter()
            .any(|(k, v)| k == "x-trace-key" && v == "key-1")
    );
    assert!(
        seen[0]
            .headers
            .iter()
            .any(|(k, v)| k == "content-type" && v == "image/jpeg")
    );
}

#[sqlx::test]
async fn adult_hidden_and_unchecked_titles_are_never_named(pool: PgPool) {
    let mock = Mock::start().await;
    let app = app(pool, &mock, "20").await;
    app.user_id(USER).await;
    let hidden = title(&app, 700, "Hidden One").await;
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(hidden)
        .execute(&app.pool)
        .await
        .unwrap();
    let ok = title(&app, 701, "Fine One").await;
    mock.on(
        "POST /search",
        vec![
            // скрытый тайтл: не показываем, но другие результаты остаются
            answer(vec![
                hit(701, "Fine One", 3, 60.0, 0.95, false),
                hit(700, "Hidden One", 1, 1.0, 0.85, false),
            ]),
            // лидер взрослый по данным сервиса: не показываем ничего
            answer(vec![
                hit(701, "Fine One", 3, 60.0, 0.9, false),
                hit(9, "Adult", 1, 1.0, 0.99, true),
            ]),
        ],
    );
    let r = app.post_raw(PATH, TOK_DIARY, USER, jpeg(2)).await;
    assert_eq!(r.body["items"].as_array().unwrap().len(), 1, "{:?}", r.body);
    assert_eq!(r.body["items"][0]["title"]["id"], ok);
    let adult = app.post_raw(PATH, TOK_DIARY, USER, jpeg(3)).await;
    assert_eq!(adult.body["status"], "not_found", "{:?}", adult.body);
    assert!(adult.body["items"].as_array().unwrap().is_empty());
}

#[sqlx::test]
async fn a_repeated_frame_comes_from_the_cache_and_does_not_spend_the_quota(pool: PgPool) {
    let mock = Mock::start().await;
    let app = app(pool, &mock, "2").await;
    app.user_id(USER).await;
    title(&app, 800, "Cached").await;
    mock.on(
        "POST /search",
        vec![answer(vec![hit(800, "Cached", 1, 1.0, 0.99, false)])],
    );
    for _ in 0..3 {
        let r = app.post_raw(PATH, TOK_DIARY, USER, jpeg(4)).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    assert_eq!(mock.count("POST /search"), 1, "повтор не уходит сервису");
    assert_eq!(app.get(PATH, TOK_DIARY, USER).await.body["left"], 1);
    // другой кадр тратит квоту; третий разный кадр её исчерпывает
    assert_eq!(
        app.post_raw(PATH, TOK_DIARY, USER, jpeg(5)).await.status,
        StatusCode::OK
    );
    let over = app.post_raw(PATH, TOK_DIARY, USER, jpeg(6)).await;
    assert_eq!(
        over.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        over.body
    );
}

#[sqlx::test]
async fn bad_input_busy_service_and_a_disabled_feature_answer_by_the_rules(pool: PgPool) {
    let mock = Mock::start().await;
    let app = app(pool, &mock, "20").await;
    app.user_id(USER).await;
    let not_image = app
        .post_raw(PATH, TOK_DIARY, USER, b"<html>no</html>".to_vec())
        .await;
    assert_eq!(
        not_image.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        not_image.body
    );
    let empty = app.post_raw(PATH, TOK_DIARY, USER, Vec::new()).await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
    // сервис занят (квота или параллельный запрос) и сервис упал: повторить позже и ошибка источника
    mock.on("POST /search", vec![Reply::status(402), Reply::status(500)]);
    let busy = app.post_raw(PATH, TOK_DIARY, USER, jpeg(7)).await;
    assert_eq!(
        busy.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        busy.body
    );
    let down = app.post_raw(PATH, TOK_DIARY, USER, jpeg(8)).await;
    assert_eq!(
        down.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{:?}",
        down.body
    );

    // функция выключена: пункта нет, ручки отвечают 404
    let off = TestApp::with_vars(
        app.pool.clone(),
        &[("TRACEMOE_BASE_URL", mock.url.as_str())],
    )
    .await;
    assert_eq!(
        off.get(PATH, TOK_DIARY, USER).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        off.post_raw(PATH, TOK_DIARY, USER, jpeg(9)).await.status,
        StatusCode::NOT_FOUND
    );
}

/// Сервис кадров отмечает только хентай. Незнакомый каталогу тайтл с юри не называем: жанры проверяются общим правилом.
#[sqlx::test]
async fn an_unknown_title_with_a_hidden_genre_is_not_named(pool: PgPool) {
    let mock = Mock::start().await;
    let app = app(pool, &mock, "20").await;
    app.user_id(USER).await;
    mock.on(
        "POST /search",
        vec![answer(vec![
            hit(50, "Plain", 1, 5.0, 0.97, false),
            hit(34382, "Citrus", 1, 5.0, 0.96, false),
        ])],
    );
    let title = |id: &str, genre: &str| json!({"id": id, "name": "T", "status": "released", "genres": [{"id": "1", "name": genre}]});
    let known = json!({"data": {"animes": [title("50", "Comedy"), title("34382", "Yuri")]}});
    mock.on("POST /api/graphql", vec![Reply::json(&known.to_string())]);
    let r = app.post_raw(PATH, TOK_DIARY, USER, jpeg(9)).await;
    let names: Vec<&str> = r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Plain"], "{:?}", r.body);
}
