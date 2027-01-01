//! Админка: блокировка (боты, сайт, вход), список и поиск пользователей, платежи, сводка и состояние системы.
//! Запуск: `make test-db` (нужны Postgres и Redis).

use crate::common;

use anime_api::auth::session::SessionStore;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn admin_get(app: &TestApp, path: &str) -> Resp {
    app.call(Method::GET, path, Some(TOK_ADMIN), None, None)
        .await
}

async fn admin_post(app: &TestApp, path: &str, body: Value) -> Resp {
    app.call(Method::POST, path, Some(TOK_ADMIN), None, Some(body))
        .await
}

fn store(app: &TestApp) -> SessionStore {
    SessionStore::new(app.redis.clone(), app.config.rate.prefix.clone())
}

/// Запрос от имени пользователя сайта по cookie сессии.
async fn as_site_user(app: &TestApp, token: &str) -> Resp {
    app.call_with(
        Method::GET,
        "/v1/me",
        None,
        None,
        None,
        &[("cookie", &format!("__Host-session={token}"))],
    )
    .await
}

async fn audit_rows(app: &TestApp, action: &str) -> Vec<(String, String)> {
    sqlx::query_as(
        "select coalesce(after_data->>'reason', ''), actor_id from hub.audit_log where action = $1 order by id",
    )
    .bind(action)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

// ---------- блокировка ----------

#[sqlx::test]
async fn a_blocked_user_is_refused_everywhere_until_unblocked(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let tg = 7001;
    let uid = app.user_id(tg).await;
    let token = store(&app).create(uid, Some(tg)).await.unwrap();
    assert_eq!(as_site_user(&app, &token).await.status, StatusCode::OK);

    let r = admin_post(
        &app,
        &format!("/v1/admin/users/{tg}/block"),
        json!({ "reason": "спам" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body, json!({ "status": "blocked", "changed": true }));

    // бот: любой пользовательский запрос от его имени — отказ с понятным кодом
    let bot = app.get("/v1/me", TOK_DIARY, tg).await;
    assert_eq!(
        (bot.status, bot.code()),
        (StatusCode::FORBIDDEN, "account_blocked")
    );
    // сайт: сессии сброшены при блокировке
    assert_eq!(
        as_site_user(&app, &token).await.status,
        StatusCode::UNAUTHORIZED
    );
    // и даже если сессия каким-то образом осталась (создана после блокировки), статус проверяется на каждом запросе
    let stale = store(&app).create(uid, Some(tg)).await.unwrap();
    let web = as_site_user(&app, &stale).await;
    assert_eq!(
        (web.status, web.code()),
        (StatusCode::FORBIDDEN, "account_blocked")
    );
    // другие пользователи не затронуты
    assert_eq!(
        app.get("/v1/me", TOK_DIARY, 7002).await.status,
        StatusCode::OK
    );

    // карточка показывает причину
    let view = admin_get(&app, &format!("/v1/admin/users/{tg}")).await;
    assert_eq!(view.body["status"], "blocked");
    assert_eq!(view.body["blocked_reason"], "спам");
    assert!(view.body["blocked_at"].is_string());

    let r = admin_post(
        &app,
        &format!("/v1/admin/users/{tg}/unblock"),
        json!({ "reason": "ошибка" }),
    )
    .await;
    assert_eq!(r.body, json!({ "status": "active", "changed": true }));
    assert_eq!(
        app.get("/v1/me", TOK_DIARY, tg).await.status,
        StatusCode::OK
    );
    let view = admin_get(&app, &format!("/v1/admin/users/{tg}")).await;
    assert_eq!(
        (
            view.body["status"].as_str(),
            view.body["blocked_reason"].is_null()
        ),
        (Some("active"), true)
    );
    assert_eq!(
        audit_rows(&app, "user.block").await,
        vec![("спам".into(), "admin:ops".into())]
    );
    assert_eq!(
        audit_rows(&app, "user.unblock").await,
        vec![("ошибка".into(), "admin:ops".into())]
    );
}

#[sqlx::test]
async fn blocking_needs_a_reason_is_idempotent_and_refuses_unknown_and_deleted_users(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let tg = 7010;
    app.user_id(tg).await;
    let path = format!("/v1/admin/users/{tg}/block");
    for bad in [
        json!({ "reason": "" }),
        json!({ "reason": "   " }),
        json!({ "reason": "я".repeat(201) }),
        json!({}),
    ] {
        assert_eq!(
            admin_post(&app, &path, bad).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        admin_post(
            &app,
            "/v1/admin/users/999999/block",
            json!({ "reason": "x" })
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );

    assert_eq!(
        admin_post(&app, &path, json!({ "reason": "спам" }))
            .await
            .body["changed"],
        true
    );
    let again = admin_post(&app, &path, json!({ "reason": "ещё раз" })).await;
    assert_eq!(again.body, json!({ "status": "blocked", "changed": false }));
    assert_eq!(
        audit_rows(&app, "user.block").await.len(),
        1,
        "повтор ничего не записывает"
    );
    // разблокировать обычного пользователя — тоже без изменений
    let other = 7011;
    app.user_id(other).await;
    let noop = admin_post(
        &app,
        &format!("/v1/admin/users/{other}/unblock"),
        json!({ "reason": "x" }),
    )
    .await;
    assert_eq!(noop.body, json!({ "status": "active", "changed": false }));

    // ожидающий удаления аккаунт менять нельзя
    sqlx::query("update hub.users set status = 'deleted', deleted_at = now() where id = (select user_id from hub.identities where external_id = $1)")
        .bind(other.to_string())
        .execute(&app.pool)
        .await
        .unwrap();
    let r = admin_post(
        &app,
        &format!("/v1/admin/users/{other}/block"),
        json!({ "reason": "x" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn only_an_admin_can_block_and_list(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(7020).await;
    for (method, path) in [
        (Method::GET, "/v1/admin/users"),
        (Method::GET, "/v1/admin/payments"),
        (Method::GET, "/v1/admin/overview"),
        (Method::GET, "/v1/admin/system"),
    ] {
        let bot = app
            .call(method.clone(), path, Some(TOK_DIARY), Some(7020), None)
            .await;
        assert_eq!(bot.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(
            app.call(method, path, None, None, None).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    let r = app
        .call(
            Method::POST,
            "/v1/admin/users/7020/block",
            Some(TOK_DIARY),
            Some(7020),
            Some(json!({ "reason": "x" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

// ---------- список пользователей ----------

async fn seed_users(app: &TestApp) {
    for (tg, name, username) in [
        (7101, "Аня Иванова", "anya"),
        (7102, "Борис", "boris_b"),
        (7103, "Вика 100%", "vika"),
        (7104, "Глеб", "gleb"),
        (7105, "Дина", "dina"),
    ] {
        app.user_id(tg).await;
        sqlx::query("update hub.users set display_name = $2 where id = (select user_id from hub.identities where external_id = $1)")
            .bind(tg.to_string())
            .bind(name)
            .execute(&app.pool)
            .await
            .unwrap();
        sqlx::query("update hub.identities set username = $2 where external_id = $1")
            .bind(tg.to_string())
            .bind(username)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    assert_eq!(app.grant_pro(7102, 30).await.status, StatusCode::OK);
    admin_post(
        app,
        "/v1/admin/users/7104/block",
        json!({ "reason": "спам" }),
    )
    .await;
}

fn telegram_ids(r: &Resp) -> Vec<i64> {
    r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["telegram_id"].as_i64().unwrap())
        .collect()
}

#[sqlx::test]
async fn the_user_list_filters_searches_pages_and_counts(pool: PgPool) {
    let app = TestApp::new(pool).await;
    seed_users(&app).await;

    let all = admin_get(&app, "/v1/admin/users").await;
    assert_eq!(all.status, StatusCode::OK, "{:?}", all.body);
    assert_eq!(
        telegram_ids(&all),
        vec![7105, 7104, 7103, 7102, 7101],
        "новые первыми"
    );
    assert_eq!(
        all.body["counts"],
        json!({ "all": 5, "pro": 1, "free": 4, "blocked": 1 })
    );
    assert!(all.body["next_after"].is_null());
    let boris = all.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["telegram_id"] == 7102)
        .unwrap();
    assert_eq!(
        (
            boris["plan_code"].as_str(),
            boris["username"].as_str(),
            boris["status"].as_str()
        ),
        (Some("pro"), Some("boris_b"), Some("active"))
    );

    let pro = admin_get(&app, "/v1/admin/users?filter=pro").await;
    assert_eq!(telegram_ids(&pro), vec![7102]);
    assert_eq!(
        telegram_ids(&admin_get(&app, "/v1/admin/users?filter=free").await),
        vec![7105, 7104, 7103, 7101]
    );
    assert_eq!(
        telegram_ids(&admin_get(&app, "/v1/admin/users?filter=blocked").await),
        vec![7104]
    );
    // счётчики не зависят от поиска и фильтра
    assert_eq!(
        admin_get(&app, "/v1/admin/users?filter=pro&q=zzz")
            .await
            .body["counts"]["all"],
        5
    );

    // поиск: Telegram id точно, @ник и имя по вхождению без учёта регистра
    assert_eq!(
        telegram_ids(&admin_get(&app, "/v1/admin/users?q=7103").await),
        vec![7103]
    );
    assert_eq!(
        telegram_ids(&admin_get(&app, "/v1/admin/users?q=%40ANYA").await),
        vec![7101]
    );
    assert_eq!(
        telegram_ids(&admin_get(&app, "/v1/admin/users?q=%D0%B8%D0%B2%D0%B0%D0%BD").await),
        vec![7101],
        "«иван» внутри имени"
    );
    // служебные символы шаблона ищутся буквально: «%» находит только «Вика 100%», а не всех
    assert_eq!(
        telegram_ids(&admin_get(&app, "/v1/admin/users?q=%25").await),
        vec![7103]
    );
    assert_eq!(
        telegram_ids(&admin_get(&app, "/v1/admin/users?q=nobody").await),
        Vec::<i64>::new()
    );

    // страницы: по два, без повторов и пропусков
    let mut seen = vec![];
    let mut after: Option<i64> = None;
    for _ in 0..5 {
        let url = match after {
            Some(a) => format!("/v1/admin/users?limit=2&after={a}"),
            None => "/v1/admin/users?limit=2".into(),
        };
        let page = admin_get(&app, &url).await;
        seen.extend(telegram_ids(&page));
        after = page.body["next_after"].as_i64();
        if after.is_none() {
            break;
        }
    }
    assert_eq!(seen, vec![7105, 7104, 7103, 7102, 7101]);

    assert_eq!(
        admin_get(&app, "/v1/admin/users?filter=vip").await.status,
        StatusCode::BAD_REQUEST
    );
}

// ---------- платежи ----------

#[sqlx::test]
async fn the_payment_list_filters_by_status_payer_charge_and_anomaly(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a, b) = (7201, 7202);
    app.user_id(a).await;
    app.user_id(b).await;
    assert_eq!(
        app.buy_subscription(a, "chg-aaa-1").await.1.status,
        StatusCode::OK
    );
    assert_eq!(
        app.buy_subscription(b, "chg-bbb-1").await.1.status,
        StatusCode::OK
    );
    // платёж с негодным payload сохраняется как аномалия (для ручного разбора), доступ не выдаётся, ответ 422
    let weird = app
        .pay(a, "not-a-signed-payload", "chg-aaa-2", Flags::default())
        .await;
    assert_eq!(
        weird.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        weird.body
    );
    let refund = app
        .post(
            "/v1/payments/refunds",
            TOK_HUB,
            b,
            json!({ "telegram_payment_charge_id": "chg-bbb-1" }),
        )
        .await;
    assert_eq!(refund.status, StatusCode::OK, "{:?}", refund.body);

    let all = admin_get(&app, "/v1/admin/payments").await;
    assert_eq!(all.status, StatusCode::OK, "{:?}", all.body);
    assert_eq!(all.body["items"].as_array().unwrap().len(), 3);
    assert_eq!(
        all.body["totals"],
        json!({ "count": 3, "paid_stars": 299 + 299, "refunded_stars": 299, "anomalies": 1 })
    );
    // totals считают оплаченные Stars честно: возвращённый платёж не входит в `paid_stars`
    let ids = |r: &Resp| -> Vec<(i64, String)> {
        r.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                (
                    i["telegram_id"].as_i64().unwrap(),
                    i["status"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    assert_eq!(
        ids(&admin_get(&app, "/v1/admin/payments?status=refunded").await),
        vec![(b, "refunded".into())]
    );
    assert_eq!(
        admin_get(&app, "/v1/admin/payments?status=failed")
            .await
            .body["items"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let anomalies = admin_get(&app, "/v1/admin/payments?anomaly=true").await;
    assert_eq!(anomalies.body["items"].as_array().unwrap().len(), 1);
    assert!(anomalies.body["items"][0]["anomaly"].is_string());
    assert_eq!(
        admin_get(&app, &format!("/v1/admin/payments?q={a}"))
            .await
            .body["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        admin_get(&app, "/v1/admin/payments?q=chg-bbb").await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        admin_get(&app, "/v1/admin/payments?q=%25").await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        0,
        "«%» не шаблон"
    );
    let page1 = admin_get(&app, "/v1/admin/payments?limit=2").await;
    assert_eq!(page1.body["items"].as_array().unwrap().len(), 2);
    let after = page1.body["next_after"]
        .as_i64()
        .expect("есть следующая страница");
    let page2 = admin_get(&app, &format!("/v1/admin/payments?limit=2&after={after}")).await;
    assert_eq!(page2.body["items"].as_array().unwrap().len(), 1);
    assert!(page2.body["next_after"].is_null());
    assert_eq!(
        admin_get(&app, "/v1/admin/payments?status=lost")
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
}

// ---------- сводка и система ----------

#[sqlx::test]
async fn the_overview_counts_users_money_and_days(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for tg in [7301, 7302, 7303] {
        app.user_id(tg).await;
    }
    assert_eq!(
        app.buy_subscription(7301, "ov-1").await.1.status,
        StatusCode::OK
    );
    admin_post(&app, "/v1/admin/users/7303/block", json!({ "reason": "x" })).await;

    let r = admin_get(&app, "/v1/admin/overview").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (
            r.body["users"]["total"].as_i64(),
            r.body["users"]["new_7d"].as_i64(),
            r.body["users"]["pro"].as_i64(),
            r.body["users"]["blocked"].as_i64()
        ),
        (Some(3), Some(3), Some(1), Some(1))
    );
    assert_eq!(r.body["money"]["stars_total"], 299);
    assert_eq!(r.body["money"]["stars_1d"], 299);
    assert_eq!(r.body["money"]["payments_30d"], 1);
    let signups = r.body["signups_14d"].as_array().unwrap();
    let payments = r.body["payments_14d"].as_array().unwrap();
    assert_eq!(
        (signups.len(), payments.len()),
        (14, 14),
        "14 дней, дни без событий тоже есть"
    );
    assert_eq!(
        signups
            .iter()
            .map(|d| d["count"].as_i64().unwrap())
            .sum::<i64>(),
        3
    );
    assert_eq!(
        payments
            .iter()
            .map(|d| d["stars"].as_i64().unwrap())
            .sum::<i64>(),
        299
    );
    assert!(r.body["outbox_pending"].as_i64().unwrap() >= 0);
}

#[sqlx::test]
async fn the_system_report_lists_tables_migrations_queue_and_redis(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(7401).await;
    let r = admin_get(&app, "/v1/admin/system").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(!r.body["version"].as_str().unwrap().is_empty());
    assert_eq!(r.body["redis_ok"], true);
    assert!(r.body["db_size_bytes"].as_i64().unwrap() > 0);
    assert!(r.body["uptime_secs"].as_i64().unwrap() >= 0);
    let tables = r.body["tables"].as_array().unwrap();
    assert!(!tables.is_empty() && tables.len() <= 15);
    let sizes: Vec<i64> = tables
        .iter()
        .map(|t| t["size_bytes"].as_i64().unwrap())
        .collect();
    assert!(sizes.windows(2).all(|w| w[0] >= w[1]), "крупные первыми");
    assert!(r.body["migrations_applied"].as_i64().unwrap() >= 30);
    assert!(r.body["last_migration"].as_str().unwrap().starts_with("01"));
}

fn story(revision: i64, status: &str, news: bool) -> Value {
    json!({"revision":revision,"status":status,"in_news":news,"title":"Зима","summary":"Премьеры",
           "slides":[{"layout":"cover","title":"Январь","image":"/stories/winter.webp"},
                     {"layout":"highlight","title":"Премьер","value":"3"}]})
}
async fn save_story(app: &TestApp, body: Value) -> Resp {
    app.call(
        Method::PUT,
        "/v1/admin/site/stories/winter",
        Some(TOK_ADMIN),
        None,
        Some(body),
    )
    .await
}

#[sqlx::test]
async fn stories_share_publication_with_news(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = "/v1/admin/site/stories/winter";
    let public = "/v1/site/stories/winter";
    let news = "/v1/site/news";
    let draft = story(0, "draft", true);
    assert_eq!(
        app.call(
            Method::PUT,
            admin,
            Some(TOK_DIARY),
            Some(7500),
            Some(draft.clone())
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let r = save_story(&app, draft.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["card"]["revision"], 1);
    assert_eq!(admin_get(&app, admin).await.body, r.body);
    assert_eq!(
        admin_get(&app, "/v1/admin/site/stories").await.body["items"][0]["status"],
        "draft"
    );
    assert_eq!(
        app.get(public, TOK_DIARY, 7500).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(news, TOK_DIARY, 7500).await.body["items"],
        json!([])
    );
    assert_eq!(save_story(&app, draft).await.status, StatusCode::CONFLICT);
    let r = save_story(&app, story(1, "published", false)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        app.get(public, TOK_DIARY, 7500).await.body["slides"][1]["value"],
        "3"
    );
    assert_eq!(
        app.get(news, TOK_DIARY, 7500).await.body["items"],
        json!([])
    );
    let n = save_story(&app, story(2, "published", true)).await;
    assert_eq!(
        n.body["card"]["published_at"],
        r.body["card"]["published_at"]
    );
    assert_eq!(
        app.get(news, TOK_DIARY, 7500).await.body["items"][0],
        n.body["card"]
    );
    assert_eq!(
        save_story(&app, story(3, "archived", true)).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.get(public, TOK_DIARY, 7500).await.status,
        StatusCode::NOT_FOUND
    );
    for path in [news, "/v1/site/stories"] {
        assert_eq!(
            app.get(path, TOK_DIARY, 7500).await.body["items"],
            json!([])
        );
    }
    assert_eq!(audit_rows(&app, "site.story.put").await.len(), 4);
}

#[sqlx::test]
async fn story_validation(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for invalid in [
        json!([]),
        json!([{"layout":"cover","title":"<script>"}]),
        json!([{"layout":"text","title":"X","image":"/stories/../private.png"}]),
        json!([{"layout":"highlight","title":"X"}]),
        json!([{"layout":"cover","title":"X","html":"hello"}]),
    ] {
        let mut b = story(0, "published", true);
        b["slides"] = invalid;
        assert_eq!(save_story(&app, b).await.status, StatusCode::BAD_REQUEST);
    }
    assert_eq!(
        admin_get(&app, "/v1/admin/site/stories?limit=51")
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
}

fn award(items: &Value, code: &str) -> Value {
    items["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == code)
        .unwrap()
        .clone()
}

#[sqlx::test]
async fn achievement_decisions_are_private_idempotent_and_audited(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let tg = 9856;
    let own = "/v1/me/achievements";
    let admin = "/v1/admin/users/9856/achievements";
    let path = format!("{admin}/loyal_dog");
    let grant = json!({"action":"grant","reason":"Проверка"});
    assert_eq!(admin_get(&app, admin).await.status, StatusCode::NOT_FOUND);
    let initial = app.get(own, TOK_DIARY, tg).await;
    assert_eq!(initial.status, StatusCode::OK, "{}", initial.body);
    let hidden = award(&initial.body, "secret_2");
    assert_eq!(hidden["hidden"], true);
    assert_eq!(hidden["metric"], "hidden");
    assert!(hidden["reveal"].is_null());
    assert!(!initial.body.to_string().contains("loyal_dog"));
    assert_eq!(
        app.get(admin, TOK_DIARY, tg).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.call(
            Method::PUT,
            &path,
            Some(TOK_DIARY),
            Some(tg),
            Some(grant.clone())
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let full = admin_get(&app, admin).await;
    assert_eq!(full.status, StatusCode::OK, "{}", full.body);
    let locked = award(&full.body, "loyal_dog");
    assert_eq!(locked["reveal"]["title"], "Верный пёс");
    assert_eq!(locked["rarity"], "epic");
    assert_ne!(locked["artwork"], hidden["artwork"]);
    let change = |body| app.call(Method::PUT, &path, Some(TOK_ADMIN), None, Some(body));
    assert_eq!(
        change(json!({"action":"grant","reason":"  "})).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(change(grant.clone()).await.body["changed"], true);
    assert_eq!(change(grant.clone()).await.body["changed"], false);
    assert_eq!(audit_rows(&app, "achievement.grant").await.len(), 1);
    let open = award(&app.get(own, TOK_DIARY, tg).await.body, "loyal_dog");
    assert_eq!(open["unlocked"], true);
    assert_eq!(open["artwork"], locked["artwork"]);
    assert!(open["granted"].is_null());
    assert_eq!(
        award(&app.get(own, TOK_DIARY, tg + 1).await.body, "secret_2"),
        hidden
    );
    assert_eq!(
        change(json!({"action":"revoke","reason":"Ошибка"}))
            .await
            .body["changed"],
        true
    );
    assert_eq!(
        award(&app.get(own, TOK_DIARY, tg).await.body, "secret_2"),
        hidden
    );
    assert_eq!(
        award(&admin_get(&app, admin).await.body, "loyal_dog")["granted"],
        false
    );
    assert_eq!(
        change(json!({"action":"reset","reason":"Сверено"}))
            .await
            .body["changed"],
        true
    );
    assert!(award(&admin_get(&app, admin).await.body, "loyal_dog")["granted"].is_null());
    assert_eq!(audit_rows(&app, "achievement.reset").await[0].0, "Сверено");
    assert_eq!(audit_rows(&app, "achievement.revoke").await[0].0, "Ошибка");
    for (key, expected) in [
        ("habit", StatusCode::OK),
        ("loyal_dog", StatusCode::NOT_FOUND),
        ("unknown", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(
            app.call(
                Method::PUT,
                &format!("{admin}/{key}?year=2024"),
                Some(TOK_ADMIN),
                None,
                Some(grant.clone())
            )
            .await
            .status,
            expected
        );
    }
    assert_eq!(
        award(
            &app.get("/v1/me/achievements?year=2024", TOK_DIARY, tg)
                .await
                .body,
            "habit"
        )["unlocked"],
        true
    );
    assert_eq!(
        award(&app.get(own, TOK_DIARY, tg).await.body, "habit")["unlocked"],
        false
    );
}
