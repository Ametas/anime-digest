//! Вход администратора в тестах: вход на сайт через Telegram (подпись виджета), «повышение» до админской сессии и приложение с
//! заглушкой Telegram (`getChatMember`). Общее для тестов доступа администратора и админских функций за сессией.

use axum::http::{HeaderMap, Method, StatusCode};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::mock::{Mock, Reply};
use super::{Resp, TestApp};

pub const HUB_TOKEN: &str = "777:HUB-test-token";
pub const MOD_TOKEN: &str = "888:MOD-test-token";
pub const CHAT: &str = "-1001234567890";
pub const HOST: &str = "site.example";
pub const ORIGIN: &str = "https://site.example";

/// Поля входа, подписанные токеном бота хаба (как их возвращает Telegram).
pub fn signed_fields(tg_id: i64) -> Value {
    let auth_date = chrono::Utc::now().timestamp();
    let mut fields = [
        ("auth_date".to_string(), auth_date.to_string()),
        ("first_name".to_string(), "Аня".to_string()),
        ("id".to_string(), tg_id.to_string()),
    ];
    fields.sort();
    let check = fields
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut mac = Hmac::<Sha256>::new_from_slice(&Sha256::digest(HUB_TOKEN.as_bytes())).unwrap();
    mac.update(check.as_bytes());
    let hash: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    json!({ "auth_date": auth_date, "first_name": "Аня", "id": tg_id, "hash": hash })
}

pub fn set_cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|c| c.starts_with(&format!("{name}=")))
}

pub fn cookie_token(headers: &HeaderMap, name: &str) -> Option<String> {
    set_cookie(headers, name)
        .and_then(|c| c.split(';').next())
        .and_then(|kv| kv.split_once('='))
        .map(|(_, v)| v.to_string())
        .filter(|v| !v.is_empty())
}

pub fn member(status: &str) -> Reply {
    Reply::json(&format!(
        r#"{{"ok":true,"result":{{"status":"{status}"}}}}"#
    ))
}

/// Приложение с входом на сайт и проверкой чата модерации; `status` — что `getChatMember` отвечает про всех.
pub async fn app_with_telegram(pool: PgPool, status: &str) -> (TestApp, Mock) {
    app_with_telegram_and(pool, status, &[]).await
}

/// То же с дополнительными переменными окружения (ключи моделей и т. п.).
pub async fn app_with_telegram_and(
    pool: PgPool,
    status: &str,
    extra: &[(&str, &str)],
) -> (TestApp, Mock) {
    let tg = Mock::start().await;
    tg.on(
        &format!("/bot{MOD_TOKEN}/getChatMember"),
        vec![member(status)],
    );
    let mut vars = vec![
        ("BOT_HUB_TOKEN", HUB_TOKEN),
        ("BOT_MODERATION_TOKEN", MOD_TOKEN),
        ("MODERATION_CHAT_ID", CHAT),
        ("TELEGRAM_API_URL", tg.url.as_str()),
    ];
    vars.extend_from_slice(extra);
    let app = TestApp::with_vars(pool, &vars).await;
    (app, tg)
}

pub fn marker() -> [(&'static str, &'static str); 3] {
    [
        ("x-requested-with", "anime-hub"),
        ("origin", ORIGIN),
        ("host", HOST),
    ]
}
impl TestApp {
    pub async fn session_call(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        extra: &[(&str, &str)],
        body: Option<Value>,
    ) -> Resp {
        let mut headers: Vec<(&str, &str)> = extra.to_vec();
        let cookie_line;
        if let Some(c) = cookie {
            cookie_line = c.to_string();
            headers.push(("cookie", &cookie_line));
        }
        self.call_with(method, path, None, None, body, &headers)
            .await
    }

    /// Вход на сайт: cookie `__Host-session=<токен>`.
    pub async fn site_sign_in(&self, tg_id: i64) -> String {
        let config = self
            .session_call(Method::GET, "/v1/auth/telegram/config", None, &[], None)
            .await;
        let state = config.body["state"].as_str().unwrap().to_string();
        let r = self
            .session_call(
                Method::POST,
                "/v1/auth/telegram/login",
                Some(&format!("__Host-login={state}")),
                &marker(),
                Some(json!({ "state": state, "fields": signed_fields(tg_id) })),
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
        format!(
            "__Host-session={}",
            cookie_token(&r.headers, "__Host-session").unwrap()
        )
    }

    pub async fn send(&self, path: &str, cookie: &str, body: Option<Value>) -> Resp {
        self.session_call(Method::POST, path, Some(cookie), &marker(), body)
            .await
    }

    /// Опасное действие сайта с подтверждением в боте хаба (S2): первый запрос — `428` с кодом, бот хаба от имени `tg_id` нажимает
    /// «Подтвердить», повтор с `X-Confirmation` проходит. Возвращает ответ повтора.
    pub async fn send_confirmed(&self, path: &str, cookie: &str, tg_id: i64) -> Resp {
        let first = self.send(path, cookie, None).await;
        assert_eq!(
            first.status,
            StatusCode::PRECONDITION_REQUIRED,
            "{:?}",
            first.body
        );
        assert_eq!(first.code(), "confirmation_required");
        let id = first.body["extra"]["id"]
            .as_str()
            .expect("код подтверждения")
            .to_string();
        let decided = self
            .post(
                &format!("/v1/me/confirmations/{id}/decision"),
                crate::common::TOK_HUB,
                tg_id,
                json!({ "approve": true }),
            )
            .await;
        assert_eq!(decided.status, StatusCode::OK, "{:?}", decided.body);
        let mut headers = marker().to_vec();
        headers.push(("x-confirmation", &id));
        self.session_call(Method::POST, path, Some(cookie), &headers, None)
            .await
    }

    /// Telegram id владельца сессии сайта (по `/v1/me` и базе): бот подтверждает от его имени.
    pub async fn telegram_of(&self, site: &str) -> i64 {
        let me = self
            .session_call(Method::GET, "/v1/me", Some(site), &[], None)
            .await;
        assert_eq!(me.status, StatusCode::OK, "{:?}", me.body);
        sqlx::query_scalar(
            "select external_id::bigint from hub.identities where user_id = $1 and provider = 'telegram'",
        )
            .bind(me.body["user_id"].as_i64().unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    /// Повышение без ключей, подтверждённое в боте хаба: cookie `__Host-admin=<токен>`.
    pub async fn elevate(&self, site: &str) -> String {
        let tg_id = self.telegram_of(site).await;
        let r = self
            .send_confirmed("/v1/auth/access/session", site, tg_id)
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
        format!(
            "__Host-admin={}",
            cookie_token(&r.headers, "__Host-admin").expect("админская сессия выдана")
        )
    }

    pub async fn verify(&self, cookie: Option<&str>) -> StatusCode {
        self.session_call(Method::GET, "/v1/auth/admin/verify", cookie, &[], None)
            .await
            .status
    }
}
