//! Подтверждение опасных действий сайта в боте хаба (S2, `services::confirm`): 428 с кодом, решение только ботом хаба,
//! одноразовость и привязка к действию, сессии и пользователю. Запуск: `make test-db`.

use crate::common;

use axum::http::{Method, StatusCode};
use common::admin_session::*;
use common::*;
use serde_json::json;
use sqlx::PgPool;

const USER_TG: i64 = 5150;

async fn app(pool: PgPool) -> TestApp {
    TestApp::with_vars(pool, &[("BOT_HUB_TOKEN", HUB_TOKEN)]).await
}

impl TestApp {
    /// Первый запрос опасного действия: `428`, код из `extra.id`.
    async fn ask(&self, path: &str, cookie: &str) -> String {
        let r = self.send(path, cookie, None).await;
        assert_eq!(r.status, StatusCode::PRECONDITION_REQUIRED, "{:?}", r.body);
        assert_eq!(r.code(), "confirmation_required");
        assert_eq!(r.body["extra"]["expires_in"], 300);
        r.body["extra"]["id"].as_str().unwrap().to_string()
    }

    async fn decide(&self, token: &str, tg: i64, id: &str, approve: bool) -> Resp {
        self.post(
            &format!("/v1/me/confirmations/{id}/decision"),
            token,
            tg,
            json!({ "approve": approve }),
        )
        .await
    }

    async fn repeat(&self, path: &str, cookie: &str, id: &str) -> Resp {
        let mut headers = marker().to_vec();
        headers.push(("x-confirmation", id));
        self.session_call(Method::POST, path, Some(cookie), &headers, None)
            .await
    }
}

#[sqlx::test]
async fn logout_all_waits_for_the_hub_bot_and_the_confirmation_is_single_use(pool: PgPool) {
    let app = app(pool).await;
    let site = app.site_sign_in(USER_TG).await;
    let id = app.ask("/v1/auth/logout-all", &site).await;

    // сайт видит запрос и ждёт: действие, IP и устройство, решения ещё нет
    let st = app
        .session_call(
            Method::GET,
            &format!("/v1/me/confirmations/{id}"),
            Some(&site),
            &[],
            None,
        )
        .await;
    assert_eq!(st.status, StatusCode::OK, "{:?}", st.body);
    assert_eq!(st.body["action"], "logout_all");
    assert_eq!(st.body["decision"], "pending");

    // повтор без решения — снова 428 с тем же кодом, сессия цела
    let r = app.repeat("/v1/auth/logout-all", &site, &id).await;
    assert_eq!(r.status, StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(r.body["extra"]["id"], id.as_str());

    // решить может только бот хаба: ни сайт (и скрипт в странице), ни другой бот
    let r = app
        .session_call(
            Method::POST,
            &format!("/v1/me/confirmations/{id}/decision"),
            Some(&site),
            &marker(),
            Some(json!({ "approve": true })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        app.decide(TOK_DIARY, USER_TG, &id, true).await.status,
        StatusCode::FORBIDDEN
    );
    // чужой человек в боте хаба запрос не видит
    assert_eq!(
        app.decide(TOK_HUB, USER_TG + 1, &id, true).await.status,
        StatusCode::NOT_FOUND
    );

    let ok = app.decide(TOK_HUB, USER_TG, &id, true).await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
    assert_eq!(ok.body["decision"], "approved");

    let r = app.repeat("/v1/auth/logout-all", &site, &id).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let gone = app
        .session_call(Method::GET, "/v1/me", Some(&site), &[], None)
        .await;
    assert_eq!(gone.status, StatusCode::UNAUTHORIZED);

    // использованный код больше ничего не открывает
    let site = app.site_sign_in(USER_TG + 10).await;
    let r = app.repeat("/v1/auth/logout-all", &site, &id).await;
    assert_eq!(r.status, StatusCode::PRECONDITION_REQUIRED);
    assert_ne!(r.body["extra"]["id"], id.as_str());
}

#[sqlx::test]
async fn an_approval_is_bound_to_its_action_session_and_decision(pool: PgPool) {
    let (app, _tg) = app_with_telegram(pool, "administrator").await;
    let site = app.site_sign_in(4242).await;
    let id = app.ask("/v1/auth/logout-all", &site).await;
    assert_eq!(
        app.decide(TOK_HUB, 4242, &id, true).await.status,
        StatusCode::OK
    );

    // подтверждение выхода не открывает админку
    let r = app.repeat("/v1/auth/access/session", &site, &id).await;
    assert_eq!(r.status, StatusCode::PRECONDITION_REQUIRED);
    assert_ne!(r.body["extra"]["id"], id.as_str());
    // и не работает из другой сессии того же человека (вход секундой позже: та же подпись в ту же секунду — повтор)
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let other = app.site_sign_in(4242).await;
    let r = app.repeat("/v1/auth/logout-all", &other, &id).await;
    assert_eq!(r.status, StatusCode::PRECONDITION_REQUIRED);

    // отклонённое не проходит, решение не переписывается
    let id = app.ask("/v1/auth/access/session", &site).await;
    let denied = app.decide(TOK_HUB, 4242, &id, false).await;
    assert_eq!(denied.body["decision"], "denied");
    let again = app.decide(TOK_HUB, 4242, &id, true).await;
    assert_eq!(again.body["decision"], "denied");
    let r = app.repeat("/v1/auth/access/session", &site, &id).await;
    assert_eq!(r.status, StatusCode::PRECONDITION_REQUIRED);
    assert!(set_cookie(&r.headers, "__Host-admin").is_none());
}

#[sqlx::test]
async fn the_hub_bot_gets_a_message_when_it_can_write_and_the_site_gets_a_bot_link(pool: PgPool) {
    let app = app(pool).await;
    let site = app.site_sign_in(USER_TG).await;
    // бот хаба ещё не известен и человек его не запускал: ни ссылки, ни сообщения
    let r = app.send("/v1/auth/logout-all", &site, None).await;
    assert_eq!(r.body["extra"]["bot_url"], json!(null));
    assert_eq!(app.events("hub.confirm_request").await, 0);

    let user = app.user_id(USER_TG).await;
    sqlx::query("update hub.bots set username = 'anime_hub_bot' where code = 'hub'")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("insert into hub.user_bots (user_id, bot_code, chat_id, status) values ($1, 'hub', 777, 'active') on conflict (user_id, bot_code) do update set chat_id = 777, status = 'active'")
        .bind(user)
        .execute(&app.pool)
        .await
        .unwrap();
    let r = app.send("/v1/auth/logout-all", &site, None).await;
    let id = r.body["extra"]["id"].as_str().unwrap();
    assert_eq!(
        r.body["extra"]["bot_url"],
        format!("https://t.me/anime_hub_bot?start=cf_{id}")
    );
    let data: serde_json::Value = sqlx::query_scalar(
        "select payload->'data' from hub.outbox where topic = 'hub.confirm_request'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(data["id"], id);
    assert_eq!(data["chat_id"], 777);
    assert_eq!(data["action"], "logout_all");
}

#[sqlx::test]
async fn confirmation_requests_are_rate_limited_per_user(pool: PgPool) {
    let app = app(pool).await;
    let site = app.site_sign_in(USER_TG).await;
    for _ in 0..5 {
        app.ask("/v1/auth/logout-all", &site).await;
    }
    let r = app.send("/v1/auth/logout-all", &site, None).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}
