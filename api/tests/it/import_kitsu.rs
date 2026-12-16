//! Импорт публичного списка Kitsu на моке: ник → id, постраничное чтение, записи в собственном пространстве Kitsu, недостающие тайтлы подгружаются пакетом
//! у Kitsu, сопоставление с каталогом по id MyAnimeList, оценка из `ratingTwenty`, тайтл без id MAL создаётся самим Kitsu, закрытый и несуществующий профиль.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use std::sync::{Arc, Mutex};

use anime_api::{
    jobs::import::{self, ImportConfig},
    services::{
        catalog::ingest,
        providers::{CrossId, NameEntry, NameKind, ReleaseStatus, SourceTitle},
    },
};
use axum::{
    Router,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use common::{TOK_DIARY, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;

const U: i64 = 9801;

/// Запись списка: статус Kitsu, серии, `ratingTwenty`, id MyAnimeList тайтла (`None` — у него нет такого сопоставления).
type Entry = (&'static str, i64, Option<i64>, Option<i64>);

#[derive(Default)]
struct World {
    users: HashMap<String, Option<Vec<Entry>>>,
    /// Сколько раз прочитана страница списка.
    list_requests: usize,
}

type Shared = Arc<Mutex<World>>;

async fn users(State(w): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = w.lock().unwrap();
    let nick = q.get("filter[slug]").or(q.get("filter[name]"));
    let found = nick.is_some_and(|n| w.users.contains_key(n));
    // slug «reader» — id 1, «closed» — id 2; по `name` никто не найден
    let data: Vec<Value> = match nick.map(String::as_str) {
        Some("reader") if q.contains_key("filter[slug]") && found => {
            vec![json!({"id": "1", "type": "users"})]
        }
        Some("closed") if q.contains_key("filter[slug]") && found => {
            vec![json!({"id": "2", "type": "users"})]
        }
        _ => vec![],
    };
    axum::Json(json!({"data": data})).into_response()
}

async fn library(State(w): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let mut w = w.lock().unwrap();
    w.list_requests += 1;
    let user = match q.get("filter[userId]").map(String::as_str) {
        Some("1") => "reader",
        Some("2") => "closed",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let Some(Some(list)) = w.users.get(user) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let offset: usize = q["page[offset]"].parse().unwrap();
    let limit: usize = q["page[limit]"].parse().unwrap();
    let mut data = vec![];
    for (i, (status, progress, rating, _)) in list.iter().enumerate().skip(offset).take(limit) {
        data.push(json!({
            "id": format!("e{i}"), "type": "libraryEntries",
            "attributes": {"status": status, "progress": progress, "ratingTwenty": rating, "notes": null},
            "relationships": {"anime": {"data": {"type": "anime", "id": (KITSU_BASE + i).to_string()}}}
        }));
    }
    axum::Json(json!({"data": data})).into_response()
}

/// Id тайтла Kitsu = `KITSU_BASE` + номер записи читателя. Пакет по `filter[id]` отдаёт эти тайтлы с `mappings`.
const KITSU_BASE: usize = 500;

async fn anime(State(w): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = w.lock().unwrap();
    let Some(Some(list)) = w.users.get("reader") else {
        return axum::Json(json!({"data": []})).into_response();
    };
    let (mut data, mut included) = (vec![], vec![]);
    for id in q["filter[id]"].split(',') {
        let Some(i) = id
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(KITSU_BASE))
        else {
            continue;
        };
        let Some((_, _, _, mal)) = list.get(i) else {
            continue;
        };
        let links: Vec<Value> = mal
            .iter()
            .map(|_| json!({"type": "mappings", "id": format!("m{i}")}))
            .collect();
        data.push(json!({"id": id, "type": "anime",
            "attributes": {"canonicalTitle": format!("Kitsu title {i}"), "titles": {"en_jp": format!("Kitsu title {i}")},
                           "subtype": "TV", "status": "finished", "startDate": "2020-01-01", "episodeCount": 12,
                           "ageRating": "PG", "nsfw": false},
            "relationships": {"mappings": {"data": links}}}));
        if let Some(m) = mal {
            included.push(json!({"id": format!("m{i}"), "type": "mappings",
                "attributes": {"externalSite": "myanimelist/anime", "externalId": m.to_string()}}));
        }
    }
    axum::Json(json!({"data": data, "included": included, "links": {}})).into_response()
}

async fn start_mock(world: Shared) -> String {
    let app = Router::new()
        .route("/api/edge/users", axum::routing::get(users))
        .route("/api/edge/library-entries", axum::routing::get(library))
        .route("/api/edge/anime", axum::routing::get(anime))
        .with_state(world);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn app_for(pool: PgPool, url: &str) -> TestApp {
    TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "shikimori,kitsu"),
            ("KITSU_BASE_URL", url),
            ("KITSU_RPS", "5"),
            ("KITSU_RPM_WORKER", "120"),
            ("KITSU_RPM_API", "120"),
        ],
    )
    .await
}

fn cfg() -> ImportConfig {
    ImportConfig {
        batch: 3,
        lease_secs: 60.0,
        retry_delay_secs: 0.0,
        max_failures: 3,
    }
}

/// Тайтл уже в каталоге (запись Shikimori принята): импорту не нужно ходить к Shikimori за сведениями.
async fn seed_title(app: &TestApp, mal_id: i64) {
    let rec = SourceTitle {
        provider: "shikimori".into(),
        external_id: mal_id.to_string(),
        names: vec![NameEntry {
            name: format!("Title {mal_id}"),
            kind: NameKind::Orig,
            lang: None,
        }],
        kind: Some("tv".into()),
        release_status: Some(ReleaseStatus::Released),
        episodes_total: Some(12),
        adult: Some(false),
        // как у настоящей записи Shikimori: id MyAnimeList совпадает с его id
        cross_ids: vec![CrossId {
            provider: "mal".into(),
            id: mal_id.to_string(),
        }],
        ..Default::default()
    };
    let enabled = |p: &str| app.providers.is_enabled(p);
    ingest::ingest_title(&app.pool, app.providers.config(), &enabled, &rec)
        .await
        .unwrap();
}

async fn run(app: &TestApp, nick: &str) -> Value {
    app.user_id(U).await;
    assert_eq!(app.grant_pro(U, 30).await.status, StatusCode::OK);
    let r = app
        .post(
            "/v1/me/diary/imports",
            TOK_DIARY,
            U,
            json!({"source": "kitsu", "username": nick}),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(r.body["source"], "kitsu");
    let id = r.body["id"].as_str().unwrap().to_string();
    for _ in 0..30 {
        let n = import::run_pending(&app.pool, &app.providers, &cfg())
            .await
            .unwrap();
        if n == 0 {
            break;
        }
    }
    let j = app
        .get(&format!("/v1/me/diary/imports/{id}"), TOK_DIARY, U)
        .await;
    assert_eq!(j.status, StatusCode::OK, "{:?}", j.body);
    j.body
}

#[sqlx::test]
async fn a_kitsu_list_is_imported_in_its_own_id_space_and_matches_the_catalog_by_mal_id(
    pool: PgPool,
) {
    // 99 записей без id MAL заполняют первую страницу (100): вторая страница читается обязательно; такие тайтлы создаёт сам Kitsu
    let mut list: Vec<Entry> = (0..99).map(|_| ("completed", 1, Some(10), None)).collect();
    list.push(("current", 5, Some(15), Some(1)));
    list.push(("planned", 0, None, Some(2)));
    list.push(("completed", 12, Some(20), Some(3)));
    list.push(("on_hold", 4, Some(3), Some(4)));
    list.push(("dropped", 2, Some(2), Some(5)));
    let mut w = World::default();
    w.users.insert("reader".into(), Some(list));
    let world: Shared = Arc::new(Mutex::new(w));
    let url = start_mock(world.clone()).await;
    let app = app_for(pool.clone(), &url).await;
    for id in 1..=5 {
        seed_title(&app, id).await;
    }

    let j = run(&app, "reader").await;
    assert_eq!(j["status"], "done", "{j}");
    assert_eq!(
        j["total"], 104,
        "в импорт попадают и записи без id MAL: {j}"
    );
    assert_eq!(j["added"], 104, "{j}");
    assert_eq!(
        world.lock().unwrap().list_requests,
        2,
        "две страницы списка"
    );
    // тайтлы с id MAL слились с уже известными (пять Shikimori), остальные 99 созданы Kitsu: дублей нет
    assert_eq!(app.count("select count(*) from catalog.titles").await, 104);

    type Row = (String, String, i32, Option<i16>);
    let rows: Vec<Row> = sqlx::query_as(
        "select x.external_id, e.status, e.progress, e.rating from diary.entries e
         join catalog.title_external_ids x on x.title_id = e.title_id and x.provider = 'shikimori'
         order by x.external_id::int",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let got: Vec<(&str, &str, i32, Option<i16>)> = rows
        .iter()
        .map(|(a, b, c, d)| (a.as_str(), b.as_str(), *c, *d))
        .collect();
    assert_eq!(
        got,
        vec![
            ("1", "watching", 5, Some(8)),
            ("2", "planned", 0, None),
            ("3", "completed", 12, Some(10)),
            ("4", "on_hold", 4, Some(2)),
            ("5", "dropped", 2, Some(1)),
        ]
    );
    // тайтлы привязаны и к Kitsu: следующий импорт или поиск найдёт их по собственному id
    let own: i64 = sqlx::query_scalar(
        "select count(*) from catalog.title_external_ids where provider = 'kitsu'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(own, 104);
}

#[sqlx::test]
async fn an_unknown_nick_and_a_closed_profile_fail_with_clear_codes(pool: PgPool) {
    let mut w = World::default();
    w.users.insert("closed".into(), None);
    let world: Shared = Arc::new(Mutex::new(w));
    let url = start_mock(world).await;
    let app = app_for(pool, &url).await;

    let j = run(&app, "nobody").await;
    assert_eq!(
        (j["status"].as_str(), j["error"].as_str()),
        (Some("failed"), Some("profile_not_found")),
        "{j}"
    );

    // по одной активной задаче: первая закончилась, можно начать следующую
    let j = run(&app, "closed").await;
    assert_eq!(
        (j["status"].as_str(), j["error"].as_str()),
        (Some("failed"), Some("profile_private")),
        "{j}"
    );
}
