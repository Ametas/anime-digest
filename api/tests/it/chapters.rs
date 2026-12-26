//! Вышедшие главы манги из MangaUpdates (`docs/manga/chapters.md`): лента, связь серий, последняя глава, уведомления. Источник — заглушка с настоящими полями ответов.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use std::sync::{Arc, Mutex};

use crate::{
    common::{TOK_DIARY, TestApp, shiki::MockShiki},
    friends::call,
    manga::manga,
};
use anime_api::jobs::{chapters, notify};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, Method, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 7990;
const VIZ: i64 = 45_251_742_061;
const FANS: i64 = 3_575_725_045;
/// «Берсерк» на MangaUpdates: адрес `/series/njeqwry`.
const BERSERK: i64 = 51_239_621_230;

#[derive(Default)]
pub(crate) struct Source {
    /// Релизы ленты: серия, глава, группа, сколько минут назад.
    releases: Vec<(i64, &'static str, i64, i64)>,
    /// Ответ поиска серий: номер, название, вид, год.
    series: Vec<(i64, &'static str, &'static str, &'static str)>,
    /// Заметки об аниме: серия → `{"anime": …, "latest_chapter": …}`.
    pub(crate) notes: std::collections::HashMap<i64, Value>,
    pub(crate) requests: Vec<String>,
    agents: Vec<String>,
}
pub(crate) type Shared = Arc<Mutex<Source>>;

fn release(&(series, chapter, group, ago): &(i64, &'static str, i64, i64)) -> Value {
    let at = chrono::Utc::now().timestamp() - ago * 60;
    json!({"record": {"chapter": chapter, "volume": null, "groups": [{"name": "g", "group_id": group}], "time_added": {"timestamp": at}},
           "metadata": {"series": {"series_id": series}}})
}

async fn days(
    State(s): State<Shared>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    h: HeaderMap,
) -> Json<Value> {
    let mut s = s.lock().unwrap();
    s.requests.push(format!("days {}", q["page"]));
    s.agents.push(h["user-agent"].to_str().unwrap().to_string());
    let rows: Vec<Value> = if q["page"] == "1" {
        s.releases.iter().map(release).collect()
    } else {
        vec![]
    };
    Json(json!({"results": rows}))
}

async fn history(State(s): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    let mut s = s.lock().unwrap();
    s.requests.push(format!("history {}", b["search"]));
    let id: i64 = b["search"].as_str().unwrap().parse().unwrap();
    let rows: Vec<Value> = s
        .releases
        .iter()
        .filter(|r| r.0 == id)
        .map(release)
        .collect();
    Json(json!({"results": rows}))
}

async fn search(State(s): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    let mut s = s.lock().unwrap();
    s.requests
        .push(format!("series {}", b["search"].as_str().unwrap()));
    let rows: Vec<Value> = s
        .series
        .iter()
        .map(|(id, title, kind, year)| json!({"record": {"series_id": id, "title": title, "type": kind, "year": year}, "hit_title": title}))
        .collect();
    Json(json!({"results": rows}))
}

async fn series(State(s): State<Shared>, Path(id): Path<i64>) -> Json<Value> {
    let mut s = s.lock().unwrap();
    s.requests.push(format!("notes {id}"));
    Json(s.notes.get(&id).cloned().unwrap_or(json!({})))
}

pub(crate) async fn source() -> (Shared, String) {
    let state = Shared::default();
    let app = Router::new()
        .route("/releases/days", get(days))
        .route("/releases/search", post(history))
        .route("/series/search", post(search))
        .route("/series/{id}", get(series))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.ok() });
    (state, url)
}

pub(crate) async fn start(pool: &PgPool, shiki: &MockShiki, url: &str) -> TestApp {
    TestApp::with_vars(
        pool.clone(),
        &[
            ("SHIKIMORI_BASE_URL", shiki.url.as_str()),
            ("CATALOG_PROVIDERS", "shikimori,mangaupdates"),
            ("MANGAUPDATES_BASE_URL", url),
            ("MANGAUPDATES_CONTACT", "https://hub.example/privacy"),
            ("MANGA_ENABLED", "true"),
        ],
    )
    .await
}

/// Манга в дневнике; `link` — ссылка Shikimori на MangaUpdates.
async fn add(app: &TestApp, shiki: &MockShiki, id: i64, name: &str, kind: &str, link: &str) -> i64 {
    let mut m = manga(id, name, name);
    m["kind"] = json!(kind);
    m["franchise"] = Value::Null;
    m["externalLinks"] = json!([{"kind": "mangaupdates", "url": link}]);
    shiki.state.lock().unwrap().mangas.insert(id, m);
    let body = json!({"source": "shikimori", "external_id": id.to_string(), "media": "manga", "status": "watching"});
    let r = app
        .post("/v1/me/diary/entries/from-source", TOK_DIARY, USER, body)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["entry"]["title"]["id"].as_i64().unwrap()
}

async fn latest(app: &TestApp, id: i64) -> Value {
    let path = format!("/v1/catalog/titles/{id}");
    let card = app.get(&path, TOK_DIARY, USER).await.body;
    card["title"]["latest_chapter"].clone()
}

const NEW: &str = "https://www.mangaupdates.com/series/njeqwry";
const OLD: &str = "https://www.mangaupdates.com/series.html?id=88";

#[sqlx::test]
async fn official_chapters_come_from_one_feed_with_a_link_to_the_source(pool: PgPool) {
    let shiki = MockShiki::start().await;
    let (mu, url) = source().await;
    let app = start(&pool, &shiki, &url).await;
    let berserk = add(&app, &shiki, 2, "Berserk", "manga", NEW).await;
    let other = add(&app, &shiki, 3, "Vagabond", "manga", OLD).await;
    mu.lock().unwrap().releases = vec![
        (BERSERK, "386b", VIZ, 30),
        (BERSERK, "386a", VIZ, 90),
        (BERSERK, "385", VIZ, 600),
        // любительский перевод, экстра и чужая серия
        (BERSERK, "390", FANS, 10),
        (BERSERK, "Side Story 400", VIZ, 5),
        (777, "9", VIZ, 5),
    ];
    let feed = || chapters::sync_feed(&app.pool, &app.providers);
    assert_eq!(feed().await.unwrap(), 2);
    let last = latest(&app, berserk).await;
    assert_eq!(
        (&last["number"], &last["url"]),
        (&json!(386.0), &json!(NEW))
    );
    assert!(latest(&app, other).await.is_null());

    // первый раз — две недели назад, дальше — одна страница; повтор ничего не добавляет
    assert_eq!(mu.lock().unwrap().requests.len(), 7);
    assert_eq!(feed().await.unwrap(), 0);
    assert_eq!(mu.lock().unwrap().requests.len(), 8);
    // источник требует назвать себя и контакт
    let agent = mu.lock().unwrap().agents[0].clone();
    assert!(
        agent.starts_with("AnimeHub/") && agent.ends_with("(+https://hub.example/privacy)"),
        "{agent}"
    );
    // гостю и поисковикам глава видна тоже, а в расписание аниме не попадает
    let page = format!("/v1/public/pages/manga/{berserk}");
    let (_, _, html) = crate::public_pages::get(&app, &page, "198.51.100.9").await;
    assert!(
        html.contains("Последняя глава на английском: 386"),
        "{html}"
    );
    assert!(html.contains(&format!(r#"<a href="{NEW}""#)), "{html}");
    let r = app.get("/v1/me/schedule", TOK_DIARY, USER).await;
    assert!(!r.body.to_string().contains("Berserk"), "{:?}", r.body);

    // источник выключили в админке — запросов больше нет
    app.providers
        .config()
        .settings("mangaupdates")
        .unwrap()
        .enabled
        .set(false);
    assert_eq!(feed().await.unwrap(), 0);
    assert_eq!(mu.lock().unwrap().requests.len(), 8);
}

#[sqlx::test]
async fn an_old_link_is_replaced_by_a_careful_search_and_the_past_is_loaded_once(pool: PgPool) {
    let shiki = MockShiki::start().await;
    let (mu, url) = source().await;
    let app = start(&pool, &shiki, &url).await;
    let berserk = add(&app, &shiki, 2, "Berserk", "manga", OLD).await;
    let unknown = add(&app, &shiki, 3, "Vagabond", "manga", OLD).await;
    add(&app, &shiki, 4, "Novel", "light_novel", OLD).await;
    {
        let mut s = mu.lock().unwrap();
        s.releases = vec![(BERSERK, "386", VIZ, 60 * 24 * 40)];
        s.series = vec![
            (BERSERK, "Berserk", "Manga", "1989"),
            (5, "Berserk (Novel)", "Novel", "1989"),
            (6, "Berserk", "Manga", "2017"),
        ];
    }
    let link = || chapters::link_series(&app.pool, &app.providers);
    assert_eq!(link().await.unwrap(), 1, "Vagabond среди ответов нет");
    assert_eq!(link().await.unwrap(), 0);
    let load = || chapters::load_history(&app.pool, &app.providers);
    assert_eq!(load().await.unwrap(), 1);
    assert_eq!(load().await.unwrap(), 0);
    assert_eq!(latest(&app, berserk).await["number"], 386.0);
    assert!(latest(&app, unknown).await.is_null());
    let mut requests = mu.lock().unwrap().requests.clone();
    requests.sort();
    assert_eq!(
        requests,
        [
            format!("history \"{BERSERK}\""),
            "series Berserk".into(),
            "series Vagabond".into()
        ],
        "ранобэ не ищем, повторов нет"
    );
}

async fn outbox(app: &TestApp) -> Vec<Value> {
    sqlx::query_scalar::<_, Value>(
        "select payload -> 'data' from hub.outbox where topic = 'diary.notify_release' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn send(app: &TestApp) {
    notify::enqueue(&app.pool, 100).await.unwrap();
    notify::emit_due(&app.pool, app.providers.config(), 100)
        .await
        .unwrap();
}

#[sqlx::test]
async fn readers_are_told_about_new_chapters_outside_quiet_hours(pool: PgPool) {
    let shiki = MockShiki::start().await;
    let (mu, url) = source().await;
    let app = start(&pool, &shiki, &url).await;
    let berserk = add(&app, &shiki, 2, "Berserk", "manga", NEW).await;
    let user = app.user_id(USER).await;
    sqlx::query("insert into hub.user_bots (user_id, bot_code, chat_id, status) values ($1, 'diary', $2, 'active') on conflict (user_id, bot_code) do update set status = 'active', chat_id = $2")
        .bind(user)
        .bind(USER)
        .execute(&app.pool)
        .await
        .unwrap();
    let path = format!("/v1/me/notify/titles/{berserk}");
    let state = || call(&app, Method::GET, &path, USER, None);

    // официальных глав не знаем — подписка обещала бы пустое
    let s = state().await.body;
    assert_eq!(
        (&s["available"], &s["unavailable_reason"]),
        (&json!(false), &json!("no_chapters"))
    );
    let r = call(&app, Method::PUT, &path, USER, Some(json!({}))).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);

    mu.lock().unwrap().releases = vec![(BERSERK, "385", VIZ, 60)];
    chapters::sync_feed(&app.pool, &app.providers)
        .await
        .unwrap();
    let r = call(&app, Method::PUT, &path, USER, Some(json!({}))).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["subscribed"], true);
    let list = app
        .get("/v1/me/notify/subscriptions", TOK_DIARY, USER)
        .await
        .body;
    assert_eq!(list["items"][0]["title"]["id"], berserk);
    send(&app).await;
    assert!(outbox(&app).await.is_empty(), "глава вышла до подписки");

    // подписались сутки назад; ночью вышли две главы
    sqlx::query("update notify.subscriptions set created_at = now() - interval '1 day'")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("delete from catalog.schedule_events")
        .execute(&app.pool)
        .await
        .unwrap();
    let quiet = |from: &'static str, to: &'static str| {
        sqlx::query(
            "insert into hub.user_settings (user_id, quiet_from, quiet_to)
             select u.id, ((now() at time zone u.timezone) + $2::text::interval)::time, ((now() at time zone u.timezone) + $3::text::interval)::time
             from hub.users u where u.id = $1
             on conflict (user_id) do update set quiet_from = excluded.quiet_from, quiet_to = excluded.quiet_to",
        )
            .bind(user)
            .bind(from)
            .bind(to)
            .execute(&app.pool)
    };
    quiet("-1 hour", "1 hour").await.unwrap();
    mu.lock().unwrap().releases = vec![(BERSERK, "386", VIZ, 300), (BERSERK, "387", VIZ, 290)];
    chapters::sync_feed(&app.pool, &app.providers)
        .await
        .unwrap();
    send(&app).await;
    assert!(outbox(&app).await.is_empty(), "тихие часы");
    quiet("-3 hours", "-1 hour").await.unwrap();
    send(&app).await;
    send(&app).await;
    let sent = outbox(&app).await;
    assert_eq!(sent.len(), 1, "две главы — одно сообщение: {sent:?}");
    assert_eq!(
        (&sent[0]["media"], &sent[0]["episodes"], &sent[0]["phase"]),
        (&json!("manga"), &json!([386.0, 387.0]), &json!("released"))
    );
}
