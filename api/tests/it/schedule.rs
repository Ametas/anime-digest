//! Расписание выхода серий: суточный сбор берёт и записи «Смотрю», `GET /v1/me/schedule` читает собранное из своей БД.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::jobs::notify;
use axum::http::StatusCode;
use common::{TOK_DIARY, TestApp, shiki::Fixture, shiki::MockShiki};
use sqlx::PgPool;
use std::time::Duration;

const USER: i64 = 8301;
const OTHER: i64 = 8302;
const DAY: Duration = Duration::from_secs(86_400);

async fn app(pool: PgPool, mock: &MockShiki) -> TestApp {
    TestApp::with_shiki(pool, mock).await
}

/// Онгоинг: 3 серии вышли, четвёртая — через `hours` часов.
async fn airing(app: &TestApp, mock: &MockShiki, id: i64, hours: i64) -> i64 {
    let at = (chrono::Utc::now() + chrono::Duration::hours(hours)).to_rfc3339();
    let f = Fixture::new(id, &format!("Show {id}"), &format!("Шоу {id}"), "ongoing")
        .episodes(12, 3)
        .next_episode(&at);
    mock.add(f.clone());
    app.seed(&f).await
}

async fn watch(app: &TestApp, telegram: i64, title: i64, status: &str) {
    let uid = app.user_id(telegram).await;
    sqlx::query("insert into diary.entries (user_id, title_id, status, progress) values ($1, $2, $3, 2) on conflict (user_id, title_id) do update set status = $3")
        .bind(uid)
        .bind(title)
        .bind(status)
        .execute(&app.pool)
        .await
        .unwrap();
}

/// Событие выхода: серия `episode` у тайтла через `hours` часов от сейчас.
async fn event(
    app: &TestApp,
    title: i64,
    provider: &str,
    kind: &str,
    episode: i32,
    hours: i64,
    precision: &str,
) {
    sqlx::query(
        "insert into catalog.schedule_events (title_id, provider, kind, episode, at, precision)
         values ($1, $2, $3, $4, now() + make_interval(hours => $5::int), $6)
         on conflict (title_id, provider, kind, episode) do update set at = excluded.at, precision = excluded.precision",
    )
    .bind(title)
    .bind(provider)
    .bind(kind)
    .bind(episode)
    .bind(hours as i32)
    .bind(precision)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn checked(app: &TestApp, title: i64, hours_ago: i32) {
    sqlx::query("insert into notify.title_checks (title_id, checked_at) values ($1, now() - make_interval(hours => $2)) on conflict (title_id) do update set checked_at = excluded.checked_at")
        .bind(title)
        .bind(hours_ago)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn schedule(app: &TestApp, telegram: i64, query: &str) -> common::Resp {
    app.get(&format!("/v1/me/schedule{query}"), TOK_DIARY, telegram)
        .await
}

fn items(body: &serde_json::Value) -> Vec<&serde_json::Value> {
    body["days"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|d| d["items"].as_array().unwrap())
        .collect()
}

#[sqlx::test]
async fn the_daily_sync_covers_watching_entries_but_not_other_statuses_or_finished_titles(
    pool: PgPool,
) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let watching = airing(&app, &m, 41_001, 5).await;
    let planned = airing(&app, &m, 41_002, 5).await;
    let completed = airing(&app, &m, 41_003, 5).await;
    let done = Fixture::new(41_004, "Done", "Готово", "released").episodes(12, 12);
    m.add(done.clone());
    let done_id = app.seed(&done).await;
    for (t, s) in [
        (watching, "watching"),
        (planned, "planned"),
        (completed, "completed"),
        (done_id, "watching"),
    ] {
        watch(&app, USER, t, s).await;
    }
    // приём тайтла в каталог сам пишет ближайшую серию; чтобы увидеть, кого собирает именно суточный сбор, начинаем с чистого расписания
    sqlx::query("delete from catalog.schedule_events")
        .execute(&app.pool)
        .await
        .unwrap();
    m.clear_requests();
    let n = notify::sync_daily(&app.pool, &app.providers, DAY)
        .await
        .unwrap();
    assert_eq!(
        n, 1,
        "обновлён только идущий тайтл в статусе «Смотрю»: ни planned, ни completed, ни завершённый"
    );
    let has_event = |t: i64| {
        sqlx::query_scalar::<_, bool>("select exists (select 1 from catalog.schedule_events where title_id = $1 and kind = 'air_jp')").bind(t)
    };
    assert!(has_event(watching).fetch_one(&app.pool).await.unwrap());
    assert!(!has_event(planned).fetch_one(&app.pool).await.unwrap());
}

#[sqlx::test]
async fn a_title_that_becomes_watching_is_picked_up_without_waiting_for_the_next_day(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let t = airing(&app, &m, 41_010, 5).await;
    watch(&app, USER, t, "watching").await;
    let n = notify::refresh_stale(&app.pool, &app.providers)
        .await
        .unwrap();
    assert_eq!(n, 1, "тайтл без проверки подтягивается сразу");
    assert_eq!(
        notify::refresh_stale(&app.pool, &app.providers)
            .await
            .unwrap(),
        0,
        "и не запрашивается снова и снова"
    );
}

#[sqlx::test]
async fn adult_and_hidden_titles_are_not_requested_by_the_worker(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let t = airing(&app, &m, 41_020, 5).await;
    watch(&app, USER, t, "watching").await;
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(t)
        .execute(&app.pool)
        .await
        .unwrap();
    m.clear_requests();
    assert_eq!(
        notify::sync_daily(&app.pool, &app.providers, DAY)
            .await
            .unwrap(),
        0
    );
    assert_eq!(m.count("/api/graphql"), 0);
}

#[sqlx::test]
async fn the_week_lists_watching_and_subscribed_titles_by_the_users_local_day(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let a = airing(&app, &m, 41_030, 1).await;
    let b = airing(&app, &m, 41_031, 30).await;
    let planned = airing(&app, &m, 41_032, 2).await;
    let subscribed = airing(&app, &m, 41_033, 3).await;
    watch(&app, USER, a, "watching").await;
    watch(&app, USER, b, "watching").await;
    watch(&app, USER, planned, "planned").await;
    let uid = app.user_id(USER).await;
    sqlx::query("insert into notify.subscriptions (user_id, title_id) values ($1, $2)")
        .bind(uid)
        .bind(subscribed)
        .execute(&app.pool)
        .await
        .unwrap();
    for (t, h) in [(a, 1), (b, 30), (planned, 2), (subscribed, 3)] {
        event(&app, t, "shikimori", "air_jp", 4, h, "exact").await;
        checked(&app, t, 1).await;
    }
    let r = schedule(&app, USER, "").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        r.body["days"].as_array().unwrap().len(),
        7,
        "по умолчанию неделя, пустые дни тоже на месте"
    );
    assert_eq!(r.body["approximate"], false);
    let list = items(&r.body);
    let ids: Vec<i64> = list
        .iter()
        .map(|i| i["title"]["id"].as_i64().unwrap())
        .collect();
    assert!(
        ids.contains(&a) && ids.contains(&b) && ids.contains(&subscribed),
        "{ids:?}"
    );
    assert!(
        !ids.contains(&planned),
        "«Запланировано» без подписки в расписание не попадает"
    );
    assert!(
        list.windows(2)
            .all(|w| w[0]["at"].as_str() <= w[1]["at"].as_str()),
        "внутри окна — по времени"
    );
    let sub = list
        .iter()
        .find(|i| i["title"]["id"] == subscribed)
        .unwrap();
    assert!(
        sub["status"].is_null(),
        "по подписке без записи статуса нет"
    );
    let mine = list.iter().find(|i| i["title"]["id"] == a).unwrap();
    assert_eq!(mine["status"], "watching");
    assert_eq!(mine["progress"], 2);
    assert_eq!(mine["episode"], 4.0);
    // чужой дневник не виден
    assert!(items(&schedule(&app, OTHER, "").await.body).is_empty());
}

#[sqlx::test]
async fn days_are_cut_by_the_users_timezone_and_the_window_is_validated(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let t = airing(&app, &m, 41_040, 1).await;
    watch(&app, USER, t, "watching").await;
    checked(&app, t, 1).await;
    // событие ровно в 18:00 UTC завтрашнего дня: в Токио (UTC+9) это уже послезавтра 03:00
    sqlx::query("insert into catalog.schedule_events (title_id, provider, kind, episode, at, precision) values ($1, 'shikimori', 'air_jp', 4, (date_trunc('day', now() at time zone 'utc') + interval '1 day 18 hours') at time zone 'utc', 'exact') on conflict (title_id, provider, kind, episode) do update set at = excluded.at")
        .bind(t)
        .execute(&app.pool)
        .await
        .unwrap();
    let uid = app.user_id(USER).await;
    let day_of = |tz: &'static str| {
        let app = &app;
        async move {
            sqlx::query("update hub.users set timezone = $2 where id = $1")
                .bind(uid)
                .bind(tz)
                .execute(&app.pool)
                .await
                .unwrap();
            let r = schedule(app, USER, "?from=2000-01-01&to=2000-01-02").await; // окно вне события: проверяем только пояс и форму
            assert_eq!(r.body["timezone"], tz);
            let today: String = sqlx::query_scalar("select (now() at time zone $1)::date::text")
                .bind(tz)
                .fetch_one(&app.pool)
                .await
                .unwrap();
            let r = schedule(
                app,
                USER,
                &format!(
                    "?from={today}&to={}",
                    chrono::NaiveDate::parse_from_str(&today, "%Y-%m-%d").unwrap()
                        + chrono::Duration::days(3)
                ),
            )
            .await;
            r.body["days"]
                .as_array()
                .unwrap()
                .iter()
                .position(|d| !d["items"].as_array().unwrap().is_empty())
        }
    };
    let utc = day_of("UTC").await;
    let tokyo = day_of("Asia/Tokyo").await;
    // Токио: событие 03:00 послезавтра по его календарю, а «сегодня» в Токио до 15:00 UTC совпадает с сегодняшним днём UTC,
    // после 15:00 UTC уже завтрашнее. Поэтому ожидаемый номер дня считаем по часам теста, а не фиксируем.
    let tokyo_expected: i32 = sqlx::query_scalar(
        "select ((date_trunc('day', now() at time zone 'utc') + interval '1 day 18 hours') at time zone 'utc' at time zone 'Asia/Tokyo')::date - (now() at time zone 'Asia/Tokyo')::date",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        (utc, tokyo),
        (Some(1), Some(tokyo_expected as usize)),
        "UTC: завтра (день 1 от сегодняшнего UTC); Токио: день события считается в поясе пользователя"
    );
    // валидация окна
    assert_eq!(
        schedule(&app, USER, "?from=2026-05-10&to=2026-05-01")
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        schedule(&app, USER, "?from=2026-01-01&to=2026-02-15")
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        schedule(&app, USER, "?from=ерунда").await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        schedule(&app, USER, "?from=2026-01-01&to=2026-01-31")
            .await
            .status,
        StatusCode::OK,
        "ровно 31 день допустимо"
    );
}

#[sqlx::test]
async fn two_sources_of_one_episode_are_one_row_and_kind_filters(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let t = airing(&app, &m, 41_050, 1).await;
    watch(&app, USER, t, "watching").await;
    checked(&app, t, 1).await;
    event(&app, t, "shikimori", "air_jp", 4, 10, "day").await;
    event(&app, t, "anilibria", "air_jp", 4, 11, "exact").await;
    event(&app, t, "anilibria", "dub_ru", 3, 12, "exact").await;
    let all = schedule(&app, USER, "").await;
    let list = items(&all.body);
    assert_eq!(
        list.len(),
        2,
        "эфир и озвучка — две строки, а не три: серия 4 принесена двумя источниками"
    );
    let air = list.iter().find(|i| i["kind"] == "air_jp").unwrap();
    assert_eq!(
        air["precision"], "exact",
        "точное время важнее «только день»"
    );
    let dub = schedule(&app, USER, "?kind=dub_ru").await;
    assert_eq!(items(&dub.body).len(), 1);
    assert_eq!(
        schedule(&app, USER, "?kind=ерунда").await.status,
        StatusCode::BAD_REQUEST
    );
}

#[sqlx::test]
async fn adult_and_hidden_titles_never_reach_the_schedule(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let ok = airing(&app, &m, 41_060, 1).await;
    let hidden = airing(&app, &m, 41_061, 1).await;
    let adult = airing(&app, &m, 41_062, 1).await;
    for t in [ok, hidden, adult] {
        watch(&app, USER, t, "watching").await;
        event(&app, t, "shikimori", "air_jp", 4, 5, "exact").await;
        checked(&app, t, 1).await;
    }
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(hidden)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(adult)
        .execute(&app.pool)
        .await
        .unwrap();
    let r = schedule(&app, USER, "").await;
    let ids: Vec<i64> = items(&r.body)
        .iter()
        .map(|i| i["title"]["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, vec![ok]);
}

#[sqlx::test]
async fn the_schedule_survives_a_dead_source_and_says_when_it_may_be_stale(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let t = airing(&app, &m, 41_070, 1).await;
    watch(&app, USER, t, "watching").await;
    event(&app, t, "shikimori", "air_jp", 4, 5, "exact").await;
    // ни разу не проверен — расписание могло не собраться
    let r = schedule(&app, USER, "").await;
    assert_eq!(r.body["approximate"], true);
    assert_eq!(
        items(&r.body).len(),
        1,
        "собранное показывается, источник не нужен"
    );
    // свежая проверка — доверяем
    checked(&app, t, 2).await;
    assert_eq!(schedule(&app, USER, "").await.body["approximate"], false);
    // проверка устарела, а источник мёртв: события на месте, экран помечен приблизительным
    checked(&app, t, 48).await;
    m.fail_next(100, 503, None);
    notify::refresh_stale(&app.pool, &app.providers)
        .await
        .unwrap();
    let r = schedule(&app, USER, "").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(items(&r.body).len(), 1);
    assert_eq!(r.body["approximate"], true);
}

/// Регрессия: воркер падал на пакете с повтором ключа (`ON CONFLICT DO UPDATE command cannot affect row a second time`) и не мог записать
/// расписание вообще. Повтор бывает, когда источник отдаёт серию дважды или две записи источника ведут в один тайтл.
#[sqlx::test]
async fn a_batch_with_a_repeated_episode_is_stored_once_instead_of_failing(pool: PgPool) {
    use anime_api::services::providers::types::{ScheduleEvent, ScheduleKind, TimePrecision};
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let title = airing(&app, &m, 52_000, 48).await;
    let at = chrono::Utc::now() + chrono::Duration::hours(72);
    let event = |episode: f64, hours: i64, precision| ScheduleEvent {
        provider: "shikimori".into(),
        external_id: "52000".into(),
        kind: ScheduleKind::AirJp,
        episode,
        at: at + chrono::Duration::hours(hours),
        precision,
    };
    let batch = [
        event(5.0, 6, TimePrecision::Day),
        event(5.0, 9, TimePrecision::Exact),
        event(5.001, 3, TimePrecision::Exact), // для таблицы (numeric(7, 2)) это та же серия
        event(6.0, 0, TimePrecision::Exact),
    ];
    let n = anime_api::services::catalog::ingest::ingest_events(&app.pool, &batch)
        .await
        .expect("пакет с повтором ключа записывается");
    assert_eq!(n, 2, "по одному событию на серию: 5 и 6");
    let rows: Vec<(f64, bool)> = sqlx::query_as(
        "select episode::float8, precision = 'exact' from catalog.schedule_events where title_id = $1 and kind = 'air_jp' and episode >= 5 order by episode",
    )
    .bind(title)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(rows, vec![(5.0, true), (6.0, true)]);
    let again = anime_api::services::catalog::ingest::ingest_events(&app.pool, &batch)
        .await
        .unwrap();
    assert_eq!(again, 0, "повторный приём ничего не меняет");
}

#[sqlx::test]
async fn the_whole_schedule_shows_everything_visible_and_keeps_my_marks(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = app(pool, &mock).await;
    let (mine, other, adult) = (
        airing(&app, &mock, 41, 2).await,
        airing(&app, &mock, 42, 3).await,
        airing(&app, &mock, 43, 4).await,
    );
    watch(&app, USER, mine, "watching").await;
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(adult)
        .execute(&app.pool)
        .await
        .unwrap();
    let ids = |body: &serde_json::Value| -> Vec<i64> {
        items(body)
            .iter()
            .map(|i| i["title"]["id"].as_i64().unwrap())
            .collect()
    };
    assert_eq!(ids(&schedule(&app, USER, "").await.body), [mine]);
    let all = schedule(&app, USER, "?scope=catalog").await.body;
    assert_eq!(ids(&all), [mine, other]);
    assert_eq!(items(&all)[0]["status"], "watching");
    assert!(items(&all)[1]["status"].is_null());
    // календарь ещё ни разу не собирали — экран должен это сказать
    assert_eq!(all["approximate"], true);
    for (hours, stale) in [(1, false), (40, true)] {
        sqlx::query("insert into catalog.sync_state(key,value,updated_at) values('shikimori:calendar','{\"done\":true}',now()-make_interval(hours=>$1))
                     on conflict(key) do update set value=excluded.value,updated_at=excluded.updated_at")
            .bind(hours)
            .execute(&app.pool)
            .await
            .unwrap();
        let all = schedule(&app, USER, "?scope=catalog").await.body;
        assert_eq!(all["approximate"], stale, "{hours}");
    }
    let bad = schedule(&app, USER, "?scope=everyone").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}
