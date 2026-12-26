//! Экран «Друзья»: карточки «смотрит сейчас», время последней отметки и общая лента «Что нового» ровно в пределах того, что открыл каждый друг.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{TestApp, shiki::Fixture};
use crate::friends_profile::{A, B, C, D, befriend, call, put_settings, set_level, setup};

async fn title(app: &TestApp, id: i64) -> i64 {
    app.seed(&Fixture::new(
        id,
        &format!("Show {id}"),
        &format!("Шоу {id}"),
        "ongoing",
    ))
    .await
}

async fn add(app: &TestApp, user: i64, title: i64, status: &str) {
    let r = call(
        app,
        Method::POST,
        "/v1/me/diary/entries",
        user,
        Some(json!({"title_id": title, "status": status})),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

async fn patch(app: &TestApp, user: i64, title: i64, body: Value) {
    let r = call(
        app,
        Method::PATCH,
        &format!("/v1/me/diary/entries/{title}"),
        user,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

async fn read(app: &TestApp, user: i64, path: &str) -> Value {
    let r = call(
        app,
        Method::GET,
        &format!("/v1/me/friends/{path}"),
        user,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

/// Строки ленты: кто, вид события, тайтл.
fn lines(feed: &Value) -> Vec<(String, String, i64)> {
    let text = |v: &Value| v.as_str().unwrap().to_string();
    feed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                text(&i["name"]),
                text(&i["event"]["kind"]),
                i["event"]["title"]["id"].as_i64().unwrap(),
            )
        })
        .collect()
}

#[sqlx::test]
async fn each_level_opens_exactly_its_part_of_the_friends_screen(pool: PgPool) {
    let app = setup(pool).await;
    let t = title(&app, 33001).await;
    let link = befriend(&app, A, B).await;
    add(&app, A, t, "watching").await;
    patch(
        &app,
        A,
        t,
        json!({"progress": 3, "note": "секретная заметка"}),
    )
    .await;

    set_level(&app, A, link, "none").await;
    assert_eq!(read(&app, B, "now").await["items"], json!([]));
    assert_eq!(read(&app, B, "feed").await["items"], json!([]));

    for level in ["list", "ratings"] {
        set_level(&app, A, link, level).await;
        let now = read(&app, B, "now").await;
        assert_eq!(now["items"][0]["link_id"], link);
        assert_eq!(now["items"][0]["watching"][0]["title"]["id"], t);
        assert_eq!(now["items"][0]["watching"][0]["progress"], 3);
        assert!(now["items"][0].get("last_active").is_none(), "{now}");
        assert_eq!(read(&app, B, "feed").await["items"], json!([]), "{level}");
    }

    set_level(&app, A, link, "history").await;
    assert!(read(&app, B, "now").await["items"][0]["last_active"].is_string());
    let feed = read(&app, B, "feed").await;
    assert!(!lines(&feed).is_empty());
    assert_eq!(feed["items"][0]["link_id"], link);
    assert_eq!(feed["items"][0]["name"], "Аня");
    assert!(!feed.to_string().contains("секретная"), "{feed}");

    // Боря ничего не открывал: Аня на своём экране не видит ничего
    assert_eq!(read(&app, A, "feed").await["items"], json!([]));

    // отзыв действует сразу, посторонний не видит ничего
    set_level(&app, A, link, "none").await;
    assert_eq!(read(&app, B, "feed").await["items"], json!([]));
    assert_eq!(read(&app, C, "now").await["items"], json!([]));
}

#[sqlx::test]
async fn profile_switches_hide_covers_and_activity_here_too(pool: PgPool) {
    let app = setup(pool).await;
    let t = title(&app, 33001).await;
    let link = befriend(&app, A, B).await;
    set_level(&app, A, link, "history").await;
    add(&app, A, t, "watching").await;

    put_settings(&app, A, json!({"show_watching": false})).await;
    let now = read(&app, B, "now").await;
    assert_eq!(now["items"][0]["watching"], json!([]));
    assert!(now["items"][0]["last_active"].is_string());

    put_settings(&app, A, json!({"show_activity": false})).await;
    assert!(
        read(&app, B, "now").await["items"][0]
            .get("last_active")
            .is_none()
    );
    assert_eq!(read(&app, B, "feed").await["items"], json!([]));
}

#[sqlx::test]
async fn hidden_titles_give_neither_a_line_nor_the_time(pool: PgPool) {
    let app = setup(pool).await;
    let t = title(&app, 33001).await;
    let link = befriend(&app, A, B).await;
    set_level(&app, A, link, "history").await;
    add(&app, A, t, "watching").await;
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(t)
        .execute(&app.pool)
        .await
        .unwrap();
    let now = read(&app, B, "now").await;
    assert_eq!(now["items"][0]["watching"], json!([]));
    assert!(now["items"][0].get("last_active").is_none(), "{now}");
    assert_eq!(read(&app, B, "feed").await["items"], json!([]));
}

#[sqlx::test]
async fn the_feed_mixes_friends_newest_first_joins_series_and_pages(pool: PgPool) {
    let app = setup(pool).await;
    let (x, y, z) = (
        title(&app, 33001).await,
        title(&app, 33002).await,
        title(&app, 33003).await,
    );
    for (user, name) in [(A, "Аня"), (C, "Вика"), (D, "Глеб")] {
        let link = befriend(&app, user, B).await;
        set_level(
            &app,
            user,
            link,
            if name == "Глеб" {
                "list"
            } else {
                "history"
            },
        )
        .await;
    }
    add(&app, A, x, "planned").await;
    add(&app, D, z, "planned").await;
    add(&app, C, y, "watching").await;
    // вечер подряд: в ленте одна строка с последней серией
    for n in 1..=3 {
        patch(&app, C, y, json!({"progress": n})).await;
    }
    add(&app, B, y, "planned").await;

    let feed = read(&app, B, "feed").await;
    let progress: Vec<_> = feed["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["event"]["kind"] == "progress")
        .collect();
    assert_eq!(progress.len(), 1, "{feed}");
    assert_eq!(progress[0]["event"]["data"]["to"], 3);
    assert_eq!(progress[0]["in_diary"], true);
    let all = lines(&feed);
    assert_eq!(all[0], ("Вика".into(), "progress".into(), y));
    assert_eq!(*all.last().unwrap(), ("Аня".into(), "added".into(), x));
    assert_eq!(
        feed["items"].as_array().unwrap().last().unwrap()["in_diary"],
        false
    );
    assert!(all.iter().all(|l| l.0 != "Глеб"), "{all:?}");

    // по одной строке за раз: те же строки в том же порядке, без повторов
    let mut paged = Vec::new();
    let mut path = "feed?limit=1".to_string();
    loop {
        let page = read(&app, B, &path).await;
        paged.extend(lines(&page));
        let Some(next) = page["next_cursor"].as_str() else {
            break;
        };
        path = format!("feed?limit=1&cursor={next}");
    }
    assert_eq!(paged, all);
    for bad in ["limit=0", "limit=31", "cursor=%25"] {
        let r = call(
            &app,
            Method::GET,
            &format!("/v1/me/friends/feed?{bad}"),
            B,
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[sqlx::test]
async fn a_block_or_a_broken_friendship_empties_the_screen(pool: PgPool) {
    let app = setup(pool).await;
    let t = title(&app, 33001).await;
    add(&app, A, t, "watching").await;
    add(&app, C, t, "watching").await;
    let (a, c) = (befriend(&app, A, B).await, befriend(&app, C, B).await);
    set_level(&app, A, a, "history").await;
    set_level(&app, C, c, "history").await;
    assert_eq!(
        read(&app, B, "now").await["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    call(
        &app,
        Method::POST,
        &format!("/v1/me/friends/{a}/block"),
        A,
        None,
    )
    .await;
    call(
        &app,
        Method::DELETE,
        &format!("/v1/me/friends/{c}"),
        B,
        None,
    )
    .await;
    assert_eq!(read(&app, B, "now").await["items"], json!([]));
    assert_eq!(read(&app, B, "feed").await["items"], json!([]));
}
