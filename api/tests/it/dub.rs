//! Подписка на выход русской озвучки (веха M3, за флагом): API, лимит тарифа, идемпотентная рассылка, раздельность видов события,
//! тихие часы и часовой пояс, заблокированный бот, выключенная функция. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::jobs::dub;
use axum::http::{Method, StatusCode};
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 7901;

/// Приложение с включённой функцией: AniLiberty допущена (режим разработки) и флаг включён.
async fn on(pool: PgPool) -> TestApp {
    TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "shikimori,anilibria"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
            ("DUB_SUBSCRIPTIONS_ENABLED", "true"),
        ],
    )
    .await
}

/// Тайтл каталога, у которого есть озвучка (его знает AniLiberty), и пользователь, которому можно писать от имени бота «Дневник».
async fn title_with_dub(app: &TestApp, shikimori_id: i64, ext: &str) -> i64 {
    let id = app
        .seed(&Fixture::new(
            shikimori_id,
            &format!("Show {shikimori_id}"),
            &format!("Шоу {shikimori_id}"),
            "ongoing",
        ))
        .await;
    sqlx::query("insert into catalog.title_external_ids (title_id, provider, external_id, origin) values ($1, 'anilibria', $2, 'provider')")
        .bind(id)
        .bind(ext)
        .execute(&app.pool)
        .await
        .unwrap();
    id
}

async fn user(app: &TestApp, chat: Option<i64>, status: &str) -> i64 {
    let uid = app.user_id(USER).await;
    sqlx::query("insert into hub.user_bots (user_id, bot_code, chat_id, status) values ($1, 'diary', $2, $3) on conflict (user_id, bot_code) do update set chat_id = $2, status = $3")
        .bind(uid)
        .bind(chat)
        .bind(status)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update hub.users set timezone = 'UTC' where id = $1")
        .bind(uid)
        .execute(&app.pool)
        .await
        .unwrap();
    uid
}

async fn delete(app: &TestApp, title: i64) -> common::Resp {
    app.call(
        Method::DELETE,
        &format!("/v1/me/diary/dub-subscriptions/{title}"),
        Some(TOK_DIARY),
        Some(USER),
        None,
    )
    .await
}

async fn put(app: &TestApp, title: i64) -> common::Resp {
    app.call(
        Method::PUT,
        &format!("/v1/me/diary/dub-subscriptions/{title}"),
        Some(TOK_DIARY),
        Some(USER),
        None,
    )
    .await
}

/// Серия озвучки вышла `minutes_ago` минут назад (отрицательное — ещё не вышла).
async fn episode(app: &TestApp, title: i64, n: i32, minutes_ago: i64, kind: &str) -> i64 {
    sqlx::query_scalar(
        "insert into catalog.schedule_events (title_id, provider, kind, episode, at, precision)
         values ($1, 'anilibria', $2, $3, now() - make_interval(mins => $4::int), 'exact') returning id",
    )
    .bind(title)
    .bind(kind)
    .bind(n)
    .bind(minutes_ago as i32)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

async fn released(app: &TestApp) -> Vec<Value> {
    let rows: Vec<Value> = sqlx::query_scalar(
        "select payload from hub.outbox where topic = 'diary.dub_released' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    rows
}

async fn run(app: &TestApp) -> usize {
    dub::run(&app.pool, app.providers.config(), 100)
        .await
        .unwrap()
}

// ---------- флаг и доступность ----------

#[sqlx::test]
async fn the_feature_does_not_exist_while_the_flag_is_off_or_the_dub_source_is_not_allowed(
    pool: PgPool,
) {
    // флаг выключен (по умолчанию), AniLiberty допущена
    let off = TestApp::with_vars(
        pool.clone(),
        &[
            ("CATALOG_PROVIDERS", "shikimori,anilibria"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
        ],
    )
    .await;
    let t = title_with_dub(&off, 1, "10").await;
    user(&off, Some(1), "active").await;
    assert_eq!(put(&off, t).await.status, StatusCode::NOT_FOUND);
    let list = off
        .get("/v1/me/diary/dub-subscriptions", TOK_DIARY, USER)
        .await;
    assert_eq!(list.status, StatusCode::NOT_FOUND);
    let del = off
        .call(
            Method::DELETE,
            &format!("/v1/me/diary/dub-subscriptions/{t}"),
            Some(TOK_DIARY),
            Some(USER),
            None,
        )
        .await;
    assert_eq!(del.status, StatusCode::NOT_FOUND);
    let card = off
        .get(&format!("/v1/catalog/titles/{t}"), TOK_DIARY, USER)
        .await;
    assert_eq!(card.body["dub_subscription_available"], false);
    // и воркер ничего не делает, даже если подписки каким-то образом есть в базе
    sqlx::query("insert into diary.dub_subscriptions (user_id, title_id, created_at) select id, $1, now() - interval '1 hour' from hub.users limit 1")
        .bind(t)
        .execute(&off.pool)
        .await
        .unwrap();
    episode(&off, t, 1, 1, "dub_ru").await;
    assert_eq!(run(&off).await, 0);
    assert!(released(&off).await.is_empty());

    // флаг включён, но источник озвучки не допущен политикой: тоже недоступна
    let blocked = TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "shikimori,anilibria"),
            ("DUB_SUBSCRIPTIONS_ENABLED", "true"),
        ],
    )
    .await;
    assert_eq!(put(&blocked, t).await.status, StatusCode::NOT_FOUND);
    assert_eq!(run(&blocked).await, 0);
}

#[sqlx::test]
async fn subscribing_needs_a_dub_a_visible_title_and_respects_the_plan_limit(pool: PgPool) {
    let app = on(pool.clone()).await;
    let uid = user(&app, Some(77), "active").await;
    let with = title_with_dub(&app, 1, "10").await;
    let second = title_with_dub(&app, 2, "11").await;
    let plain = app
        .seed(&Fixture::new(3, "No dub", "Без озвучки", "ongoing"))
        .await;

    // нельзя подписаться на то, чего нет
    let r = put(&app, plain).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert!(
        r.body["detail"]
            .as_str()
            .unwrap()
            .contains("dub_unavailable")
    );
    assert_eq!(put(&app, 424242).await.status, StatusCode::NOT_FOUND);
    // 18+ закрыт
    let adult = app
        .seed(&Fixture::new(4, "Adult", "Взрослый", "ongoing").rating("rx"))
        .await;
    assert_eq!(put(&app, adult).await.status, StatusCode::NOT_FOUND);

    sqlx::query("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit) values ($1, 'diary.dub_subscriptions', true, 1)")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    let a = put(&app, with).await;
    assert_eq!(a.status, StatusCode::CREATED, "{:?}", a.body);
    assert_eq!(a.body["created"], true);
    assert_eq!(a.body["subscription"]["title"]["id"], with);
    // повтор идемпотентен и лимит не тратит
    let again = put(&app, with).await;
    assert_eq!(
        (again.status, again.body["created"].clone()),
        (StatusCode::OK, json!(false))
    );
    // лимит тарифа
    let over = put(&app, second).await;
    assert_eq!(
        over.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        over.body
    );
    assert_eq!(over.code(), "limit_exceeded");
    assert_eq!(
        app.count("select count(*) from diary.dub_subscriptions")
            .await,
        1
    );

    // список и остаток лимита
    let list = app
        .get("/v1/me/diary/dub-subscriptions", TOK_DIARY, USER)
        .await;
    assert_eq!(list.status, StatusCode::OK, "{:?}", list.body);
    assert_eq!(list.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        (list.body["limit"].as_i64(), list.body["remaining"].as_i64()),
        (Some(1), Some(0))
    );

    // карточка знает, что подписка возможна и уже оформлена
    let card = app
        .get(&format!("/v1/catalog/titles/{with}"), TOK_DIARY, USER)
        .await;
    assert_eq!(
        (
            card.body["dub_subscription_available"].clone(),
            card.body["dub_subscribed"].clone()
        ),
        (json!(true), json!(true))
    );
    let card = app
        .get(&format!("/v1/catalog/titles/{plain}"), TOK_DIARY, USER)
        .await;
    assert_eq!(
        (
            card.body["dub_subscription_available"].clone(),
            card.body["dub_subscribed"].clone()
        ),
        (json!(false), json!(false))
    );

    // отписка освобождает место и идемпотентна
    assert_eq!(delete(&app, with).await.status, StatusCode::NO_CONTENT);
    assert_eq!(delete(&app, with).await.status, StatusCode::NO_CONTENT);
    assert_eq!(
        put(&app, second).await.status,
        StatusCode::CREATED,
        "место освободилось"
    );
}

// ---------- рассылка ----------

#[sqlx::test]
async fn a_released_episode_is_announced_exactly_once_and_dub_stays_apart_from_the_japanese_release(
    pool: PgPool,
) {
    let app = on(pool.clone()).await;
    let uid = user(&app, Some(5550), "active").await;
    let t = title_with_dub(&app, 1, "10").await;
    assert_eq!(put(&app, t).await.status, StatusCode::CREATED);
    // подписка оформлена «только что»: серии, вышедшие раньше, не приходят
    sqlx::query("update diary.dub_subscriptions set created_at = now() - interval '2 hours'")
        .execute(&pool)
        .await
        .unwrap();
    episode(&app, t, 3, 10, "dub_ru").await;
    // японский эфир той же серии и будущая серия озвучки не считаются
    episode(&app, t, 3, 5, "air_jp").await;
    episode(&app, t, 4, -120, "dub_ru").await;
    // слишком старая серия (старше трёх суток) не рассылается
    episode(&app, t, 1, 60 * 24 * 4, "dub_ru").await;

    assert!(run(&app).await >= 1);
    let ev = released(&app).await;
    assert_eq!(ev.len(), 1, "{ev:?}");
    let e = &ev[0];
    assert_eq!(e["topic"], "diary.dub_released");
    assert_eq!(e["user_id"], uid);
    assert_eq!(e["data"]["title_id"], t);
    assert_eq!(e["data"]["episode"], 3.0);
    assert_eq!(e["data"]["kind"], "dub_ru");
    assert_eq!(e["data"]["chat_id"], 5550);
    assert_eq!(e["data"]["name"], "Шоу 1");
    let text = e.to_string().to_lowercase();
    assert!(
        !text.contains("torrent") && !text.contains("stream") && !text.contains("http"),
        "ни потоковых ссылок, ни торрентов: {text}"
    );

    // повторные прогоны (в том числе двух воркеров сразу) второго уведомления не дают
    let (a, b) = tokio::join!(
        dub::run(&app.pool, app.providers.config(), 100),
        dub::run(&app.pool, app.providers.config(), 100)
    );
    a.unwrap();
    b.unwrap();
    run(&app).await;
    assert_eq!(released(&app).await.len(), 1);
    assert_eq!(
        app.count("select count(*) from diary.dub_notifications where state = 'sent'")
            .await,
        1
    );

    // серия, которая «вышла» позже: придёт при следующем прогоне, предыдущая не повторяется
    sqlx::query(
        "update catalog.schedule_events set at = now() - interval '1 minute' where episode = 4",
    )
    .execute(&pool)
    .await
    .unwrap();
    run(&app).await;
    let ev = released(&app).await;
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1]["data"]["episode"], 4.0);
}

#[sqlx::test]
async fn quiet_hours_postpone_the_notification_in_the_users_own_time_zone(pool: PgPool) {
    let app = on(pool.clone()).await;
    let uid = user(&app, Some(5551), "active").await;
    let t = title_with_dub(&app, 1, "10").await;
    put(&app, t).await;
    sqlx::query("update diary.dub_subscriptions set created_at = now() - interval '2 hours'")
        .execute(&pool)
        .await
        .unwrap();
    // у пользователя Токио (UTC+9): тихие часы заданы по его местному времени и охватывают «сейчас»
    sqlx::query("update hub.users set timezone = 'Asia/Tokyo' where id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into hub.user_settings (user_id, quiet_from, quiet_to) values ($1,
            ((now() at time zone 'Asia/Tokyo') - interval '1 hour')::time, ((now() at time zone 'Asia/Tokyo') + interval '1 hour')::time)
         on conflict (user_id) do update set quiet_from = excluded.quiet_from, quiet_to = excluded.quiet_to",
    )
    .bind(uid)
    .execute(&pool)
    .await
    .unwrap();
    episode(&app, t, 7, 1, "dub_ru").await;
    run(&app).await;
    assert!(released(&app).await.is_empty(), "в тихие часы не пишем");
    let (state, wait_min): (String, f64) = sqlx::query_as(
        "select state, (extract(epoch from deliver_after - now()) / 60)::float8 from diary.dub_notifications",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(state, "pending", "перенесено, а не потеряно");
    assert!(
        (50.0..=70.0).contains(&wait_min),
        "до конца тихих часов около часа: {wait_min}"
    );
    // тихие часы кончились: уведомление уходит, и ровно одно
    sqlx::query("update diary.dub_notifications set deliver_after = now() - interval '1 minute'")
        .execute(&pool)
        .await
        .unwrap();
    run(&app).await;
    run(&app).await;
    assert_eq!(released(&app).await.len(), 1);

    // тихие часы, которые «сейчас» не охватывают: уходит сразу
    sqlx::query("update hub.user_settings set quiet_from = ((now() at time zone 'Asia/Tokyo') + interval '3 hours')::time, quiet_to = ((now() at time zone 'Asia/Tokyo') + interval '5 hours')::time")
        .execute(&pool)
        .await
        .unwrap();
    episode(&app, t, 8, 1, "dub_ru").await;
    run(&app).await;
    assert_eq!(released(&app).await.len(), 2);
}

#[sqlx::test]
async fn blocked_bots_disabled_notifications_and_unreachable_users_are_skipped_not_notified(
    pool: PgPool,
) {
    let app = on(pool.clone()).await;
    let uid = user(&app, Some(5552), "active").await;
    let t = title_with_dub(&app, 1, "10").await;
    put(&app, t).await;
    sqlx::query("update diary.dub_subscriptions set created_at = now() - interval '2 hours'")
        .execute(&pool)
        .await
        .unwrap();

    // 1. бот заблокирован
    sqlx::query("update hub.user_bots set status = 'blocked' where user_id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    episode(&app, t, 1, 5, "dub_ru").await;
    run(&app).await;
    // 2. бот активен, но уведомления выключены в настройках хаба
    sqlx::query("update hub.user_bots set status = 'active' where user_id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("insert into hub.user_settings (user_id, notifications_enabled) values ($1, false) on conflict (user_id) do update set notifications_enabled = false")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    episode(&app, t, 2, 5, "dub_ru").await;
    run(&app).await;
    // 3. пользователь не писал боту (чата нет)
    sqlx::query("update hub.user_settings set notifications_enabled = true where user_id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("update hub.user_bots set chat_id = null where user_id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    episode(&app, t, 3, 5, "dub_ru").await;
    run(&app).await;
    assert!(released(&app).await.is_empty());
    let reasons: Vec<(i32, String)> = sqlx::query_as(
        "select e.episode::int, n.skip_reason from diary.dub_notifications n join catalog.schedule_events e on e.id = n.schedule_event_id where n.state = 'skipped' order by 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        reasons,
        vec![
            (1, "bot_unavailable".to_string()),
            (2, "notifications_disabled".to_string()),
            (3, "bot_unavailable".to_string()),
        ]
    );

    // бот заблокирован уже после постановки в очередь (в тихие часы): перед отправкой статус проверяется ещё раз
    sqlx::query("update hub.user_bots set chat_id = 5552 where user_id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    episode(&app, t, 4, 5, "dub_ru").await;
    dub::enqueue(&pool, 100).await.unwrap();
    sqlx::query("update hub.user_bots set status = 'blocked' where user_id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    dub::emit_due(&pool, 100).await.unwrap();
    assert!(released(&app).await.is_empty(), "заблокировавшему не шлём");
}

#[sqlx::test]
async fn deleting_the_user_removes_subscriptions_and_the_journal(pool: PgPool) {
    let app = on(pool.clone()).await;
    let uid = user(&app, Some(5553), "active").await;
    let t = title_with_dub(&app, 1, "10").await;
    put(&app, t).await;
    sqlx::query("update diary.dub_subscriptions set created_at = now() - interval '2 hours'")
        .execute(&pool)
        .await
        .unwrap();
    episode(&app, t, 1, 5, "dub_ru").await;
    run(&app).await;
    assert_eq!(
        app.count("select count(*) from diary.dub_notifications")
            .await,
        1
    );
    // каталог защищён от удаления тайтла с подписками (RESTRICT), пользователь удаляется каскадом
    assert!(
        sqlx::query("delete from catalog.titles where id = $1")
            .bind(t)
            .execute(&pool)
            .await
            .is_err()
    );
    sqlx::query("delete from hub.users where id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        app.count("select count(*) from diary.dub_subscriptions")
            .await,
        0
    );
    assert_eq!(
        app.count("select count(*) from diary.dub_notifications")
            .await,
        0
    );
}

// ---------- человеку русская озвучка не нужна (`docs/i18n-design.md`) ----------

async fn patch(app: &TestApp, body: Value) -> Value {
    let r = app
        .call(
            Method::PATCH,
            "/v1/me",
            Some(TOK_DIARY),
            Some(USER),
            Some(body),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

/// Всё, где человек может встретить озвучку, одной строкой: расписание, карточка (подписка и ссылка), подписки, источники, тариф, уведомления.
async fn traces(app: &TestApp, title: i64) -> [bool; 7] {
    let get = async |path: &str| app.get(path, TOK_DIARY, USER).await;
    let week = get("/v1/me/schedule?scope=catalog").await.body.to_string();
    assert!(week.contains("air_jp"), "эфир виден всегда: {week}");
    let card = get(&format!("/v1/catalog/titles/{title}")).await.body;
    let list = get("/v1/me/diary/dub-subscriptions").await.status;
    let sources = get("/v1/catalog/sources").await.body.to_string();
    let plan = get("/v1/me/entitlements").await.body.to_string();
    let notify = get(&format!("/v1/me/notify/titles/{title}")).await.body;
    [
        week.contains("dub_ru"),
        card["dub_subscription_available"] == true,
        card.to_string().contains("anilibria.test"),
        list == StatusCode::OK,
        sources.contains("anilibria"),
        plan.contains("diary.dub_subscriptions"),
        notify["dub_available"] == true,
    ]
}

#[sqlx::test]
async fn without_russian_dubs_they_are_offered_nowhere_and_come_back_with_the_choice(pool: PgPool) {
    let app = on(pool).await;
    let title = title_with_dub(&app, 31, "310").await;
    sqlx::query("update catalog.title_external_ids set url = 'https://anilibria.test/x' where title_id = $1 and provider = 'anilibria'")
        .bind(title)
        .execute(&app.pool)
        .await
        .unwrap();
    user(&app, Some(31), "active").await;
    assert_eq!(put(&app, title).await.status, StatusCode::CREATED);
    sqlx::query("update diary.dub_subscriptions set created_at = now() - interval '1 day'")
        .execute(&app.pool)
        .await
        .unwrap();
    episode(&app, title, 1, 30, "dub_ru").await;
    episode(&app, title, 1, 40, "air_jp").await;

    // русский язык, выбора нет
    assert_eq!(traces(&app, title).await, [true; 7]);
    // язык другой — озвучка пропадает сама; явный выбор важнее языка в обе стороны
    let me = patch(&app, json!({"language": "en"})).await;
    assert_eq!(
        (&me["dubs"], &me["ru_dubs"]),
        (&json!("auto"), &json!(false))
    );
    assert_eq!(traces(&app, title).await, [false; 7]);
    assert_eq!(run(&app).await, 0);
    assert!(released(&app).await.is_empty(), "подписка есть, но не шлём");
    assert_eq!(put(&app, title).await.status, StatusCode::NOT_FOUND);
    let me = patch(&app, json!({"dubs": "ru"})).await;
    assert_eq!((&me["dubs"], &me["ru_dubs"]), (&json!("ru"), &json!(true)));
    assert_eq!(traces(&app, title).await, [true; 7]);
    let me = patch(&app, json!({"language": "ru", "dubs": "none"})).await;
    assert_eq!(me["ru_dubs"], false);
    assert_eq!(traces(&app, title).await, [false; 7]);
    // вернули «как язык»: прежняя подписка на месте и снова работает
    patch(&app, json!({"dubs": "auto"})).await;
    assert_eq!(traces(&app, title).await, [true; 7]);
    run(&app).await;
    assert_eq!(released(&app).await.len(), 1);
}
