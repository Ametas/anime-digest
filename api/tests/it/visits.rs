//! Посещения сайта (`services::visits`): визит гостя и пользователя, вход, отказ, действия и дневные итоги.

use crate::{
    common::*,
    web_login::{app_with_telegram, cookie_token, now},
};
use anime_api::services::visits::{KEEP_DAYS, roll_up};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

const AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/143.0.0.0 Safari/537.36";
const VISIT: &str = "/v1/public/visit";

fn browser(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut headers = vec![
        ("x-requested-with", "anime-hub"),
        ("user-agent", AGENT),
        ("host", "site.example"),
        ("cf-ipcountry", "RU"),
        ("x-forwarded-for", "203.0.113.9"),
    ];
    headers.extend(extra);
    headers
}

fn view(path: &str) -> Value {
    json!({"events":[{"kind":"view","path":path}]})
}

impl TestApp {
    async fn visit(&self, cookie: Option<&str>, body: Value) -> Resp {
        let r = self
            .web(Method::POST, VISIT, cookie, &browser(&[]), Some(body))
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
        r
    }
}

/// Вход из браузера, где уже есть номер гостя.
async fn enter(app: &TestApp, guest: &str) -> String {
    let state = app.begin_login().await;
    let cookies = format!("{state}; {guest}");
    let r = app.callback(&state, Some(&cookies), 4242, now()).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let token = cookie_token(&r.headers, "__Host-session").unwrap();
    format!("__Host-session={token}")
}

async fn number(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

fn guest(r: &Resp) -> String {
    let id = cookie_token(&r.headers, "__Host-guest").expect("номер гостя");
    format!("__Host-guest={id}")
}

#[sqlx::test]
async fn a_guest_is_recognized_by_the_cookie_and_the_visit_ends_after_a_pause(db: PgPool) {
    let app = TestApp::new(db.clone()).await;
    let first = json!({"events":[{"kind":"view","path":"/"}],"referrer":"https://yandex.ru/search?text=secret"});
    let cookie = guest(&app.visit(None, first).await);
    app.visit(
        Some(&cookie),
        json!({"events":[{"kind":"time","path":"/","seconds":40},{"kind":"view","path":"/anime/777-unknown"},{"kind":"view","path":"/admin/users"}]}),
    )
    .await;
    type Row = (
        String,
        String,
        Option<String>,
        String,
        String,
        String,
        String,
        i32,
        i32,
        bool,
    );
    let row: Row = sqlx::query_as(
        "select source,referrer,country,device,browser,entry_page,exit_page,views,seconds,repeated from hub.site_visits",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        row,
        (
            "search".into(),
            "yandex.ru".into(),
            Some("RU".into()),
            "desktop".into(),
            "Chrome".into(),
            "/".into(),
            "/anime/:id".into(),
            2,
            40,
            false
        )
    );
    // тайтла нет в каталоге: страница сосчитана без него
    assert_eq!(
        number(
            &db,
            "select count(*) from hub.site_hits where title_id is null"
        )
        .await,
        2
    );

    sqlx::query("update hub.site_visits set last_at=now()-interval '31 minutes'")
        .execute(&db)
        .await
        .unwrap();
    // отчёт о времени после перерыва визита не начинает, просмотр начинает
    let late = json!({"events":[{"kind":"time","path":"/","seconds":60}]});
    app.visit(Some(&cookie), late).await;
    assert_eq!(number(&db, "select count(*) from hub.site_visits").await, 1);
    app.visit(Some(&cookie), view("/")).await;
    assert_eq!(
        number(&db, "select count(*) from hub.site_visits where repeated").await,
        1
    );
}

#[sqlx::test]
async fn two_tabs_opened_at_once_make_one_visit(db: PgPool) {
    let app = TestApp::new(db.clone()).await;
    let cookie = "__Host-guest=6f1b8a52-2f5e-4a53-9d0c-0d5c9d5a1b11";
    tokio::join!(
        app.visit(Some(cookie), view("/")),
        app.visit(Some(cookie), view("/privacy")),
        app.visit(Some(cookie), view("/login.html"))
    );
    assert_eq!(number(&db, "select count(*) from hub.site_visits").await, 1);
    assert_eq!(
        number(&db, "select views::bigint from hub.site_visits").await,
        3
    );
}

#[sqlx::test]
async fn signing_in_is_counted_by_source_but_never_ties_the_guest_to_the_account(db: PgPool) {
    let (app, _telegram) = app_with_telegram(db.clone()).await;
    let from = json!({"events":[{"kind":"view","path":"/"}],"from":"channel-news"});
    let cookie = guest(&app.visit(None, from).await);
    let session = enter(&app, &cookie).await;
    let counted: Vec<(String, String, i64)> =
        sqlx::query_as("select metric,key,value from hub.site_daily order by metric")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(
        counted,
        [
            ("login".into(), "channel".into(), 1),
            ("signup".into(), "channel".into(), 1)
        ]
    );

    // страница ещё помнит старую cookie: сервер её стирает и пишет визит на пользователя
    let both = format!("{session}; {cookie}");
    let r = app
        .visit(
            Some(&both),
            json!({"events":[{"kind":"view","path":"/diary"}],"from":"login"}),
        )
        .await;
    assert!(cookie_token(&r.headers, "__Host-guest").is_none());
    assert!(
        r.headers
            .get_all("set-cookie")
            .iter()
            .any(|c| c.to_str().unwrap().starts_with("__Host-guest=;"))
    );
    let owners: Vec<(bool, bool, String)> = sqlx::query_as(
        "select user_id is not null, guest is not null, source from hub.site_visits order by id",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        owners,
        [
            (false, true, "channel".into()),
            (true, false, "login".into())
        ]
    );
}

#[sqlx::test]
async fn actions_come_from_requests_and_need_an_open_visit(db: PgPool) {
    let (app, _telegram) = app_with_telegram(db.clone()).await;
    let session = app.sign_in(4242, now()).await;
    let search = || {
        app.web(
            Method::GET,
            "/v1/catalog/search?q=test",
            Some(&session),
            &[],
            None,
        )
    };
    assert_eq!(search().await.status, StatusCode::OK);
    assert_eq!(number(&db, "select count(*) from hub.site_hits").await, 0);
    app.visit(Some(&session), view("/search")).await;
    for _ in 0..3 {
        assert_eq!(search().await.status, StatusCode::OK);
    }
    // неудачный запрос действием не считается
    let bad = json!({"title_id": 999_999});
    let r = app
        .web(
            Method::POST,
            "/v1/me/diary/entries",
            Some(&session),
            &browser(&[]),
            Some(bad),
        )
        .await;
    assert!(r.status.is_client_error());
    let actions: Vec<String> =
        sqlx::query_scalar("select name from hub.site_hits where kind='action'")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(
        actions,
        ["search"],
        "поиск уходит на каждую паузу в наборе, считаем один раз"
    );
}

#[sqlx::test]
async fn a_refusal_erases_the_history_and_stops_counting(db: PgPool) {
    let app = TestApp::new(db.clone()).await;
    let cookie = guest(&app.visit(None, view("/")).await);
    app.visit(None, view("/")).await;
    let r = app
        .web(
            Method::PUT,
            VISIT,
            Some(&cookie),
            &browser(&[]),
            Some(json!({"counted":false})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        cookie_token(&r.headers, "__Host-visits").as_deref(),
        Some("off")
    );
    assert_eq!(
        number(&db, "select count(*) from hub.site_visits").await,
        1,
        "чужой визит остаётся"
    );

    let off = "__Host-visits=off";
    let r = app.visit(Some(off), view("/")).await;
    assert!(cookie_token(&r.headers, "__Host-guest").is_none());
    assert_eq!(number(&db, "select count(*) from hub.site_visits").await, 1);
    let choice = app.web(Method::GET, VISIT, Some(off), &[], None).await;
    assert_eq!(choice.body, json!({"counted":false,"keep_days":KEEP_DAYS}));
}

#[sqlx::test]
async fn robots_foreign_pages_and_garbage_leave_no_trace(db: PgPool) {
    let app = TestApp::new(db.clone()).await;
    let robot = [
        ("x-requested-with", "anime-hub"),
        ("user-agent", "Googlebot/2.1"),
    ];
    let r = app
        .web(Method::POST, VISIT, None, &robot, Some(view("/")))
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let plain = [("user-agent", AGENT)];
    let r = app
        .web(Method::POST, VISIT, None, &plain, Some(view("/")))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    app.visit(None, view("/wp-login.php")).await;
    assert_eq!(number(&db, "select count(*) from hub.site_visits").await, 0);
}

#[sqlx::test]
async fn finished_days_are_summed_once_and_old_visits_are_removed(db: PgPool) {
    let app = TestApp::new(db.clone()).await;
    let cookie = guest(&app.visit(None, view("/")).await);
    app.visit(Some(&cookie), view("/privacy")).await;
    assert_eq!(roll_up(&db).await.unwrap(), 0, "сегодняшний день ещё идёт");
    for (days, left) in [(3, 1), (i64::from(KEEP_DAYS) + 1, 0)] {
        sqlx::query("update hub.site_visits set started_at=now()-make_interval(days=>$1::int),last_at=now()-make_interval(days=>$1::int)")
            .bind(days as i32)
            .execute(&db)
            .await
            .unwrap();
        assert!(roll_up(&db).await.unwrap() > 0);
        assert_eq!(
            number(&db, "select count(*) from hub.site_visits").await,
            left
        );
        let totals: Vec<(String, String, i64)> = sqlx::query_as(
            "select metric,key,value from hub.site_daily where day=(now() at time zone 'Europe/Moscow')::date-$1::int and metric in ('visits','visitors','views','page') order by 1,2",
        )
        .bind(days as i32)
        .fetch_all(&db)
        .await
        .unwrap();
        let expected = [
            ("page", "/", 1),
            ("page", "/privacy", 1),
            ("views", "guest", 2),
            ("visitors", "guest", 1),
            ("visits", "all", 1),
            ("visits", "guest", 1),
        ];
        assert_eq!(
            totals,
            expected.map(|(m, k, v)| (m.to_owned(), k.to_owned(), v))
        );
    }
    assert_eq!(roll_up(&db).await.unwrap(), 0);
}
