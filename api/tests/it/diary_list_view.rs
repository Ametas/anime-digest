//! Вид списка дневника: запоминаемые вкладка, сортировка и жанр, жанровые фасеты и жанровый фильтр списков.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 8301;

async fn add(app: &TestApp, f: Fixture, status: &str) -> i64 {
    let id = app.seed(&f).await;
    let r = app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            USER,
            json!({"title_id": id, "status": status}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    id
}

fn show(id: i64, name: &str, genres: &[(i64, &str, &str)]) -> Fixture {
    let mut f = Fixture::new(id, name, name, "ongoing");
    f.genres.clear();
    for (gid, en, ru) in genres {
        f = f.genre(*gid, en, ru);
    }
    f
}

async fn get(app: &TestApp, path: &str) -> Value {
    app.get(path, TOK_DIARY, USER).await.body
}

async fn genre_id(app: &TestApp, name_ru: &str) -> i64 {
    sqlx::query_scalar("select id from catalog.genres where name_ru = $1")
        .bind(name_ru)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn facets_count_titles_per_genre_with_the_status_and_always_include_the_selected(
    pool: PgPool,
) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let (action, drama, comedy) = (
        (1, "Action", "Экшен"),
        (8, "Drama", "Драма"),
        (4, "Comedy", "Комедия"),
    );
    add(&app, show(1, "A", &[action, drama]), "watching").await;
    add(&app, show(2, "B", &[action]), "completed").await;
    add(&app, show(3, "C", &[action, comedy]), "completed").await;
    let all = get(&app, "/v1/me/diary/facets").await;
    let names: Vec<(&str, i64)> = all["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| (g["name"].as_str().unwrap(), g["count"].as_i64().unwrap()))
        .collect();
    assert_eq!(all["total"].as_i64(), Some(3), "{all}");
    assert_eq!(names[0], ("Экшен", 3), "самый частый первым: {all}");
    assert!(
        names.contains(&("Драма", 1)) && names.contains(&("Комедия", 1)),
        "{all}"
    );
    // со статусом считаются только его записи
    let done = get(&app, "/v1/me/diary/facets?status=completed").await;
    assert_eq!(done["total"].as_i64(), Some(2), "{done}");
    let counts: std::collections::HashMap<&str, i64> = done["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| (g["name"].as_str().unwrap(), g["count"].as_i64().unwrap()))
        .collect();
    assert_eq!((counts["Экшен"], counts.get("Драма")), (2, None), "{done}");
    // выбранный жанр остаётся в ответе, даже если в этом статусе у него 0
    let drama_id = genre_id(&app, "Драма").await;
    let sel = get(
        &app,
        &format!("/v1/me/diary/facets?status=completed&genre_id={drama_id}"),
    )
    .await;
    let has = sel["genres"]
        .as_array()
        .unwrap()
        .iter()
        .any(|g| g["id"].as_i64() == Some(drama_id) && g["count"].as_i64() == Some(0));
    assert!(has, "{sel}");
}

#[sqlx::test]
async fn the_genre_filter_applies_to_the_flat_and_the_grouped_lists_in_both_sorts(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let (action, drama) = ((1, "Action", "Экшен"), (8, "Drama", "Драма"));
    let a = add(&app, show(1, "Альфа", &[action]), "watching").await;
    let _b = add(&app, show(2, "Браво", &[drama]), "watching").await;
    let c = add(&app, show(3, "Чарли", &[action, drama]), "completed").await;
    let aid = genre_id(&app, "Экшен").await;
    for sort in ["recent", "name"] {
        let flat = get(
            &app,
            &format!("/v1/me/diary/entries?genre_id={aid}&sort={sort}"),
        )
        .await;
        let ids: Vec<i64> = flat["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["title"]["id"].as_i64().unwrap())
            .collect();
        assert_eq!(ids.len(), 2, "{sort}: {flat}");
        assert!(ids.contains(&a) && ids.contains(&c), "{sort}: {ids:?}");
        let grouped = get(
            &app,
            &format!("/v1/me/diary/groups?genre_id={aid}&sort={sort}"),
        )
        .await;
        assert_eq!(
            grouped["items"].as_array().unwrap().len(),
            2,
            "{sort}: {grouped}"
        );
    }
    // вместе со статусом и без жанра
    let with_status = get(
        &app,
        &format!("/v1/me/diary/entries?genre_id={aid}&status=completed"),
    )
    .await;
    assert_eq!(
        with_status["items"].as_array().unwrap().len(),
        1,
        "{with_status}"
    );
    let none = get(&app, "/v1/me/diary/entries").await;
    assert_eq!(none["items"].as_array().unwrap().len(), 3, "{none}");
}

#[sqlx::test]
async fn the_list_view_is_remembered_and_validated(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    add(&app, show(1, "A", &[(1, "Action", "Экшен")]), "watching").await;
    let initial = get(&app, "/v1/me/diary/list-view").await;
    assert_eq!(
        (
            initial["status"].is_null(),
            initial["sort"].as_str(),
            initial["genre_id"].is_null()
        ),
        (true, Some("recent"), true),
        "{initial}"
    );
    let gid = genre_id(&app, "Экшен").await;
    let put = |body: Value| {
        let app = &app;
        async move {
            app.call(
                Method::PUT,
                "/v1/me/diary/list-view",
                Some(TOK_DIARY),
                Some(USER),
                Some(body),
            )
            .await
        }
    };
    let r = put(json!({"status": "completed", "sort": "name", "genre_id": gid})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let saved = get(&app, "/v1/me/diary/list-view").await;
    assert_eq!(
        (
            saved["status"].as_str(),
            saved["sort"].as_str(),
            saved["genre_id"].as_i64()
        ),
        (Some("completed"), Some("name"), Some(gid)),
        "{saved}"
    );
    // «все»: null сбрасывает вкладку и жанр
    let reset = put(json!({"status": null, "sort": "recent", "genre_id": null})).await;
    assert!(
        reset.body["status"].is_null() && reset.body["genre_id"].is_null(),
        "{:?}",
        reset.body
    );
    // неизвестный жанр и испорченные значения
    assert_eq!(
        put(json!({"status": null, "sort": "recent", "genre_id": 987654321}))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        put(json!({"status": "nope", "sort": "recent", "genre_id": null}))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        put(json!({"status": null, "sort": "random", "genre_id": null}))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    // остальные настройки дневника вид списка не трогает
    let settings = get(&app, "/v1/me/diary/settings").await;
    assert_eq!(
        settings["group_franchises"].as_bool(),
        Some(true),
        "{settings}"
    );
}

#[sqlx::test]
async fn the_rating_filter_is_part_of_the_remembered_view_and_old_clients_may_omit_it(
    pool: PgPool,
) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    let put = |body: Value| {
        let app = &app;
        async move {
            app.call(
                Method::PUT,
                "/v1/me/diary/list-view",
                Some(TOK_DIARY),
                Some(USER),
                Some(body),
            )
            .await
        }
    };
    let r = put(json!({"status": null, "sort": "recent", "genre_id": null, "rating": 9})).await;
    assert_eq!(r.body["rating"].as_i64(), Some(9), "{:?}", r.body);
    assert_eq!(
        get(&app, "/v1/me/diary/list-view").await["rating"].as_i64(),
        Some(9)
    );
    // клиент без поля rating сбрасывает его (значение целиком)
    let r = put(json!({"status": null, "sort": "name", "genre_id": null})).await;
    assert!(r.body["rating"].is_null(), "{:?}", r.body);
    for bad in [0, 11] {
        let r =
            put(json!({"status": null, "sort": "recent", "genre_id": null, "rating": bad})).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[sqlx::test]
async fn the_tracked_filter_keeps_titles_with_an_episode_or_dub_subscription_in_both_lists(
    pool: PgPool,
) {
    let app = TestApp::new(pool).await;
    let genre = [(1, "Action", "Экшен")];
    let (episodes, dub, plain, cancelled) = (
        add(&app, show(9101, "Серии", &genre), "watching").await,
        add(&app, show(9102, "Озвучка", &genre), "watching").await,
        add(&app, show(9103, "Без подписки", &genre), "watching").await,
        add(&app, show(9104, "Снятая подписка", &genre), "watching").await,
    );
    let uid = app.user_id(USER).await;
    for (title, state) in [(episodes, "active"), (cancelled, "cancelled")] {
        sqlx::query(
            "insert into notify.subscriptions (user_id, title_id, state) values ($1, $2, $3)",
        )
        .bind(uid)
        .bind(title)
        .bind(state)
        .execute(&app.pool)
        .await
        .unwrap();
    }
    sqlx::query("insert into diary.dub_subscriptions (user_id, title_id) values ($1, $2)")
        .bind(uid)
        .bind(dub)
        .execute(&app.pool)
        .await
        .unwrap();
    let ids = |v: &Value, grouped: bool| -> Vec<i64> {
        let mut out: Vec<i64> = v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                if grouped {
                    i["entry"]["title"]["id"].as_i64().unwrap()
                } else {
                    i["title"]["id"].as_i64().unwrap()
                }
            })
            .collect();
        out.sort();
        out
    };
    let mut want = vec![episodes, dub];
    want.sort();
    for sort in ["recent", "name"] {
        let flat = get(
            &app,
            &format!("/v1/me/diary/entries?tracked=true&sort={sort}"),
        )
        .await;
        assert_eq!(ids(&flat, false), want, "{sort}: {flat}");
        let grouped = get(
            &app,
            &format!("/v1/me/diary/groups?tracked=true&sort={sort}"),
        )
        .await;
        assert_eq!(ids(&grouped, true), want, "{sort}: {grouped}");
    }
    // без фильтра (и с tracked=false) — все четыре
    for q in ["", "?tracked=false"] {
        let all = get(&app, &format!("/v1/me/diary/entries{q}")).await;
        assert_eq!(ids(&all, false).len(), 4, "{q}: {all}");
    }
    let _ = plain;
    // фильтр запоминается вместе с видом; клиент без поля сбрасывает его
    let put = |body: Value| {
        let app = &app;
        async move {
            app.call(
                Method::PUT,
                "/v1/me/diary/list-view",
                Some(TOK_DIARY),
                Some(USER),
                Some(body),
            )
            .await
        }
    };
    let r = put(json!({"status": null, "sort": "recent", "genre_id": null, "tracked": true})).await;
    assert_eq!(r.body["tracked"], true, "{:?}", r.body);
    assert_eq!(get(&app, "/v1/me/diary/list-view").await["tracked"], true);
    let r = put(json!({"status": null, "sort": "recent", "genre_id": null})).await;
    assert_eq!(r.body["tracked"], false, "{:?}", r.body);
}
