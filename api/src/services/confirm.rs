//! Подтверждение опасных действий сайта в боте хаба (S2, `docs/web-design.md`, §6.5а).
//!
//! Чужой скрипт в странице действует с правами пользователя, пока вкладка открыта, но не может нажать кнопку в Telegram. Поэтому
//! опасные действия сайта (выйти на всех устройствах, открыть админскую сессию) API выполняет только после «Подтвердить» в боте хаба:
//!
//! 1. Сайт шлёт действие без подтверждения — API заводит запись в Redis и отвечает `428 confirmation_required` (`id`, ссылка на бота).
//! 2. Бот хаба получает событие `hub.confirm_request` и присылает сообщение (если может написать первым); иначе человек открывает
//!    ссылку `t.me/<бот>?start=cf_<id>`. В сообщении — что за действие, IP и браузер, кнопки «Подтвердить» и «Отклонить».
//! 3. Сайт опрашивает состояние и после «Подтвердить» повторяет запрос с заголовком `X-Confirmation: <id>`.
//!
//! Запись живёт [`TTL_SECS`], одноразовая (удаляется при использовании) и привязана к пользователю, сессии сайта и действию:
//! подтверждение одного действия не открывает другое. Решение принимает только бот хаба (проверка в маршруте).

use axum::http::HeaderMap;
use chrono::{DateTime, TimeZone, Utc};
use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use crate::{
    auth::{session::token_hash, web},
    config::HUB_BOT_CODE,
    error::ApiError,
    services::events,
    state::AppState,
};

/// Сколько живёт запрос подтверждения, сек.
pub const TTL_SECS: i64 = 300;
/// Заголовок повторного запроса с кодом подтверждения.
pub const HEADER: &str = "x-confirmation";
/// Сколько новых запросов подтверждения в минуту может завести один пользователь.
const CREATE_PER_MIN: u32 = 5;
/// Длина кода: 15 случайных байт в base32 (`a-z2-7`), 120 бит.
const ID_LEN: usize = 24;
const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Действие, которое нужно подтвердить.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConfirmAction {
    /// Выйти на всех устройствах.
    LogoutAll,
    /// Открыть админскую сессию по сессии сайта.
    AdminSession,
}

/// Решение по запросу.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConfirmDecision {
    Pending,
    Approved,
    Denied,
}

#[derive(Debug, Serialize, Deserialize)]
struct Record {
    user_id: i64,
    /// SHA-256 токена сессии сайта, из которой пришёл запрос.
    session: String,
    action: ConfirmAction,
    decision: ConfirmDecision,
    ip: String,
    device: String,
    created_at: i64,
}

/// Запрос подтверждения так, как его видят сайт и бот.
#[derive(Debug, Serialize, ToSchema)]
pub struct Confirmation {
    pub id: String,
    pub action: ConfirmAction,
    pub decision: ConfirmDecision,
    /// IP, с которого пришёл запрос.
    pub ip: String,
    /// Браузер и система по `User-Agent` («Chrome, Windows»).
    pub device: String,
    pub created_at: DateTime<Utc>,
    /// Секунд до истечения.
    pub expires_in: i64,
}

/// Решение бота хаба.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DecideConfirmation {
    pub approve: bool,
}

fn key(state: &AppState, id: &str) -> String {
    format!("{}confirm:{id}", state.config.rate.prefix)
}

/// Код из заголовка или ссылки похож на наш: защищает Redis от произвольных ключей.
pub fn valid_id(id: &str) -> bool {
    id.len() == ID_LEN && id.bytes().all(|b| ALPHABET.contains(&b))
}

fn new_id() -> Result<String, ApiError> {
    let mut bytes = [0u8; 15];
    getrandom::fill(&mut bytes)
        .map_err(|e| ApiError::internal(anyhow::anyhow!("no randomness: {e}")))?;
    let mut out = String::with_capacity(ID_LEN);
    for chunk in bytes.chunks(5) {
        let n = chunk.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
        for i in (0..8).rev() {
            out.push(char::from(ALPHABET[((n >> (i * 5)) & 31) as usize]));
        }
    }
    Ok(out)
}

/// Браузер и система по `User-Agent` («Chrome, Windows»): в сообщении бота человек должен узнать своё устройство, а не читать сырую
/// строку. Только названия продуктов; ничего не узнали — пустая строка (бот покажет прочерк).
pub fn device_of(agent: &str) -> String {
    let pick = |table: &[(&str, &'static str)]| {
        table
            .iter()
            .find(|(needle, _)| agent.contains(needle))
            .map(|(_, name)| *name)
    };
    let browser = pick(&[
        ("YaBrowser", "Yandex Browser"),
        ("Edg/", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ]);
    let system = pick(&[
        ("Android", "Android"),
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Windows", "Windows"),
        ("Mac OS X", "macOS"),
        ("CrOS", "ChromeOS"),
        ("Linux", "Linux"),
    ]);
    [browser, system]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

async fn load(redis: &mut ConnectionManager, key: &str) -> Result<Option<(Record, i64)>, ApiError> {
    let (body, ttl): (Option<String>, i64) = redis::pipe()
        .cmd("GET")
        .arg(key)
        .cmd("TTL")
        .arg(key)
        .query_async(redis)
        .await
        .map_err(ApiError::internal)?;
    Ok(body
        .and_then(|b| serde_json::from_str(&b).ok())
        .map(|r| (r, ttl.max(0))))
}

fn view(id: &str, r: &Record, ttl: i64) -> Confirmation {
    Confirmation {
        id: id.to_string(),
        action: r.action,
        decision: r.decision,
        ip: r.ip.clone(),
        device: r.device.clone(),
        created_at: Utc
            .timestamp_opt(r.created_at, 0)
            .single()
            .unwrap_or_else(Utc::now),
        expires_in: ttl,
    }
}

async fn bot_url(state: &AppState, id: &str) -> Option<String> {
    let username: Option<String> =
        sqlx::query_scalar("select username from hub.bots where code = $1 and is_active")
            .bind(HUB_BOT_CODE)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten();
    username
        .filter(|u| !u.is_empty())
        .map(|u| format!("https://t.me/{u}?start=cf_{id}"))
}

/// Сообщение в бот хаба, если он может написать человеку первым (человек запускал бота и не блокировал его).
async fn notify(state: &AppState, user_id: i64, id: &str, r: &Record) -> Result<(), ApiError> {
    let mut tx = state.db.begin().await?;
    let target: Option<(i64, String)> = sqlx::query_as(
        "select ub.chat_id, u.language from hub.user_bots ub join hub.users u on u.id = ub.user_id
         where ub.user_id = $1 and ub.bot_code = $2 and ub.status = 'active' and ub.chat_id is not null",
    )
    .bind(user_id)
    .bind(HUB_BOT_CODE)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((chat_id, lang)) = target {
        let data = json!({ "id": id, "action": r.action, "ip": r.ip, "device": r.device, "chat_id": chat_id, "lang": lang });
        events::emit(
            &mut tx,
            events::topic::HUB_CONFIRM_REQUEST,
            Some(user_id),
            data,
        )
        .await?;
    }
    Ok(tx.commit().await?)
}

/// Новый запрос подтверждения; всегда завершается ошибкой `428` с кодом для сайта.
async fn create(
    state: &AppState,
    headers: &HeaderMap,
    user_id: i64,
    session: String,
    action: ConfirmAction,
) -> Result<(), ApiError> {
    state
        .limiter
        .check("confirm", &user_id.to_string(), CREATE_PER_MIN)
        .await?;
    let id = new_id()?;
    let agent = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let record = Record {
        user_id,
        session,
        action,
        decision: ConfirmDecision::Pending,
        ip: web::client_ip(headers),
        device: device_of(agent),
        created_at: Utc::now().timestamp(),
    };
    let body = serde_json::to_string(&record).map_err(ApiError::internal)?;
    let mut redis = state.redis.clone();
    redis::cmd("SET")
        .arg(key(state, &id))
        .arg(body)
        .arg("EX")
        .arg(TTL_SECS)
        .query_async::<()>(&mut redis)
        .await
        .map_err(ApiError::internal)?;
    if let Err(err) = notify(state, user_id, &id, &record).await {
        // Сообщение — удобство: ссылка на бота работает и без него.
        tracing::warn!(error = %err, "confirmation notice was not queued");
    }
    Err(ApiError::ConfirmationRequired {
        bot_url: bot_url(state, &id).await,
        id,
        expires_in: TTL_SECS,
    })
}

/// Пропускает опасное действие, только если запрос несёт одобренное и ещё не использованное подтверждение этого же действия
/// от этого же пользователя и сессии. Иначе заводит новый запрос (или возвращает ожидающий) — ошибка `428`.
pub async fn require(
    state: &AppState,
    headers: &HeaderMap,
    user_id: i64,
    session_token: &str,
    action: ConfirmAction,
) -> Result<(), ApiError> {
    let session = token_hash(session_token);
    let presented = headers
        .get(HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|id| valid_id(id));
    if let Some(id) = presented {
        let k = key(state, id);
        let mut redis = state.redis.clone();
        if let Some((r, ttl)) = load(&mut redis, &k).await?
            && r.user_id == user_id
            && r.session == session
            && r.action == action
        {
            match r.decision {
                ConfirmDecision::Approved => {
                    // одноразовое: из двух одновременных повторов пройдёт только тот, кто удалил запись
                    let removed: i64 = redis::cmd("DEL")
                        .arg(&k)
                        .query_async(&mut redis)
                        .await
                        .map_err(ApiError::internal)?;
                    if removed == 1 {
                        return Ok(());
                    }
                }
                ConfirmDecision::Pending => {
                    return Err(ApiError::ConfirmationRequired {
                        id: id.to_string(),
                        bot_url: bot_url(state, id).await,
                        expires_in: ttl,
                    });
                }
                ConfirmDecision::Denied => {}
            }
        }
    }
    create(state, headers, user_id, session, action).await
}

/// Запрос подтверждения своего пользователя. Чужой, истёкший и использованный — `404`.
pub async fn get(state: &AppState, user_id: i64, id: &str) -> Result<Confirmation, ApiError> {
    let missing = || ApiError::NotFound("confirmation not found".into());
    if !valid_id(id) {
        return Err(missing());
    }
    let mut redis = state.redis.clone();
    match load(&mut redis, &key(state, id)).await? {
        Some((r, ttl)) if r.user_id == user_id => Ok(view(id, &r, ttl)),
        _ => Err(missing()),
    }
}

/// Решение по запросу. Решённый запрос не меняется: повтор и второе нажатие возвращают уже принятое решение.
pub async fn decide(
    state: &AppState,
    user_id: i64,
    id: &str,
    approve: bool,
) -> Result<Confirmation, ApiError> {
    let current = get(state, user_id, id).await?;
    if current.decision != ConfirmDecision::Pending {
        return Ok(current);
    }
    let k = key(state, id);
    let mut redis = state.redis.clone();
    let Some((mut r, ttl)) = load(&mut redis, &k).await? else {
        return Err(ApiError::NotFound("confirmation not found".into()));
    };
    r.decision = if approve {
        ConfirmDecision::Approved
    } else {
        ConfirmDecision::Denied
    };
    let body = serde_json::to_string(&r).map_err(ApiError::internal)?;
    // XX KEEPTTL: запись не воскрешается, если истекла между чтением и записью, и срок не продлевается
    let _: Option<String> = redis::cmd("SET")
        .arg(&k)
        .arg(body)
        .arg("XX")
        .arg("KEEPTTL")
        .query_async(&mut redis)
        .await
        .map_err(ApiError::internal)?;
    Ok(view(id, &r, ttl))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_base32_of_fixed_length_and_unique() {
        let a = new_id().unwrap();
        let b = new_id().unwrap();
        assert!(valid_id(&a) && valid_id(&b));
        assert_ne!(a, b);
        assert!(!valid_id("short"));
        assert!(!valid_id(&"A".repeat(ID_LEN)));
    }

    #[test]
    fn device_is_readable() {
        let chrome = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36";
        assert_eq!(device_of(chrome), "Chrome, Windows");
        let safari = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
        assert_eq!(device_of(safari), "Safari, iPhone");
        assert_eq!(device_of(""), "");
    }
}
