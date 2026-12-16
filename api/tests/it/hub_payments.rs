//! Интеграционные тесты платежей Telegram Stars: счёт, pre-checkout, запись платежа, продление, возвраты.
//! Запуск: `make test-db` (нужны Postgres и Redis).

use crate::common;

use std::sync::Arc;

use anime_api::services::payload::{InvoicePayload, Kind};
use axum::http::{Method, StatusCode};
use chrono::{DateTime, Duration, Utc};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

fn at(v: &Value) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(v.as_str().unwrap_or_else(|| panic!("не время: {v}")))
        .unwrap()
        .with_timezone(&Utc)
}

fn close(a: DateTime<Utc>, b: DateTime<Utc>) -> bool {
    (a - b).num_seconds().abs() <= 5
}

async fn pre(app: &TestApp, user: i64, payload: &str, currency: &str, amount: i64) -> Resp {
    app.post(
        "/v1/payments/pre-checkout",
        TOK_HUB,
        user,
        json!({ "payload": payload, "currency": currency, "total_amount": amount }),
    )
    .await
}

// ---------- счёт ----------

#[sqlx::test]
async fn invoice_is_server_priced_and_signed(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 9001;
    let uid = app.user_id(user).await;

    let r = app.invoice(user, "pro").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["amount"], 299);
    assert_eq!(r.body["currency"], "XTR");
    assert_eq!(r.body["mode"], "subscription");
    assert_eq!(r.body["subscription_period"], 2_592_000);
    assert_eq!(r.body["period_days"], 30);

    let payload = r.body["payload"].as_str().unwrap();
    assert!(payload.len() <= 128, "payload {} байт", payload.len());
    let decoded =
        InvoicePayload::decode(&app.config.payload_secret, payload).expect("подпись верна");
    assert_eq!(
        (
            decoded.user_id,
            decoded.plan.as_str(),
            decoded.amount,
            decoded.kind
        ),
        (uid, "pro", 299, Kind::Subscription)
    );
    assert!(close(
        DateTime::from_timestamp(decoded.exp, 0).unwrap(),
        Utc::now() + Duration::seconds(3600)
    ));
    assert!(close(
        at(&r.body["expires_at"]),
        Utc::now() + Duration::seconds(3600)
    ));

    // клиент не задаёт цену: лишние поля отвергаются
    let r = app
        .post(
            "/v1/payments/invoices",
            TOK_HUB,
            user,
            json!({ "plan_code": "pro", "amount": 1 }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    // free не продаётся, неизвестный и неактивный тарифы
    assert_eq!(app.invoice(user, "free").await.code(), "invalid_payload");
    assert_eq!(
        app.invoice(user, "nope").await.status,
        StatusCode::NOT_FOUND
    );
    sqlx::query("update billing.plans set is_active = false where code = 'pro'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(app.invoice(user, "pro").await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn invoice_respects_telegram_subscription_limits_and_billing_mode(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    // подписка Stars: только 30 дней и цена до 10000
    sqlx::query("update billing.plans set price_stars = 10001 where code = 'pro'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        app.invoice(9101, "pro").await.status,
        StatusCode::BAD_REQUEST
    );
    sqlx::query("update billing.plans set price_stars = 299, period_days = 7 where code = 'pro'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        app.invoice(9101, "pro").await.status,
        StatusCode::BAD_REQUEST
    );

    // запасной вариант: разовая покупка на любой период
    let one_time = TestApp::with_vars(pool, &[("BILLING_MODE", "one_time")]).await;
    let r = one_time.invoice(9101, "pro").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (
            r.body["mode"].as_str(),
            r.body["subscription_period"].is_null(),
            r.body["period_days"].as_i64()
        ),
        (Some("one_time"), true, Some(7))
    );
    let decoded = InvoicePayload::decode(
        &one_time.config.payload_secret,
        r.body["payload"].as_str().unwrap(),
    )
    .unwrap();
    assert_eq!(decoded.kind, Kind::OneTime);
}

#[sqlx::test]
async fn payment_endpoints_are_closed_to_ordinary_bots(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let pay = json!({ "invoice_payload": "x", "currency": "XTR", "total_amount": 1, "telegram_payment_charge_id": "c" });
    for (method, path, body) in [
        (
            Method::POST,
            "/v1/payments/invoices",
            json!({ "plan_code": "pro" }),
        ),
        (
            Method::POST,
            "/v1/payments/pre-checkout",
            json!({ "payload": "x", "currency": "XTR", "total_amount": 1 }),
        ),
        (Method::POST, "/v1/payments/successful", pay),
        (
            Method::POST,
            "/v1/payments/refunds",
            json!({ "telegram_payment_charge_id": "c" }),
        ),
        (Method::GET, "/v1/payments/subscription", Value::Null),
        (
            Method::PUT,
            "/v1/payments/subscription/auto-renew",
            json!({ "auto_renew": false }),
        ),
    ] {
        let body = (!body.is_null()).then_some(body);
        let r = app
            .call(method.clone(), path, Some(TOK_DIARY), Some(1), body)
            .await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::FORBIDDEN, "forbidden"),
            "{method} {path}"
        );
    }
    assert_eq!(app.count("select count(*) from billing.payments").await, 0);
}

// ---------- pre-checkout ----------

#[sqlx::test]
async fn pre_checkout_accepts_a_valid_invoice_and_rejects_every_deviation(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, bob) = (9201, 9202);
    let alice_id = app.user_id(alice).await;
    app.user_id(bob).await;
    let payload = app.invoice(alice, "pro").await.body["payload"]
        .as_str()
        .unwrap()
        .to_string();

    let ok = pre(&app, alice, &payload, "XTR", 299).await;
    assert_eq!(
        (
            ok.status,
            ok.body["ok"].as_bool(),
            ok.body["renewal"].as_bool()
        ),
        (StatusCode::OK, Some(true), Some(false))
    );

    let reasons = |r: Resp| r.body["reason"].as_str().unwrap_or("").to_string();
    // подделка и мусор
    let mut forged = payload.clone();
    forged.replace_range(forged.len() - 3.., "AAA");
    assert_eq!(
        reasons(pre(&app, alice, &forged, "XTR", 299).await),
        "payload_invalid"
    );
    assert_eq!(
        reasons(pre(&app, alice, "garbage", "XTR", 299).await),
        "payload_invalid"
    );
    // чужой пользователь, неверная сумма и валюта
    assert_eq!(
        reasons(pre(&app, bob, &payload, "XTR", 299).await),
        "user_mismatch"
    );
    assert_eq!(
        reasons(pre(&app, alice, &payload, "XTR", 1).await),
        "amount_mismatch"
    );
    assert_eq!(
        reasons(pre(&app, alice, &payload, "USD", 299).await),
        "currency_mismatch"
    );
    // срок годности
    let expired = app.sign(
        Kind::Subscription,
        alice_id,
        "pro",
        299,
        Utc::now().timestamp() - 10,
    );
    assert_eq!(
        reasons(pre(&app, alice, &expired, "XTR", 299).await),
        "payload_expired"
    );
    // тариф: цена изменилась / тариф снят с продажи / неизвестный
    sqlx::query("update billing.plans set price_stars = 399 where code = 'pro'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        reasons(pre(&app, alice, &payload, "XTR", 299).await),
        "price_changed"
    );
    sqlx::query("update billing.plans set price_stars = 299, is_active = false where code = 'pro'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        reasons(pre(&app, alice, &payload, "XTR", 299).await),
        "plan_unavailable"
    );
    let unknown = app.sign(
        Kind::Subscription,
        alice_id,
        "ghost",
        299,
        Utc::now().timestamp() + 600,
    );
    assert_eq!(
        reasons(pre(&app, alice, &unknown, "XTR", 299).await),
        "plan_unavailable"
    );
    // pre-checkout ничего не пишет
    assert_eq!(app.count("select count(*) from billing.payments").await, 0);
}

#[sqlx::test]
async fn pre_checkout_blocks_a_second_fresh_subscription_but_lets_renewals_through(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 9301;
    let uid = app.user_id(user).await;
    let (_, paid) = app.buy_subscription(user, "ch-pre-1").await;
    assert_eq!(paid.status, StatusCode::OK);

    // свежий счёт при уже активной автопродляемой подписке — дубль покупки
    assert_eq!(app.invoice(user, "pro").await.code(), "already_subscribed");
    let fresh = app.sign(
        Kind::Subscription,
        uid,
        "pro",
        299,
        Utc::now().timestamp() + 600,
    );
    assert_eq!(
        pre(&app, user, &fresh, "XTR", 299).await.body["reason"],
        "already_subscribed"
    );

    // просроченный payload подписки = продление существующей подписки (документация Telegram про pre-checkout на продления молчит)
    let old = app.sign(
        Kind::Subscription,
        uid,
        "pro",
        299,
        Utc::now().timestamp() - 86400 * 20,
    );
    let r = pre(&app, user, &old, "XTR", 299).await;
    assert_eq!(
        (r.body["ok"].as_bool(), r.body["renewal"].as_bool()),
        (Some(true), Some(true))
    );
    // но сумма должна совпадать с подписанной, а разовый просроченный счёт продлением не считается
    assert_eq!(
        pre(&app, user, &old, "XTR", 1).await.body["reason"],
        "amount_mismatch"
    );
    let one_time = app.sign(
        Kind::OneTime,
        uid,
        "pro",
        299,
        Utc::now().timestamp() - 86400,
    );
    assert_eq!(
        pre(&app, user, &one_time, "XTR", 299).await.body["reason"],
        "payload_expired"
    );
    // у другого пользователя продлевать нечего
    let stranger = app.user_id(9302).await;
    let old = app.sign(
        Kind::Subscription,
        stranger,
        "pro",
        299,
        Utc::now().timestamp() - 86400 * 20,
    );
    assert_eq!(
        pre(&app, 9302, &old, "XTR", 299).await.body["reason"],
        "payload_expired"
    );
}

// ---------- запись платежа ----------

#[sqlx::test]
async fn successful_payment_grants_pro_and_is_idempotent(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 9401;
    let (payload, paid) = app.buy_subscription(user, "ch-1").await;
    assert_eq!(paid.status, StatusCode::OK, "{:?}", paid.body);
    assert_eq!(
        (
            paid.body["duplicate"].as_bool(),
            paid.body["renewal"].as_bool()
        ),
        (Some(false), Some(false))
    );
    let sub = &paid.body["subscription"];
    assert_eq!(
        (
            sub["plan_code"].as_str(),
            sub["status"].as_str(),
            sub["source"].as_str(),
            sub["auto_renew"].as_bool()
        ),
        (Some("pro"), Some("active"), Some("payment"), Some(true))
    );
    assert!(close(at(&sub["ends_at"]), Utc::now() + Duration::days(30)));
    assert_eq!(app.plan_of(user).await, "pro");

    let row: (i64, String, String, String) =
        sqlx::query_as("select amount, currency, status, bot_code from billing.payments")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(row, (299, "XTR".into(), "paid".into(), "hub".into()));
    let charge: String =
        sqlx::query_scalar("select provider_subscription_id from billing.subscriptions")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(
        charge, "ch-1",
        "charge id первого платежа нужен для editUserStarSubscription"
    );
    assert_eq!(
        (
            app.events("payment.recorded").await,
            app.events("subscription.activated").await
        ),
        (1, 1)
    );

    // повторная доставка того же платежа: тот же результат, ничего не добавилось
    let again = app
        .pay(
            user,
            &payload,
            "ch-1",
            Flags {
                first: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(again.status, StatusCode::OK);
    assert_eq!(again.body["duplicate"], true);
    assert_eq!(again.body["payment_id"], paid.body["payment_id"]);
    assert_eq!(again.body["subscription"]["id"], sub["id"]);
    assert_eq!(app.count("select count(*) from billing.payments").await, 1);
    assert_eq!(
        app.count("select count(*) from billing.subscriptions")
            .await,
        1
    );
    assert_eq!(
        (
            app.events("payment.recorded").await,
            app.events("subscription.activated").await
        ),
        (1, 1),
        "дубликат не пишет событий"
    );
}

#[sqlx::test]
async fn parallel_duplicate_deliveries_create_one_payment_and_one_subscription(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool).await);
    let user = 9501;
    let uid = app.user_id(user).await;
    let payload = app.sign(
        Kind::Subscription,
        uid,
        "pro",
        299,
        Utc::now().timestamp() + 600,
    );

    let barrier = Arc::new(tokio::sync::Barrier::new(20));
    let mut tasks = Vec::new();
    for _ in 0..20 {
        let (app, barrier, payload) = (app.clone(), barrier.clone(), payload.clone());
        tasks.push(tokio::spawn(async move {
            barrier.wait().await;
            app.pay(
                user,
                &payload,
                "ch-race",
                Flags {
                    first: true,
                    ..Flags::default()
                },
            )
            .await
        }));
    }
    let mut responses = Vec::new();
    for t in tasks {
        responses.push(t.await.unwrap());
    }
    assert!(
        responses.iter().all(|r| r.status == StatusCode::OK),
        "{:?}",
        responses.iter().map(|r| &r.body).collect::<Vec<_>>()
    );
    assert_eq!(
        responses
            .iter()
            .filter(|r| r.body["duplicate"] == false)
            .count(),
        1,
        "ровно одна настоящая запись"
    );
    let ids: std::collections::HashSet<i64> = responses
        .iter()
        .map(|r| r.body["subscription"]["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids.len(), 1, "у всех ответов одна и та же подписка");
    assert_eq!(app.count("select count(*) from billing.payments").await, 1);
    assert_eq!(
        app.count("select count(*) from billing.subscriptions")
            .await,
        1
    );
    assert_eq!(
        (
            app.events("payment.recorded").await,
            app.events("subscription.activated").await
        ),
        (1, 1)
    );
}

#[sqlx::test]
async fn auto_renewal_extends_the_same_subscription_without_losing_paid_time(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 9601;
    let (payload, paid) = app.buy_subscription(user, "ch-r1").await;
    let sub_id = paid.body["subscription"]["id"].as_i64().unwrap();

    // у подписки осталось 20 дней: продление добавляет период к концу, а не к «сейчас»
    sqlx::query(
        "update billing.subscriptions set ends_at = now() + interval '20 days' where id = $1",
    )
    .bind(sub_id)
    .execute(&app.pool)
    .await
    .unwrap();
    let renewed = app
        .pay(
            user,
            &payload,
            "ch-r2",
            Flags {
                renewal: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(renewed.status, StatusCode::OK, "{:?}", renewed.body);
    assert_eq!(
        (
            renewed.body["renewal"].as_bool(),
            renewed.body["subscription"]["id"].as_i64()
        ),
        (Some(true), Some(sub_id))
    );
    assert!(
        close(
            at(&renewed.body["subscription"]["ends_at"]),
            Utc::now() + Duration::days(50)
        ),
        "20 + 30 дней"
    );
    assert_eq!(
        app.count("select count(*) from billing.subscriptions")
            .await,
        1,
        "та же строка"
    );
    assert_eq!(
        app.count("select count(*) from billing.payments where subscription_id is not null")
            .await,
        2
    );
    assert_eq!(
        (
            app.events("subscription.renewed").await,
            app.events("subscription.activated").await
        ),
        (1, 1)
    );

    // если Telegram сообщил более позднюю дату конца, берётся она
    let later = (Utc::now() + Duration::days(90)).timestamp();
    let r = app
        .pay(
            user,
            &payload,
            "ch-r3",
            Flags {
                renewal: true,
                expiration: Some(later),
                ..Flags::default()
            },
        )
        .await;
    assert!(close(
        at(&r.body["subscription"]["ends_at"]),
        DateTime::from_timestamp(later, 0).unwrap()
    ));

    // повторная доставка продления не продлевает второй раз
    let before: DateTime<Utc> = sqlx::query_scalar("select ends_at from billing.subscriptions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let dup = app
        .pay(
            user,
            &payload,
            "ch-r2",
            Flags {
                renewal: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(dup.body["duplicate"], true);
    let after: DateTime<Utc> = sqlx::query_scalar("select ends_at from billing.subscriptions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
}

#[sqlx::test]
async fn late_renewal_reactivates_an_expired_subscription_and_unverified_payload_is_not_lost(
    pool: PgPool,
) {
    let app = TestApp::new(pool).await;
    let user = 9701;
    let (payload, paid) = app.buy_subscription(user, "ch-l1").await;
    let sub_id = paid.body["subscription"]["id"].as_i64().unwrap();

    // платёж продления пришёл позже: воркер успел перевести подписку в expired
    sqlx::query("update billing.subscriptions set starts_at = now() - interval '31 days', ends_at = now() - interval '3 hours', status = 'expired' where id = $1").bind(sub_id).execute(&app.pool).await.unwrap();
    assert_eq!(app.plan_of(user).await, "free");
    let r = app
        .pay(
            user,
            &payload,
            "ch-l2",
            Flags {
                renewal: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(
        (
            r.body["renewal"].as_bool(),
            r.body["subscription"]["id"].as_i64(),
            r.body["subscription"]["status"].as_str()
        ),
        (Some(true), Some(sub_id), Some("active")),
        "{:?}",
        r.body
    );
    assert!(
        close(
            at(&r.body["subscription"]["ends_at"]),
            Utc::now() + Duration::days(30)
        ),
        "от «сейчас», а не от давнего конца"
    );
    assert_eq!(app.plan_of(user).await, "pro");

    // продление с другим (нечитаемым) payload: платящий пользователь не теряет доступ, платёж помечен как непроверенный
    let r = app
        .pay(
            user,
            "something-else",
            "ch-l3",
            Flags {
                renewal: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(
        (r.status, r.body["renewal"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{:?}",
        r.body
    );
    let flag: bool = sqlx::query_scalar("select (payload->>'payload_unverified')::bool from billing.payments where provider_charge_id = 'ch-l3'").fetch_one(&app.pool).await.unwrap();
    assert!(flag);
    // а то же самое для первого платежа — аномалия, доступа нет
    let r = app
        .pay(
            9702,
            "something-else",
            "ch-l4",
            Flags {
                first: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, "payment_invalid")
    );
}

#[sqlx::test]
async fn one_time_purchases_and_grants_stack_instead_of_overlapping(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("BILLING_MODE", "one_time")]).await;
    let user = 9801;

    let pay_once = |charge: &'static str| {
        let app = &app;
        async move {
            let inv = app.invoice(user, "pro").await;
            assert_eq!(inv.status, StatusCode::OK, "{:?}", inv.body);
            app.pay(
                user,
                inv.body["payload"].as_str().unwrap(),
                charge,
                Flags::default(),
            )
            .await
        }
    };
    let first = pay_once("ch-o1").await;
    assert_eq!(
        (
            first.body["subscription"]["auto_renew"].as_bool(),
            first.body["subscription"]["source"].as_str()
        ),
        (Some(false), Some("payment"))
    );
    let second = pay_once("ch-o2").await;
    let (e1, s2, e2) = (
        at(&first.body["subscription"]["ends_at"]),
        at(&second.body["subscription"]["starts_at"]),
        at(&second.body["subscription"]["ends_at"]),
    );
    assert!(close(s2, e1), "вторая покупка начинается с конца первой");
    assert!(close(e2, e1 + Duration::days(30)));
    assert_eq!(app.plan_of(user).await, "pro");

    // подарок админа тоже встаёт в очередь после оплаченного
    let grant = app.grant_pro(user, 10).await;
    assert!(
        close(at(&grant.body["starts_at"]), e2),
        "grant начинается с конца последней оплаты"
    );
}

#[sqlx::test]
async fn parallel_one_time_payments_do_not_overlap(pool: PgPool) {
    let app = Arc::new(TestApp::with_vars(pool, &[("BILLING_MODE", "one_time")]).await);
    let user = 9851;
    let uid = app.user_id(user).await;
    let payload = app.sign(Kind::OneTime, uid, "pro", 299, Utc::now().timestamp() + 600);
    let mut tasks = Vec::new();
    for i in 0..6 {
        let (app, payload) = (app.clone(), payload.clone());
        tasks.push(tokio::spawn(async move {
            app.pay(user, &payload, &format!("ch-par-{i}"), Flags::default())
                .await
        }));
    }
    for t in tasks {
        assert_eq!(t.await.unwrap().status, StatusCode::OK);
    }
    // шесть оплат подряд без перекрытий: суммарно 180 дней
    let (count, total_days): (i64, i64) = sqlx::query_as(
        "select count(*), (extract(epoch from max(ends_at) - min(starts_at)) / 86400)::bigint from billing.subscriptions",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        (count, total_days),
        (6, 180),
        "блокировка пользователя исключает перекрытие периодов"
    );
}

#[sqlx::test]
async fn invalid_payments_are_stored_without_access(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, bob) = (9901, 9902);
    let alice_id = app.user_id(alice).await;
    app.user_id(bob).await;

    // поддельная подпись
    let valid = app.sign(
        Kind::Subscription,
        alice_id,
        "pro",
        299,
        Utc::now().timestamp() + 600,
    );
    let mut forged = valid.clone();
    forged.replace_range(forged.len() - 3.., "AAA");
    let r = app
        .pay(
            alice,
            &forged,
            "ch-bad-1",
            Flags {
                first: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, "payment_invalid"),
        "{:?}",
        r.body
    );
    // чужой payload (деньги заплатил Боб по счёту Алисы)
    let r = app
        .pay(
            bob,
            &valid,
            "ch-bad-2",
            Flags {
                first: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(r.code(), "payment_invalid");
    // не та валюта при верном payload
    let mut body = json!({ "invoice_payload": valid, "currency": "USD", "total_amount": 299, "telegram_payment_charge_id": "ch-bad-3", "is_first_recurring": true });
    body["is_recurring"] = json!(true);
    assert_eq!(
        app.post("/v1/payments/successful", TOK_HUB, alice, body)
            .await
            .code(),
        "payment_invalid"
    );

    assert_eq!(app.plan_of(alice).await, "free");
    assert_eq!(app.plan_of(bob).await, "free");
    assert_eq!(
        app.count("select count(*) from billing.subscriptions")
            .await,
        0,
        "доступ не выдан"
    );
    // деньги видны для ручного разбора
    assert_eq!(app.count("select count(*) from billing.payments where payload->>'anomaly' is not null and subscription_id is null").await, 3);
    let view = app
        .call(
            Method::GET,
            &format!("/v1/admin/users/{alice}"),
            Some(TOK_ADMIN),
            None,
            None,
        )
        .await;
    let anomalies: Vec<&str> = view.body["payments"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["anomaly"].as_str())
        .collect();
    assert_eq!(anomalies.len(), 2, "{:?}", view.body["payments"]);
    // повторная доставка аномального платежа не создаёт второго и снова сообщает о проблеме
    let again = app
        .pay(
            alice,
            &forged,
            "ch-bad-1",
            Flags {
                first: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!(again.code(), "payment_invalid");
    assert_eq!(app.count("select count(*) from billing.payments").await, 3);

    // расхождение суммы при верном payload: платёж записан как есть, доступ выдан, расхождение помечено
    let r = app.post("/v1/payments/successful", TOK_HUB, alice, json!({
        "invoice_payload": valid, "currency": "XTR", "total_amount": 100,
        "telegram_payment_charge_id": "ch-amt", "is_first_recurring": true, "is_recurring": true,
    })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let (amount, flagged): (i64, bool) = sqlx::query_as("select amount, (payload->>'amount_mismatch')::bool from billing.payments where provider_charge_id = 'ch-amt'").fetch_one(&app.pool).await.unwrap();
    assert_eq!((amount, flagged), (100, true));
}

#[sqlx::test]
async fn a_payment_for_a_charge_of_another_user_is_a_conflict(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, paid) = app.buy_subscription(9951, "ch-owner").await;
    assert_eq!(paid.status, StatusCode::OK);
    let uid = app.user_id(9952).await;
    let payload = app.sign(
        Kind::Subscription,
        uid,
        "pro",
        299,
        Utc::now().timestamp() + 600,
    );
    let r = app
        .pay(
            9952,
            &payload,
            "ch-owner",
            Flags {
                first: true,
                ..Flags::default()
            },
        )
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "conflict"));
}

// ---------- 4. возвраты и автопродление ----------

#[sqlx::test]
async fn refund_revokes_access_and_is_safe_to_repeat(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 9961;
    let (_, paid) = app.buy_subscription(user, "ch-ref").await;
    let payment_id = paid.body["payment_id"].as_i64().unwrap();
    assert_eq!(app.plan_of(user).await, "pro");

    // бот-хаб узнаёт пользователя для refundStarPayment
    let lookup = app
        .call(
            Method::GET,
            "/v1/payments/by-charge/ch-ref",
            Some(TOK_HUB),
            None,
            None,
        )
        .await;
    assert_eq!(
        (
            lookup.body["telegram_id"].as_i64(),
            lookup.body["status"].as_str()
        ),
        (Some(user), Some("paid"))
    );
    assert_eq!(
        app.call(
            Method::GET,
            "/v1/payments/by-charge/nope",
            Some(TOK_HUB),
            None,
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );

    let refund = |reason: Value| {
        app.call(
            Method::POST,
            "/v1/payments/refunds",
            Some(TOK_HUB),
            None,
            Some(json!({ "telegram_payment_charge_id": "ch-ref", "reason": reason })),
        )
    };
    let r = refund(json!("fraud")).await;
    assert_eq!(
        (
            r.status,
            r.body["already_refunded"].as_bool(),
            r.body["payment_id"].as_i64()
        ),
        (StatusCode::OK, Some(false), Some(payment_id)),
        "{:?}",
        r.body
    );
    assert!(r.body["subscription_id"].is_i64());

    let (status, refunded_at): (String, Option<DateTime<Utc>>) =
        sqlx::query_as("select status, refunded_at from billing.payments")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(status == "refunded" && refunded_at.is_some());
    let (sub_status, auto): (String, bool) =
        sqlx::query_as("select status, auto_renew from billing.subscriptions")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!((sub_status.as_str(), auto), ("refunded", false));
    assert_eq!(
        app.plan_of(user).await,
        "free",
        "доступ возвращён вместе с деньгами"
    );
    assert_eq!(
        (
            app.events("payment.refunded").await,
            app.events("subscription.canceled").await
        ),
        (1, 1)
    );
    let reason: String = sqlx::query_scalar(
        "select payload #>> '{data,reason}' from hub.outbox where topic = 'subscription.canceled'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(reason, "refunded");

    // повторный возврат безопасен: ничего не меняется, событий не прибавилось
    let again = refund(json!("fraud")).await;
    assert_eq!(
        (again.status, again.body["already_refunded"].as_bool()),
        (StatusCode::OK, Some(true))
    );
    assert_eq!(
        (
            app.events("payment.refunded").await,
            app.events("subscription.canceled").await
        ),
        (1, 1)
    );
    assert_eq!(
        app.count("select count(*) from hub.audit_log where action = 'payment.refund'")
            .await,
        1
    );

    // неизвестный платёж и обычный бот
    let missing = app
        .call(
            Method::POST,
            "/v1/payments/refunds",
            Some(TOK_HUB),
            None,
            Some(json!({ "telegram_payment_charge_id": "ghost" })),
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    // после возврата можно купить снова
    assert_eq!(app.invoice(user, "pro").await.status, StatusCode::OK);
}

#[sqlx::test]
async fn auto_renew_can_be_canceled_and_resumed_idempotently(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 9971;
    let none = app.get("/v1/payments/subscription", TOK_HUB, user).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);

    let (payload, _) = app.buy_subscription(user, "ch-a1").await;
    let sub = app.get("/v1/payments/subscription", TOK_HUB, user).await;
    assert_eq!(sub.status, StatusCode::OK, "{:?}", sub.body);
    assert_eq!(sub.body["charge_ids"], json!(["ch-a1"]));
    app.pay(
        user,
        &payload,
        "ch-a2",
        Flags {
            renewal: true,
            ..Flags::default()
        },
    )
    .await;
    let sub = app.get("/v1/payments/subscription", TOK_HUB, user).await;
    assert_eq!(
        sub.body["charge_ids"],
        json!(["ch-a2", "ch-a1"]),
        "от нового к старому"
    );

    // отмена автопродления: доступ остаётся до конца периода, событие один раз, повтор безопасен
    let cancel = |reason: &str| {
        app.put(
            "/v1/payments/subscription/auto-renew",
            TOK_HUB,
            user,
            json!({ "auto_renew": false, "reason": reason }),
        )
    };
    let r = cancel("telegram").await;
    assert_eq!(
        (
            r.status,
            r.body["auto_renew"].as_bool(),
            r.body["status"].as_str()
        ),
        (StatusCode::OK, Some(false), Some("active"))
    );
    assert_eq!(app.plan_of(user).await, "pro");
    cancel("telegram").await;
    assert_eq!(app.events("subscription.canceled").await, 1);
    let reason: String = sqlx::query_scalar(
        "select payload #>> '{data,reason}' from hub.outbox where topic = 'subscription.canceled'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(reason, "telegram");
    assert_eq!(cancel("bogus").await.status, StatusCode::BAD_REQUEST);

    // отменённую подписку можно оформить заново (начнётся с конца), а можно возобновить
    assert_eq!(app.invoice(user, "pro").await.status, StatusCode::OK);
    let r = app
        .put(
            "/v1/payments/subscription/auto-renew",
            TOK_HUB,
            user,
            json!({ "auto_renew": true }),
        )
        .await;
    assert_eq!(r.body["auto_renew"], true);
    app.put(
        "/v1/payments/subscription/auto-renew",
        TOK_HUB,
        user,
        json!({ "auto_renew": true }),
    )
    .await;
    assert_eq!(app.events("subscription.resumed").await, 1);
    assert_eq!(app.invoice(user, "pro").await.code(), "already_subscribed");
}

#[sqlx::test]
async fn a_full_payment_cycle_emits_the_documented_events(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = 9981;
    let (payload, _) = app.buy_subscription(user, "ch-e1").await;
    app.pay(
        user,
        &payload,
        "ch-e2",
        Flags {
            renewal: true,
            ..Flags::default()
        },
    )
    .await;
    app.put(
        "/v1/payments/subscription/auto-renew",
        TOK_HUB,
        user,
        json!({ "auto_renew": false }),
    )
    .await;
    app.call(
        Method::POST,
        "/v1/payments/refunds",
        Some(TOK_HUB),
        None,
        Some(json!({ "telegram_payment_charge_id": "ch-e2" })),
    )
    .await;

    // порядок записи: подписка раньше платежа; возврат пишет payment.refunded, затем отзыв подписки
    let topics: Vec<String> = sqlx::query_scalar("select topic from hub.outbox order by id")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        topics,
        [
            "user.created",
            "subscription.activated",
            "payment.recorded",
            "subscription.renewed",
            "payment.recorded",
            "subscription.canceled", // отмена автопродления
            "payment.refunded",
            "subscription.canceled", // отзыв подписки возвратом
        ]
    );
    // у каждого события единый конверт
    let envelopes: Vec<Value> = sqlx::query_scalar("select payload from hub.outbox")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    for e in envelopes {
        assert!(
            e["id"].is_string() && e["ts"].is_string() && e["data"].is_object(),
            "{e}"
        );
        assert_eq!(e["v"], 1);
        assert!(e["user_id"].is_i64());
    }
}
