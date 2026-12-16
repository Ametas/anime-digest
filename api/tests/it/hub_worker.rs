//! Интеграционные тесты воркера и outbox: публикация в Redis Streams, at-least-once, SKIP LOCKED, истечение, очистка.
//! Запуск: `make test-db` (нужны Postgres и Redis).

use crate::common;

use std::collections::HashSet;

use anime_api::{
    jobs::{cleanup, deletion, expire, outbox},
    services::events,
};
use axum::http::StatusCode;
use common::*;
use redis::{AsyncCommands, streams::StreamRangeReply};
use serde_json::json;
use sqlx::PgPool;

struct Entry {
    event_id: String,
    topic: String,
    v: String,
    ts: String,
    user_id: String,
    data: String,
}

async fn stream(app: &TestApp, name: &str) -> Vec<Entry> {
    let mut conn = app.redis.clone();
    let reply: StreamRangeReply = conn.xrange_all(name).await.unwrap_or_default();
    reply
        .ids
        .iter()
        .map(|id| Entry {
            event_id: id.get("event_id").unwrap(),
            topic: id.get("topic").unwrap(),
            v: id.get("v").unwrap(),
            ts: id.get("ts").unwrap(),
            user_id: id.get("user_id").unwrap(),
            data: id.get("data").unwrap(),
        })
        .collect()
}

async fn publish_all(app: &TestApp, batch: i64) -> usize {
    let mut redis = app.redis.clone();
    let mut total = 0;
    loop {
        let n = outbox::publish_batch(&app.pool, &mut redis, &app.stream_prefix, batch, 100_000)
            .await
            .unwrap();
        total += n;
        if n == 0 {
            return total;
        }
    }
}

#[sqlx::test]
async fn publisher_delivers_every_event_to_domain_streams(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 11001;
    let uid = app.user_id(user).await; // user.created
    assert_eq!(app.grant_pro(user, 30).await.status, StatusCode::OK); // subscription.activated
    sqlx::query("insert into hub.outbox (topic, payload) values ('diary.note_added', '{}')")
        .execute(&app.pool)
        .await
        .unwrap(); // чужой домен, без своего id

    assert_eq!(publish_all(&app, 100).await, 3);
    assert_eq!(
        app.count("select count(*) from hub.outbox where published_at is null")
            .await,
        0
    );
    assert_eq!(
        publish_all(&app, 100).await,
        0,
        "повторный прогон ничего не публикует"
    );

    let hub = stream(&app, &format!("{}.hub", app.stream_prefix)).await;
    assert_eq!(hub.len(), 1);
    let e = &hub[0];
    assert_eq!(
        (e.topic.as_str(), e.v.as_str(), e.user_id.as_str()),
        ("user.created", "1", uid.to_string().as_str())
    );
    assert!(
        e.ts.ends_with('Z') && uuid::Uuid::parse_str(&e.event_id).is_ok(),
        "{} {}",
        e.ts,
        e.event_id
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&e.data).unwrap()["provider"],
        "telegram"
    );
    // event_id в стриме = id в конверте outbox
    let stored: String =
        sqlx::query_scalar("select payload->>'id' from hub.outbox where topic = 'user.created'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(e.event_id, stored);

    let billing = stream(&app, &format!("{}.billing", app.stream_prefix)).await;
    assert_eq!(
        billing.iter().map(|e| e.topic.as_str()).collect::<Vec<_>>(),
        ["subscription.activated"]
    );
    let data: serde_json::Value = serde_json::from_str(&billing[0].data).unwrap();
    assert_eq!(
        (data["plan"].as_str(), data["source"].as_str()),
        (Some("pro"), Some("grant"))
    );

    let other = stream(&app, &format!("{}.diary", app.stream_prefix)).await;
    assert!(
        other[0].event_id.starts_with("outbox-"),
        "событие без id получает детерминированный: {}",
        other[0].event_id
    );
}

#[sqlx::test]
async fn redelivery_is_at_least_once_and_duplicates_share_the_event_id(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for u in 11101..11104 {
        app.user_id(u).await;
    }
    assert_eq!(publish_all(&app, 100).await, 3);

    // «воркер упал между XADD и коммитом»: строки снова считаются неопубликованными
    sqlx::query("update hub.outbox set published_at = null")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(publish_all(&app, 100).await, 3);

    let entries = stream(&app, &format!("{}.hub", app.stream_prefix)).await;
    assert_eq!(entries.len(), 6, "ничего не потеряно, дубликаты допустимы");
    let distinct: HashSet<&str> = entries.iter().map(|e| e.event_id.as_str()).collect();
    assert_eq!(
        distinct.len(),
        3,
        "дубликат несёт тот же event_id, по нему консьюмер дедуплицирует"
    );
}

#[sqlx::test]
async fn two_workers_never_publish_the_same_row_twice(pool: PgPool) {
    let app = TestApp::new(pool).await;
    sqlx::query(
        "insert into hub.outbox (topic, payload)
         select 'user.created', jsonb_build_object('id', gen_random_uuid(), 'v', 1, 'topic', 'user.created',
                                                   'ts', '2026-01-01T00:00:00.000000Z', 'user_id', i, 'data', '{}'::jsonb)
         from generate_series(1, 600) i",
    )
    .execute(&app.pool)
    .await
    .unwrap();

    let worker = |app: &TestApp| {
        let (pool, prefix, mut redis) = (
            app.pool.clone(),
            app.stream_prefix.clone(),
            app.redis.clone(),
        );
        tokio::spawn(async move {
            let mut idle = 0;
            while idle < 3 {
                let n = outbox::publish_batch(&pool, &mut redis, &prefix, 40, 100_000)
                    .await
                    .unwrap();
                idle = if n == 0 { idle + 1 } else { 0 };
            }
        })
    };
    let (a, b) = (worker(&app), worker(&app));
    a.await.unwrap();
    b.await.unwrap();
    publish_all(&app, 100).await; // добор: пока один воркер держал строки, другой мог увидеть пусто

    let entries = stream(&app, &format!("{}.hub", app.stream_prefix)).await;
    let distinct: HashSet<&str> = entries.iter().map(|e| e.event_id.as_str()).collect();
    assert_eq!(
        (entries.len(), distinct.len()),
        (600, 600),
        "каждая запись опубликована ровно один раз"
    );
    assert_eq!(
        app.count("select count(*) from hub.outbox where published_at is null")
            .await,
        0
    );
}

#[sqlx::test]
async fn an_event_exists_only_if_its_transaction_committed(pool: PgPool) {
    let app = TestApp::new(pool).await;

    let mut tx = app.pool.begin().await.unwrap();
    events::emit(&mut tx, "demo.rolled_back", None, json!({ "x": 1 }))
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(
        app.events("demo.rolled_back").await,
        0,
        "откат не оставляет события"
    );

    let mut tx = app.pool.begin().await.unwrap();
    events::emit(&mut tx, "demo.committed", None, json!({}))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(app.events("demo.committed").await, 1);

    // неуспешная операция API не оставляет событий: выдача несуществующего тарифа
    let before = app.count("select count(*) from hub.outbox").await;
    let r = app
        .call(
            axum::http::Method::POST,
            "/v1/admin/users/11201/subscriptions",
            Some(TOK_ADMIN),
            None,
            Some(json!({ "plan_code": "ghost", "days": 3, "reason": "x" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.count("select count(*) from hub.outbox").await,
        before,
        "ни событий, ни созданного пользователя"
    );
    assert_eq!(app.count("select count(*) from hub.users").await, 0);
}

#[sqlx::test]
async fn a_redis_failure_loses_nothing_and_the_next_run_delivers(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(11301).await;
    let key = format!("{}.hub", app.stream_prefix);
    let mut conn = app.redis.clone();
    let _: () = conn.set(&key, "not-a-stream").await.unwrap(); // XADD упадёт с WRONGTYPE

    let mut redis = app.redis.clone();
    let failed = outbox::publish_batch(&app.pool, &mut redis, &app.stream_prefix, 100, 1000).await;
    assert!(
        failed.is_err(),
        "ошибка Redis должна подняться наверх (воркер повторит)"
    );
    assert_eq!(
        app.count("select count(*) from hub.outbox where published_at is null")
            .await,
        1,
        "запись осталась неопубликованной"
    );

    let _: () = conn.del(&key).await.unwrap();
    assert_eq!(publish_all(&app, 100).await, 1);
    assert_eq!(stream(&app, &key).await.len(), 1);
}

// ---------- истечение подписок ----------

async fn insert_sub(app: &TestApp, uid: i64, ends: &str, auto_renew: bool) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at, auto_renew)
         values ($1, 'pro', 'active', 'payment', now() - interval '40 days', {ends}, $2) returning id"
    )))
    .bind(uid)
    .bind(auto_renew)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

async fn status_of(app: &TestApp, id: i64) -> String {
    sqlx::query_scalar("select status from billing.subscriptions where id = $1")
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn expirer_expires_overdue_subscriptions_once_and_writes_events(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let uid = app.user_id(12001).await;
    let overdue = insert_sub(&app, uid, "now() - interval '2 hours'", false).await;
    let future = insert_sub(&app, uid, "now() + interval '5 days'", false).await;
    let perpetual = insert_sub(&app, uid, "null", false).await;

    assert_eq!(expire::expire_due(&app.pool).await.unwrap(), 1);
    assert_eq!(status_of(&app, overdue).await, "expired");
    assert_eq!(
        (
            status_of(&app, future).await.as_str(),
            status_of(&app, perpetual).await.as_str()
        ),
        ("active", "active")
    );
    assert_eq!(app.events("subscription.expired").await, 1);
    let data: serde_json::Value = sqlx::query_scalar(
        "select payload->'data' from hub.outbox where topic = 'subscription.expired'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        (data["subscription_id"].as_i64(), data["plan"].as_str()),
        (Some(overdue), Some("pro"))
    );

    // идемпотентно: повтор ничего не меняет и событий не добавляет
    assert_eq!(expire::expire_due(&app.pool).await.unwrap(), 0);
    assert_eq!(app.events("subscription.expired").await, 1);
}

#[sqlx::test]
async fn expirer_keeps_auto_renewing_subscriptions_during_the_grace_window(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a, b) = (app.user_id(12101).await, app.user_id(12102).await);
    let in_grace = insert_sub(&app, a, "now() - interval '30 minutes'", true).await;
    let past_grace = insert_sub(&app, b, "now() - interval '2 hours'", true).await;

    assert_eq!(
        app.plan_of(12101).await,
        "pro",
        "в запасе доступ сохраняется"
    );
    assert_eq!(expire::expire_due(&app.pool).await.unwrap(), 1);
    assert_eq!(
        (
            status_of(&app, in_grace).await.as_str(),
            status_of(&app, past_grace).await.as_str()
        ),
        ("active", "expired")
    );
    assert_eq!(app.plan_of(12101).await, "pro");
    assert_eq!(app.plan_of(12102).await, "free");

    // платёж продления пришёл внутри запаса: подписка остаётся той же и не истекает
    sqlx::query(
        "update billing.subscriptions set ends_at = now() + interval '30 days' where id = $1",
    )
    .bind(in_grace)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(expire::expire_due(&app.pool).await.unwrap(), 0);
}

#[sqlx::test]
async fn expirer_skips_rows_locked_by_a_concurrent_renewal(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let uid = app.user_id(12201).await;
    let id = insert_sub(&app, uid, "now() - interval '2 hours'", false).await;

    // «платёж продления» держит строку подписки
    let mut holder = app.pool.begin().await.unwrap();
    sqlx::query("select id from billing.subscriptions where id = $1 for update")
        .bind(id)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    assert_eq!(
        expire::expire_due(&app.pool).await.unwrap(),
        0,
        "заблокированную строку пропускаем, не ждём"
    );
    assert_eq!(status_of(&app, id).await, "active");
    holder.commit().await.unwrap();
    assert_eq!(expire::expire_due(&app.pool).await.unwrap(), 1);
}

// ---------- очистка и заготовка удаления ----------

#[sqlx::test]
async fn cleanup_deletes_only_old_published_rows(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for (topic, published) in [
        ("old.published", Some("now() - interval '10 days'")),
        ("recent.published", Some("now() - interval '1 day'")),
        ("old.unpublished", None),
    ] {
        let published = published.unwrap_or("null");
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "insert into hub.outbox (topic, payload, created_at, published_at) values ('{topic}', '{{}}', now() - interval '11 days', {published})"
        )))
        .execute(&app.pool)
        .await
        .unwrap();
    }
    assert_eq!(cleanup::cleanup_published(&app.pool, 7).await.unwrap(), 1);
    let left: Vec<String> = sqlx::query_scalar("select topic from hub.outbox order by id")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    assert_eq!(left, ["recent.published", "old.unpublished"]);
    assert_eq!(cleanup::cleanup_published(&app.pool, 7).await.unwrap(), 0);
}

#[sqlx::test]
async fn account_deletion_is_a_disabled_stub_that_never_deletes(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let uid = app.user_id(13001).await;
    sqlx::query("update hub.users set status = 'deleted', deleted_at = now() - interval '90 days' where id = $1").bind(uid).execute(&app.pool).await.unwrap();

    assert_eq!(
        deletion::run_once(&app.pool, false, 30).await.unwrap(),
        0,
        "выключено: ничего не делает"
    );
    assert_eq!(
        deletion::run_once(&app.pool, true, 30).await.unwrap(),
        0,
        "включено: только считает кандидатов"
    );
    assert_eq!(
        app.count("select count(*) from hub.users").await,
        1,
        "пользователь не удалён"
    );
}
