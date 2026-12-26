//! Манга в статистике и у друзей: раздел выбирают параметром `media`, аниме и манга не складываются. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::{
    common::{TOK_DIARY, TestApp, shiki::MockShiki},
    friends::{befriend, call},
    manga::reader,
};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

const ME: i64 = 7950;
const FRIEND: i64 = 7951;

async fn get(app: &TestApp, user: i64, path: &str) -> Value {
    let r = app.get(path, TOK_DIARY, user).await;
    assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
    r.body
}

/// Аниме и манга с одним номером у источника: «Аниме два» (2 серии, оценка 5) и «Берсерк» (386 глав, 42 тома, оценка 10). Возвращает id манги.
async fn both(app: &TestApp, user: i64) -> i64 {
    let mut manga = 0;
    for (media, progress, rating) in [("anime", 2, 5), ("manga", 380, 10)] {
        let mut body = json!({"source": "shikimori", "external_id": "2", "media": media, "status": "watching", "progress": progress, "rating": rating});
        if media == "manga" {
            body["progress_volumes"] = json!(40);
        }
        let r = app
            .post("/v1/me/diary/entries/from-source", TOK_DIARY, user, body)
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        manga = r.body["entry"]["title"]["id"].as_i64().unwrap();
    }
    for body in [json!({"progress": 386}), json!({"progress_volumes": 42})] {
        let path = format!("/v1/me/diary/entries/{manga}");
        let r = call(app, Method::PATCH, &path, user, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    manga
}

#[sqlx::test]
async fn statistics_and_activity_count_each_section_on_its_own(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    both(&app, ME).await;
    // за всё время — по записям, за год и месяц — по журналу: ответ один и тот же, потому что всё отмечено сегодня
    for period in ["all", "year", "month"] {
        let s = get(&app, ME, &format!("/v1/me/diary/stats?period={period}")).await;
        assert_eq!(
            (&s["total"], &s["episodes"], &s["avg_rating"]),
            (&json!(1), &json!(2), &json!(5.0)),
            "{period}: {s}"
        );
        assert!(s.get("volumes").is_none(), "у аниме томов нет: {s}");
        let s = get(
            &app,
            ME,
            &format!("/v1/me/diary/stats?period={period}&media=manga"),
        )
        .await;
        assert_eq!(
            (&s["total"], &s["episodes"], &s["volumes"], &s["minutes"]),
            (&json!(1), &json!(386), &json!(42), &json!(0)),
            "{period}: {s}"
        );
        assert_eq!(
            (&s["avg_rating"], &s["by_status"]["watching"]),
            (&json!(10.0), &json!(1))
        );
        assert_eq!(s["top_genres"][0]["name"], "Экшен");
        let month = s["by_month"].as_array().unwrap().last().unwrap();
        assert_eq!(month["episodes"], 386);
    }
    for (query, episodes) in [("", 2), ("?media=manga", 386)] {
        let a = get(&app, ME, &format!("/v1/me/diary/activity{query}")).await;
        assert_eq!(
            (&a["episodes"], &a["streak"]["current"]),
            (&json!(episodes), &json!(1)),
            "{query}"
        );
    }
    let r = app
        .get("/v1/me/diary/stats?media=books", TOK_DIARY, ME)
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn a_friend_shows_manga_by_the_same_access_levels(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    let link = befriend(&app, FRIEND, ME).await;
    let manga = both(&app, FRIEND).await;
    let level = async |level: &str| {
        let path = format!("/v1/me/friends/{link}/prefs");
        let r = call(
            &app,
            Method::PUT,
            &path,
            FRIEND,
            Some(json!({"level": level})),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    };
    let page = async |what: &str| get(&app, ME, &format!("/v1/me/friends/{link}/{what}")).await;
    let on_title =
        async || get(&app, ME, &format!("/v1/me/friends/by-title/{manga}")).await["items"].clone();
    let names = |page: &Value| -> Vec<String> {
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["title"]["name"].as_str().unwrap().to_string())
            .collect()
    };

    level("none").await;
    assert_eq!(names(&page("diary?media=manga").await), [""; 0]);
    assert_eq!(on_title().await, json!([]));

    level("list").await;
    let diary = page("diary?media=manga").await;
    assert_eq!(names(&diary), ["Берсерк"]);
    let item = &diary["items"][0];
    assert_eq!(
        (&item["progress"], &item["progress_volumes"]),
        (&json!(386), &json!(42))
    );
    assert!(item.get("rating").is_none(), "оценка закрыта: {item}");
    assert_eq!(diary["counts"]["watching"], 1);
    // без параметра — только аниме, и томов у него нет
    let diary = page("diary").await;
    assert_eq!(names(&diary), ["Аниме два"]);
    assert!(diary["items"][0].get("progress_volumes").is_none());
    assert_eq!(names(&page("history?media=manga").await), [""; 0]);

    level("history").await;
    let friend = &on_title().await[0];
    assert_eq!(
        (
            &friend["progress"],
            &friend["progress_volumes"],
            &friend["rating"]
        ),
        (&json!(386), &json!(42), &json!(10))
    );
    let manga_events = names(&page("history?media=manga").await);
    assert!(
        manga_events.len() >= 2 && manga_events.iter().all(|n| n == "Берсерк"),
        "{manga_events:?}"
    );
    assert!(
        names(&page("history").await)
            .iter()
            .all(|n| n == "Аниме два")
    );

    // манга стала скрытой — у друга её больше не видно
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(manga)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(names(&page("diary?media=manga").await), [""; 0]);
    assert_eq!(names(&page("history?media=manga").await), [""; 0]);
    assert_eq!(on_title().await, json!([]));
}

#[sqlx::test]
async fn the_profile_has_a_manga_section_and_habit_awards_count_both(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    let link = befriend(&app, FRIEND, ME).await;
    both(&app, FRIEND).await;
    let level = async |level: &str| {
        let path = format!("/v1/me/friends/{link}/prefs");
        let body = Some(json!({"level": level}));
        let r = call(&app, Method::PUT, &path, FRIEND, body).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    };
    let theirs = format!("/v1/me/friends/{link}/profile");
    level("history").await;
    for (user, path) in [(FRIEND, "/v1/me/profile"), (ME, theirs.as_str())] {
        for (query, name, episodes) in [("", "Аниме два", 2), ("?media=manga", "Берсерк", 386)]
        {
            let p = get(&app, user, &format!("{path}{query}")).await;
            assert_eq!(
                (&p["stats"]["titles"], &p["stats"]["episodes"]),
                (&json!(1), &json!(episodes)),
                "{path}{query}: {p}"
            );
            assert_eq!(p["watching"][0]["title"]["name"], name);
            assert_eq!(p["favorites"][0]["title"]["name"], name);
            let events = p["activity"].as_array().unwrap();
            assert!(!events.is_empty() && events.iter().all(|e| e["title"]["name"] == name));
        }
    }
    // раздел доступ не расширяет
    level("none").await;
    let p = get(&app, ME, &format!("{theirs}?media=manga")).await;
    assert_eq!((&p["stats"], &p["watching"]), (&Value::Null, &json!([])));

    // привычка: день с главами и день с сериями — это два дня подряд
    sqlx::query("update diary.events e set created_at = e.created_at - interval '1 day' from catalog.titles t where t.id = e.title_id and t.media_type = 'manga'")
        .execute(&pool)
        .await
        .unwrap();
    let awards = get(&app, FRIEND, "/v1/me/achievements").await;
    let habit = awards["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["code"] == "habit")
        .unwrap()
        .clone();
    assert_eq!(habit["progress"], 2, "{habit}");
}

#[sqlx::test]
async fn manga_is_recommended_to_a_friend_and_lands_in_their_manga_diary(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = reader(&pool, &mock).await;
    let link = befriend(&app, FRIEND, ME).await;
    let manga = both(&app, FRIEND).await;
    let send = format!("/v1/me/friends/{link}/shares");
    let body = Some(json!({"title_id": manga}));
    let r = call(&app, Method::POST, &send, FRIEND, body.clone()).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let inbox = get(&app, ME, "/v1/me/friends/shares").await;
    assert_eq!(inbox[0]["title"]["name"], "Берсерк");
    assert!(inbox[0]["title"]["manga"].is_object(), "{inbox}");
    let accept = format!("/v1/me/friends/shares/{}/accept", inbox[0]["id"]);
    let r = call(&app, Method::POST, &accept, ME, None).await;
    assert_eq!((r.status, &r.body["added"]), (StatusCode::OK, &json!(true)));
    let mine = get(&app, ME, "/v1/me/diary/summary?media=manga").await;
    assert_eq!(
        (&mine["used"], &mine["counts"]["planned"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(get(&app, ME, "/v1/me/diary/summary").await["used"], 0);

    // скрытую 18+ мангу отправить нельзя
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(manga)
        .execute(&pool)
        .await
        .unwrap();
    let r = call(&app, Method::POST, &send, FRIEND, body).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}
