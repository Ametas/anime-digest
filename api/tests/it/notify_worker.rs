//! Уведомления о выходе серий, часть воркера: суточный сбор пакетами, дедуп, самовосстановление, постановка в очередь по тарифу, отправка,
//! жизненный цикл подписки и напоминание. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::jobs::notify;
use common::{TestApp, shiki::Fixture, shiki::MockShiki};
use serde_json::Value;
use sqlx::PgPool;
use std::time::Duration;

const USER: i64 = 8201;
const DAY: Duration = Duration::from_secs(86_400);

fn at(minutes: i64) -> String {
    (chrono::Utc::now() + chrono::Duration::minutes(minutes)).to_rfc3339()
}

async fn app(pool: PgPool, mock: &MockShiki) -> TestApp {
    TestApp::with_shiki(pool, mock).await
}

/// Тайтл-онгоинг: 3 серии вышли, четвёртая — через `minutes`.
async fn airing(app: &TestApp, mock: &MockShiki, id: i64, minutes: i64) -> i64 {
    let f = Fixture::new(id, &format!("Show {id}"), &format!("Шоу {id}"), "ongoing")
        .episodes(12, 3)
        .next_episode(&at(minutes));
    mock.add(f.clone());
    app.seed(&f).await
}

async fn user(app: &TestApp, telegram: i64) -> i64 {
    let uid = app.user_id(telegram).await;
    sqlx::query("insert into hub.user_bots (user_id, bot_code, chat_id, status) values ($1, 'diary', $2, 'active') on conflict (user_id, bot_code) do update set status = 'active', chat_id = $2")
        .bind(uid)
        .bind(telegram)
        .execute(&app.pool)
        .await
        .unwrap();
    uid
}

async fn subscribe(app: &TestApp, uid: i64, title: i64) {
    sqlx::query("insert into notify.subscriptions (user_id, title_id, created_at) values ($1, $2, now() - interval '1 day') on conflict do nothing")
        .bind(uid)
        .bind(title)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn event(app: &TestApp, title: i64, provider: &str, episode: i32, minutes: i64) -> i64 {
    sqlx::query_scalar(
        "insert into catalog.schedule_events (title_id, provider, kind, episode, at, precision)
         values ($1, $2, 'air_jp', $3, now() + make_interval(mins => $4::int), 'exact')
         on conflict (title_id, provider, kind, episode) do update set at = excluded.at returning id",
    )
    .bind(title)
    .bind(provider)
    .bind(episode)
    .bind(minutes as i32)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

async fn enqueue_and_send(app: &TestApp) -> (usize, usize) {
    let q = notify::enqueue(&app.pool, 100).await.unwrap();
    let s = notify::emit_due(&app.pool, app.providers.config(), 100)
        .await
        .unwrap();
    (q, s)
}

async fn last_payload(app: &TestApp, topic: &str) -> Value {
    let envelope: Value = sqlx::query_scalar(
        "select payload from hub.outbox where topic = $1 order by id desc limit 1",
    )
    .bind(topic)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    envelope["data"].clone() // конверт события: данные лежат в `data`
}

#[sqlx::test]
async fn the_daily_sync_takes_subscribed_titles_by_fifty_and_never_duplicates_events(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let uid = user(&app, USER).await;
    for i in 0..60 {
        let t = airing(&app, &m, 20_000 + i, 120).await;
        subscribe(&app, uid, t).await;
    }
    // подписки на завершённый тайтл и без подписки в суточную выборку не попадают
    let done = Fixture::new(30_000, "Done", "Готово", "released").episodes(12, 12);
    m.add(done.clone());
    let done_id = app.seed(&done).await;
    subscribe(&app, uid, done_id).await;
    app.seed(&Fixture::new(30_001, "Nobody", "Никто", "ongoing"))
        .await;
    m.clear_requests();
    let n = notify::sync_daily(&app.pool, &app.providers, DAY)
        .await
        .unwrap();
    assert_eq!(n, 60, "обновлены только активные подписки на идущие тайтлы");
    assert_eq!(
        m.count("/api/graphql"),
        2,
        "60 тайтлов — два пакета (50 + 10)"
    );
    let events = || {
        app.count("select count(*) from catalog.schedule_events where kind = 'air_jp' and provider = 'shikimori' and episode = 4")
    };
    assert_eq!(events().await, 60);
    // повтор в тот же день ничего не запрашивает; принудительный повтор не плодит записи
    m.clear_requests();
    assert_eq!(
        notify::sync_daily(&app.pool, &app.providers, DAY)
            .await
            .unwrap(),
        0
    );
    assert_eq!(m.count("/api/graphql"), 0, "раз в сутки");
    let ids: Vec<i64> = sqlx::query_scalar(
        "select distinct title_id from notify.subscriptions where state = 'active'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    notify::refresh_titles(&app.pool, &app.providers, &ids)
        .await
        .unwrap();
    assert_eq!(events().await, 60, "дедуп по (тайтл, источник, вид, серия)");
}

#[sqlx::test]
async fn free_gets_fifteen_minutes_and_pro_the_chosen_time_with_one_row_per_episode(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let free = user(&app, USER).await;
    let pro_tg = USER + 1;
    let pro = user(&app, pro_tg).await;
    assert_eq!(
        app.grant_pro(pro_tg, 30).await.status,
        axum::http::StatusCode::OK
    );
    sqlx::query("insert into notify.settings (user_id, lead_minutes) values ($1, 60)")
        .bind(pro)
        .execute(&app.pool)
        .await
        .unwrap();
    let t = airing(&app, &m, 21_000, 40).await;
    subscribe(&app, free, t).await;
    subscribe(&app, pro, t).await;
    event(&app, t, "shikimori", 4, 40).await;
    // тот же эпизод принёс второй источник: уведомление всё равно одно на подписку
    event(&app, t, "anilist", 4, 41).await;
    let (queued, sent) = enqueue_and_send(&app).await;
    assert_eq!(
        (queued, sent),
        (1, 1),
        "через 40 минут: Pro (за 60) получает, Free (за 15) ещё нет"
    );
    let p = last_payload(&app, "diary.notify_release").await;
    assert_eq!(p["phase"], "before", "{p}");
    assert!(
        (39..=40).contains(&p["minutes_before"].as_i64().unwrap()),
        "{p}"
    );
    assert_eq!(
        (p["lead_minutes"].as_i64(), p["chat_id"].as_i64()),
        (Some(60), Some(pro_tg))
    );
    // повторный прогон ничего не добавляет
    assert_eq!(enqueue_and_send(&app).await, (0, 0));
    // выход через 14 минут: подошло время и Free (15)
    event(&app, t, "shikimori", 4, 14).await;
    let (queued, sent) = enqueue_and_send(&app).await;
    assert_eq!((queued, sent), (1, 1), "Free получает за 15 минут");
    assert_eq!(app.events("diary.notify_release").await, 2);
    assert_eq!(
        app.count("select count(*) from notify.deliveries where lead_minutes = 15")
            .await,
        1
    );
}

#[sqlx::test]
async fn the_exact_time_text_changes_to_released_and_a_moved_schedule_is_respected(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let pro_tg = USER + 2;
    let pro = user(&app, pro_tg).await;
    app.grant_pro(pro_tg, 30).await;
    sqlx::query("insert into notify.settings (user_id, lead_minutes) values ($1, 0)")
        .bind(pro)
        .execute(&app.pool)
        .await
        .unwrap();
    let t = airing(&app, &m, 22_000, 5).await;
    subscribe(&app, pro, t).await;
    let ev = event(&app, t, "shikimori", 4, 5).await;
    // «в момент выхода»: за 5 минут рано
    assert_eq!(enqueue_and_send(&app).await, (0, 0));
    // серию сдвинули на два часа позже: поставлено не будет
    sqlx::query("update catalog.schedule_events set at = now() + interval '2 hours' where id = $1")
        .bind(ev)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(enqueue_and_send(&app).await, (0, 0));
    // серия вышла минуту назад: уведомление «уже вышла»
    sqlx::query(
        "update catalog.schedule_events set at = now() - interval '1 minute' where id = $1",
    )
    .bind(ev)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(enqueue_and_send(&app).await, (1, 1));
    let p = last_payload(&app, "diary.notify_release").await;
    assert_eq!(
        (p["phase"].as_str(), p["minutes_before"].as_i64()),
        (Some("released"), Some(0)),
        "{p}"
    );
}

#[sqlx::test]
async fn silent_cases_are_skipped_with_a_reason_and_old_episodes_are_not_sent(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let a = user(&app, USER).await;
    let b = user(&app, USER + 1).await;
    let c = user(&app, USER + 2).await;
    sqlx::query("update hub.user_bots set status = 'blocked' where user_id = $1")
        .bind(a)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update hub.user_settings set notifications_enabled = false where user_id = $1")
        .bind(b)
        .execute(&app.pool)
        .await
        .unwrap();
    let t = airing(&app, &m, 23_000, 10).await;
    for u in [a, b, c] {
        subscribe(&app, u, t).await;
    }
    event(&app, t, "shikimori", 4, 10).await;
    let (queued, sent) = enqueue_and_send(&app).await;
    assert_eq!((queued, sent), (3, 3));
    assert_eq!(app.events("diary.notify_release").await, 1, "ушло одному");
    let reasons: Vec<String> = sqlx::query_scalar(
        "select skip_reason from notify.deliveries where state = 'skipped' order by skip_reason",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(reasons, ["bot_unavailable", "notifications_disabled"]);
    // серия вышла давно (воркер стоял): не рассылается; вышедшая до подписки — тоже
    let old = airing(&app, &m, 23_001, 10).await;
    subscribe(&app, c, old).await;
    event(&app, old, "shikimori", 4, -4 * 60).await;
    let late = airing(&app, &m, 23_002, 10).await;
    sqlx::query("insert into notify.subscriptions (user_id, title_id) values ($1, $2)")
        .bind(c)
        .bind(late)
        .execute(&app.pool)
        .await
        .unwrap();
    event(&app, late, "shikimori", 4, -30).await;
    sqlx::query("update notify.subscriptions set created_at = now() where title_id = $1")
        .bind(late)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(enqueue_and_send(&app).await, (0, 0));
}

#[sqlx::test]
async fn the_queue_and_delivery_work_from_local_data_when_the_source_is_dead(pool: PgPool) {
    // регрессия: уведомления не зависят от того, ответит ли источник именно сейчас
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let u = user(&app, USER).await;
    let t = airing(&app, &m, 24_000, 10).await;
    subscribe(&app, u, t).await;
    event(&app, t, "shikimori", 4, 10).await;
    m.fail_next(1000, 500, None);
    m.clear_requests();
    let n = notify::run(&app.pool, &app.providers, true, 100, DAY)
        .await
        .unwrap();
    assert!(
        n >= 2,
        "поставлено и отправлено несмотря на отказ источника: {n}"
    );
    assert_eq!(app.events("diary.notify_release").await, 1);
}

#[sqlx::test]
async fn new_subscriptions_and_near_releases_are_refreshed_but_not_over_and_over(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let u = user(&app, USER).await;
    let t = airing(&app, &m, 25_000, 30).await;
    subscribe(&app, u, t).await;
    m.clear_requests();
    // новая подписка: тайтл ещё не проверялся → один запрос
    assert_eq!(
        notify::refresh_stale(&app.pool, &app.providers)
            .await
            .unwrap(),
        1
    );
    assert_eq!(m.count("/api/graphql"), 1);
    assert_eq!(
        notify::refresh_stale(&app.pool, &app.providers)
            .await
            .unwrap(),
        0,
        "уже проверен"
    );
    assert_eq!(
        app.count(
            "select count(*) from catalog.schedule_events where episode = 4 and kind = 'air_jp'"
        )
        .await,
        1,
        "событие выхода записано из пакетного запроса"
    );
    // данные устарели, выход близко (сдвиги расписания): проверяем ещё раз перед отправкой
    sqlx::query("update notify.title_checks set checked_at = now() - interval '50 minutes'")
        .execute(&app.pool)
        .await
        .unwrap();
    m.clear_requests();
    assert_eq!(
        notify::refresh_stale(&app.pool, &app.providers)
            .await
            .unwrap(),
        1
    );
    assert_eq!(m.count("/api/graphql"), 1);
    // выход далеко (больше 75 минут): устаревшие данные ждут суточного сбора
    sqlx::query("update catalog.schedule_events set at = now() + interval '5 hours'")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update notify.title_checks set checked_at = now() - interval '50 minutes'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        notify::refresh_stale(&app.pool, &app.providers)
            .await
            .unwrap(),
        0
    );
}

/// Подписка с отправленным последним уведомлением на завершившийся тайтл. Возвращает (подписка, уведомление, пользователь, тайтл).
async fn finished_title(app: &TestApp, m: &MockShiki, id: i64, tg: i64) -> (i64, i64, i64, i64) {
    let uid = user(app, tg).await;
    let t = airing(app, m, id, 10).await;
    subscribe(app, uid, t).await;
    sqlx::query("delete from catalog.schedule_events where title_id = $1")
        .bind(t)
        .execute(&app.pool)
        .await
        .unwrap();
    let ev = event(app, t, "shikimori", 12, -60).await;
    let sub: i64 = sqlx::query_scalar(
        "select id from notify.subscriptions where user_id = $1 and title_id = $2",
    )
    .bind(uid)
    .bind(t)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let d: i64 = sqlx::query_scalar(
        "insert into notify.deliveries (subscription_id, schedule_event_id, episode, lead_minutes, state, sent_at)
         values ($1, $2, 12, 15, 'sent', now() - interval '75 minutes') returning id",
    )
    .bind(sub)
    .bind(ev)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "update catalog.titles set release_status = 'released', episodes_aired = 12 where id = $1",
    )
    .bind(t)
    .execute(&app.pool)
    .await
    .unwrap();
    (sub, d, uid, t)
}

async fn sub_state(app: &TestApp, sub: i64) -> String {
    sqlx::query_scalar("select state from notify.subscriptions where id = $1")
        .bind(sub)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_finished_title_leaves_the_daily_run_and_an_unreacted_person_is_reminded_once(
    pool: PgPool,
) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let (sub, delivery, uid, _t) = finished_title(&app, &m, 26_000, USER).await;
    assert_eq!(notify::lifecycle(&app.pool).await.unwrap(), 1);
    assert_eq!(
        sub_state(&app, sub).await,
        "finishing",
        "последнее уведомление без реакции — помним об этом"
    );
    let hours: f64 = sqlx::query_scalar("select extract(epoch from remind_at - now())::float8 / 3600 from notify.subscriptions where id = $1")
        .bind(sub)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(
        (22.0..=24.0).contains(&hours),
        "напоминание через сутки после уведомления: {hours}"
    );
    // из суточной выборки ушла
    m.clear_requests();
    assert_eq!(
        notify::sync_daily(&app.pool, &app.providers, Duration::from_secs(0))
            .await
            .unwrap(),
        0
    );
    assert_eq!(m.count("/api/graphql"), 0);
    // сутки не прошли — напоминания нет
    assert_eq!(notify::lifecycle(&app.pool).await.unwrap(), 0);
    assert_eq!(app.events("diary.notify_reminder").await, 0);
    sqlx::query(
        "update notify.subscriptions set remind_at = now() - interval '1 minute' where id = $1",
    )
    .bind(sub)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(notify::lifecycle(&app.pool).await.unwrap(), 1);
    assert_eq!(app.events("diary.notify_reminder").await, 1);
    let p = last_payload(&app, "diary.notify_reminder").await;
    assert_eq!(
        (p["delivery_id"].as_i64(), p["episode"].as_f64()),
        (Some(delivery), Some(12.0)),
        "{p}"
    );
    assert_eq!(sub_state(&app, sub).await, "done");
    // один раз
    assert_eq!(notify::lifecycle(&app.pool).await.unwrap(), 0);
    assert_eq!(app.events("diary.notify_reminder").await, 1);
    let _ = uid;
}

#[sqlx::test]
async fn a_reaction_cancels_the_reminder_by_button_or_by_diary_progress(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    // нажал «Перейти в дневник» до завершения
    let (s1, d1, _, _) = finished_title(&app, &m, 27_000, USER).await;
    sqlx::query("update notify.deliveries set acked_at = now(), ack_kind = 'open' where id = $1")
        .bind(d1)
        .execute(&app.pool)
        .await
        .unwrap();
    // отметил последнюю серию в дневнике
    let (s2, _, u2, t2) = finished_title(&app, &m, 27_001, USER + 1).await;
    sqlx::query("insert into diary.entries (user_id, title_id, status, progress) values ($1, $2, 'watching', 12)")
        .bind(u2)
        .bind(t2)
        .execute(&app.pool)
        .await
        .unwrap();
    // отметил не последнюю серию: реакции на это уведомление нет
    let (s3, _, u3, t3) = finished_title(&app, &m, 27_002, USER + 2).await;
    sqlx::query("insert into diary.entries (user_id, title_id, status, progress) values ($1, $2, 'watching', 5)")
        .bind(u3)
        .bind(t3)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(notify::lifecycle(&app.pool).await.unwrap(), 3);
    assert_eq!(sub_state(&app, s1).await, "done");
    assert_eq!(sub_state(&app, s2).await, "done");
    assert_eq!(sub_state(&app, s3).await, "finishing");
    // реакция после завершения, до напоминания
    sqlx::query("update diary.entries set progress = 12, status = 'completed' where user_id = $1")
        .bind(u3)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query(
        "update notify.subscriptions set remind_at = now() - interval '1 minute' where id = $1",
    )
    .bind(s3)
    .execute(&app.pool)
    .await
    .unwrap();
    notify::lifecycle(&app.pool).await.unwrap();
    assert_eq!(
        app.events("diary.notify_reminder").await,
        0,
        "прогресс в дневнике — реакция"
    );
    assert_eq!(sub_state(&app, s3).await, "done");
}

#[sqlx::test]
async fn finishing_waits_for_the_last_notification_and_frees_the_plan_slot(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let u = user(&app, USER).await;
    let t = airing(&app, &m, 28_000, 10).await;
    app.call(
        axum::http::Method::PUT,
        &format!("/v1/me/notify/titles/{t}"),
        Some(common::TOK_DIARY),
        Some(USER),
        Some(serde_json::json!({})),
    )
    .await;
    let used = || async {
        let r = app
            .call(
                axum::http::Method::GET,
                "/v1/me/notify/subscriptions",
                Some(common::TOK_DIARY),
                Some(USER),
                None,
            )
            .await;
        r.body["used"].as_i64()
    };
    assert_eq!(used().await, Some(1));
    // финальная серия через 10 минут: тайтл уже «завершён» по данным, но уведомление ещё не ушло — подписка активна
    sqlx::query("delete from catalog.schedule_events where title_id = $1")
        .bind(t)
        .execute(&app.pool)
        .await
        .unwrap();
    event(&app, t, "shikimori", 12, 10).await;
    sqlx::query("update catalog.titles set release_status = 'released' where id = $1")
        .bind(t)
        .execute(&app.pool)
        .await
        .unwrap();
    notify::enqueue(&app.pool, 100).await.unwrap();
    assert_eq!(
        notify::lifecycle(&app.pool).await.unwrap(),
        0,
        "есть ожидающее уведомление"
    );
    notify::emit_due(&app.pool, app.providers.config(), 100)
        .await
        .unwrap();
    assert_eq!(app.events("diary.notify_release").await, 1);
    let p = last_payload(&app, "diary.notify_release").await;
    assert_eq!(p["is_final"].as_bool(), Some(true), "{p}");
    assert_eq!(notify::lifecycle(&app.pool).await.unwrap(), 1);
    assert_eq!(used().await, Some(0), "место в лимите вернулось");
    let _ = u;
}

#[sqlx::test]
async fn episodes_of_one_title_that_come_due_together_go_in_one_message(pool: PgPool) {
    let m = MockShiki::start().await;
    let app = app(pool, &m).await;
    let uid = user(&app, USER).await;
    let (batch, lone) = (
        airing(&app, &m, 21_100, 10).await,
        airing(&app, &m, 21_101, 10).await,
    );
    subscribe(&app, uid, batch).await;
    subscribe(&app, uid, lone).await;
    // `airing` уже ставит четвёртую серию через 10 минут; у первого тайтла выходит ещё и пятая, у второго больше ничего
    event(&app, batch, "shikimori", 5, 10).await;
    let (queued, sent) = enqueue_and_send(&app).await;
    assert_eq!(
        (queued, sent),
        (3, 3),
        "три уведомления поставлены и обработаны"
    );
    assert_eq!(
        app.events("diary.notify_release").await,
        2,
        "но сообщений два: серии одного тайтла склеены, другой тайтл отдельно"
    );
    let payloads: Vec<Value> = sqlx::query_scalar(
        "select payload->'data' from hub.outbox where topic = 'diary.notify_release' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let glued = payloads
        .iter()
        .find(|p| p["title_id"] == batch)
        .expect("сообщение о склеенных сериях");
    assert_eq!(glued["episodes"], serde_json::json!([4.0, 5.0]), "{glued}");
    assert_eq!(
        glued["episode"], 5.0,
        "кнопки и жизненный цикл ссылаются на последнюю серию"
    );
    assert_eq!(
        glued["delivery_ids"].as_array().unwrap().len(),
        2,
        "{glued}"
    );
    let single = payloads.iter().find(|p| p["title_id"] == lone).unwrap();
    assert_eq!(single["episodes"], serde_json::json!([4.0]), "{single}");
    // все три доставки закрыты как отправленные: повтор ничего не шлёт
    assert_eq!(
        app.count("select count(*) from notify.deliveries where state = 'sent'")
            .await,
        3
    );
    assert_eq!(enqueue_and_send(&app).await, (0, 0));
}
