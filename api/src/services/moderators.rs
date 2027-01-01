//! Кто администратор: создатель или администратор чата модерации (`MODERATION_CHAT_ID`). Ролей в БД нет, спрашиваем Telegram токеном бота
//! модерации и недолго помним ответ в Redis.

use crate::state::AppState;

/// Сколько помним «это администратор» (сек): положительный ответ дольше, отрицательный короче, чтобы новый админ не ждал.
const ADMIN_CHECK_TTL_SECS: i64 = 300;
const NOT_ADMIN_CHECK_TTL_SECS: i64 = 60;

fn moderation_token(state: &AppState) -> Option<&str> {
    state
        .config
        .web
        .moderation_bot_token
        .as_deref()
        .filter(|_| state.config.web.moderation_chat_id.is_some())
}

/// Настроена ли проверка: без токена бота модерации и чата администраторов нет.
pub fn configured(state: &AppState) -> bool {
    moderation_token(state).is_some()
}

fn admin_key(state: &AppState, telegram_id: i64) -> String {
    format!("{}admin:is:{telegram_id}", state.config.rate.prefix)
}

/// Недавний ответ «администратор ли человек» из Redis; `None` — его нет, спросить можно только Telegram.
pub async fn known(state: &AppState, telegram_id: i64) -> Option<bool> {
    let cached: Option<String> = redis::cmd("GET")
        .arg(admin_key(state, telegram_id))
        .query_async(&mut state.redis.clone())
        .await
        .ok()?;
    cached.map(|v| v == "1")
}

/// Администратор ли человек: `getChatMember` с кешем в Redis. `fresh` пропускает кеш (при повышении сессии проверка всегда свежая).
pub async fn is_admin(state: &AppState, telegram_id: i64, fresh: bool) -> bool {
    let Some(token) = moderation_token(state) else {
        return false;
    };
    if !fresh && let Some(known) = known(state, telegram_id).await {
        return known;
    }
    let key = admin_key(state, telegram_id);
    let mut redis = state.redis.clone();
    let admin = is_moderation_admin(state, token, telegram_id).await;
    let _ = redis::cmd("SET")
        .arg(&key)
        .arg(if admin { "1" } else { "0" })
        .arg("EX")
        .arg(if admin {
            ADMIN_CHECK_TTL_SECS
        } else {
            NOT_ADMIN_CHECK_TTL_SECS
        })
        .query_async::<()>(&mut redis)
        .await;
    admin
}

/// Состоит ли человек в чате модерации создателем или администратором (`getChatMember`). Любой сбой Telegram — отказ.
async fn is_moderation_admin(state: &AppState, token: &str, telegram_id: i64) -> bool {
    let Some(chat_id) = state.config.web.moderation_chat_id else {
        return false;
    };
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    else {
        return false;
    };
    let url = format!(
        "{}/bot{token}/getChatMember",
        state.config.web.telegram_api_url
    );
    let reply: Result<serde_json::Value, reqwest::Error> = async {
        client
            .get(url)
            .query(&[
                ("chat_id", chat_id.to_string()),
                ("user_id", telegram_id.to_string()),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }
    .await;
    match reply {
        Ok(body) => {
            body["ok"] == true
                && matches!(
                    body["result"]["status"].as_str(),
                    Some("creator" | "administrator")
                )
        }
        Err(err) => {
            tracing::warn!(error = %err.without_url(), "telegram getChatMember failed");
            false
        }
    }
}
