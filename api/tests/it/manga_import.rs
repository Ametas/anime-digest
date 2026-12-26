//! Импорт списка манги: по нику из Shikimori и файлом MyAnimeList XML. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::{
    common::{TOK_DIARY, TestApp, shiki::MockShiki},
    manga::{USER, manga, reader},
};
use anime_api::jobs::import::{self, ImportConfig};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

const START: &str = "/v1/me/diary/imports";

fn rate(id: i64, status: &str, score: i64, chapters: i64, volumes: i64) -> Value {
    json!({"id": id * 10, "status": status, "score": score, "episodes": null, "chapters": chapters, "volumes": volumes,
           "text": null, "anime": null, "manga": {"id": id, "name": format!("M{id}")}})
}

/// На Shikimori: «Берсерк» (2, выходит), законченная манга (3: 10 глав, 2 тома), яой (4) и ранобэ (5, выходит).
async fn app(pool: &PgPool) -> (TestApp, MockShiki) {
    let mock = MockShiki::start().await;
    let app = reader(pool, &mock).await;
    {
        let mut st = mock.state.lock().unwrap();
        let mut done = manga(3, "Finished", "Законченная");
        done["status"] = json!("released");
        done["chapters"] = json!(10);
        done["volumes"] = json!(2);
        let mut yaoi = manga(4, "Yaoi", "Яой");
        yaoi["isCensored"] = json!(true);
        yaoi["genres"] = json!([{"id": "65", "name": "Yaoi", "russian": "Яой", "kind": "genre"}]);
        let mut novel = manga(5, "Novel", "Ранобэ");
        novel["kind"] = json!("light_novel");
        for (id, m) in [(3, done), (4, yaoi), (5, novel)] {
            st.mangas.insert(id, m);
        }
    }
    mock.add_user("reader", 77, vec![], false);
    app.user_id(USER).await;
    assert_eq!(app.grant_pro(USER, 30).await.status, StatusCode::OK);
    (app, mock)
}

/// Доводит задачу до конца и возвращает её.
async fn finish(app: &TestApp, job: &Value) -> Value {
    let cfg = ImportConfig {
        batch: 2,
        retry_delay_secs: 0.0,
        ..ImportConfig::default()
    };
    for _ in 0..10 {
        import::run_pending(&app.pool, &app.providers, &cfg)
            .await
            .unwrap();
    }
    let path = format!("{START}/{}", job["id"].as_str().unwrap());
    app.get(&path, TOK_DIARY, USER).await.body
}

type Row = (String, String, i32, i32, Option<i16>);

/// Записи дневника: вид, статус, главы, тома, оценка.
async fn entries(app: &TestApp) -> Vec<Row> {
    sqlx::query_as(
        "select t.name_ru, e.status, e.progress, e.progress_volumes, e.rating
         from diary.entries e join catalog.titles t on t.id = e.title_id
         where t.media_type = 'manga' order by t.shikimori_id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

fn row(name: &str, status: &str, chapters: i32, volumes: i32, rating: Option<i16>) -> Row {
    (name.into(), status.into(), chapters, volumes, rating)
}

async fn used(app: &TestApp, media: &str) -> Value {
    let path = format!("/v1/me/diary/summary?media={media}");
    app.get(&path, TOK_DIARY, USER).await.body["used"].clone()
}

#[sqlx::test]
async fn a_manga_list_comes_by_nick_with_chapters_volumes_and_ratings(pool: PgPool) {
    let (app, mock) = app(&pool).await;
    mock.state.lock().unwrap().manga_rates = vec![
        rate(2, "watching", 9, 386, 42),
        rate(3, "completed", 8, 500, 0),
        rate(4, "completed", 10, 5, 1),
        rate(5, "planned", 0, 7, 1),
        rate(99, "watching", 0, 1, 0),
    ];
    let body = json!({"source": "shikimori", "username": "reader", "media": "manga"});
    let r = app.post(START, TOK_DIARY, USER, body.clone()).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(r.body["media"], "manga");
    let job = finish(&app, &r.body).await;
    assert_eq!(job["status"], "done", "{job:?}");
    let counts = ["total", "added", "skipped_adult", "not_found"].map(|k| job[k].clone());
    assert_eq!(counts, [json!(5), json!(3), json!(1), json!(1)], "{job:?}");
    let list = [
        row("Берсерк", "watching", 386, 42, Some(9)),
        // лишние главы обрезаны по числу глав, тома законченной манги заполнены
        row("Законченная", "completed", 10, 2, Some(8)),
        row("Ранобэ", "planned", 0, 0, None),
    ];
    assert_eq!(entries(&app).await, list);
    // место занято у манги, аниме не тронуто
    assert_eq!(
        (used(&app, "manga").await, used(&app, "anime").await),
        (json!(3), json!(0))
    );

    // повторный импорт ничего не перезаписывает
    let r = app.post(START, TOK_DIARY, USER, body).await;
    let job = finish(&app, &r.body).await;
    assert_eq!(
        (&job["added"], &job["skipped"]),
        (&json!(0), &json!(3)),
        "{job:?}"
    );
    assert_eq!(entries(&app).await, list);
}

#[sqlx::test]
async fn a_file_says_itself_that_it_is_a_manga_list_and_the_manga_limit_applies(pool: PgPool) {
    let (app, mock) = app(&pool).await;
    sqlx::query("update billing.plan_features set int_limit = 1 where feature_key = 'diary.max_manga_entries'")
        .execute(&pool)
        .await
        .unwrap();
    let one = |id: i64| {
        format!(
            "<manga><manga_mangadb_id>{id}</manga_mangadb_id><my_read_volumes>1</my_read_volumes><my_read_chapters>6</my_read_chapters><my_score>0</my_score><my_status>Reading</my_status></manga>"
        )
    };
    let file = format!(
        "<myanimelist><myinfo><user_export_type>2</user_export_type></myinfo>{}{}</myanimelist>",
        one(2),
        one(3)
    );
    let path = format!("{START}/file?name=mangas.xml");
    let r = app
        .post_raw(&path, TOK_DIARY, USER, file.clone().into_bytes())
        .await;
    assert_eq!(
        (&r.body["media"], &r.body["status"]),
        (&json!("manga"), &json!("queued"))
    );
    let job = finish(&app, &r.body).await;
    assert_eq!(
        (&job["added"], &job["over_limit"]),
        (&json!(1), &json!(1)),
        "{job:?}"
    );
    assert_eq!(
        entries(&app).await,
        [row("Берсерк", "watching", 6, 1, None)]
    );

    // манга выключена: файл с мангой по-прежнему не принимается, задача по нику — тоже
    let off = TestApp::with_shiki(pool.clone(), &mock).await;
    let r = off
        .post_raw(&path, TOK_DIARY, USER, file.into_bytes())
        .await;
    assert_eq!(r.body["error"], "file_not_anime", "{:?}", r.body);
    let body = json!({"source": "shikimori", "username": "reader", "media": "manga"});
    let r = off.post(START, TOK_DIARY, USER, body).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
}

#[sqlx::test]
async fn a_source_without_manga_lists_is_refused(pool: PgPool) {
    let (app, _mock) = app(&pool).await;
    let body = json!({"source": "kitsu", "username": "reader", "media": "manga"});
    let r = app.post(START, TOK_DIARY, USER, body).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
}

#[sqlx::test]
async fn my_manga_and_the_anime_with_the_same_number_are_left_alone(pool: PgPool) {
    let (app, mock) = app(&pool).await;
    let add = async |media: &str, status: &str| -> Value {
        let body = json!({"source": "shikimori", "external_id": "2", "media": media, "status": status, "progress": 1});
        let r = app
            .post("/v1/me/diary/entries/from-source", TOK_DIARY, USER, body)
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        r.body["entry"].clone()
    };
    let anime = add("anime", "dropped").await;
    let mine = add("manga", "on_hold").await;
    mock.state.lock().unwrap().manga_rates = vec![
        rate(2, "watching", 9, 386, 42),
        rate(5, "watching", 0, 3, 1),
    ];
    let body = json!({"source": "shikimori", "username": "reader", "media": "manga"});
    let r = app.post(START, TOK_DIARY, USER, body).await;
    let job = finish(&app, &r.body).await;
    assert_eq!(
        (&job["added"], &job["skipped"]),
        (&json!(1), &json!(1)),
        "{job:?}"
    );
    for before in [anime, mine] {
        let path = format!("/v1/me/diary/entries/{}", before["title"]["id"]);
        let after = app.get(&path, TOK_DIARY, USER).await.body;
        for field in [
            "status",
            "progress",
            "progress_volumes",
            "rating",
            "updated_at",
        ] {
            assert_eq!(after[field], before[field], "{field}");
        }
    }
    assert_eq!(
        (used(&app, "manga").await, used(&app, "anime").await),
        (json!(2), json!(1))
    );
}
