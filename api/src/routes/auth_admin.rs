//! Доступ администратора на том же сайте: после обычного входа через Telegram (`__Host-session`) администратор «повышает» сессию до
//! админской (`__Host-admin`), и только тогда Caddy отдаёт ему код админки и админский API (`docs/web-design.md`, §6.3–6.4).
//!
//! Администратор — создатель или администратор чата модерации (`MODERATION_CHAT_ID`): так же решает бот модерации, кто вправе выносить
//! вердикты, ролей в БД нет. Членство проверяет `getChatMember` токеном бота модерации. Входа в Telegram у админа отдельного нет: личность
//! доказана сессией сайта. Сессию админки открывают двумя равноправными способами: подтверждением сессией сайта (`session`) или
//! passkey (`passkey.rs`, подтверждение пользователя обязательно). Passkey — альтернатива, а не замок: наличие ключей первый способ не закрывает.
//! Посторонний на любой вопрос о доступе получает 404: сайт не подтверждает, что в нём есть админка.
//! Админская сессия — отдельное хранилище (`admin:` в Redis), cookie `__Host-admin` (`SameSite=Strict`), простой 30 минут, предел 8 часов.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, StatusCode},
    response::{AppendHeaders, IntoResponse, Response},
};

use super::auth::no_content;
use crate::{
    auth::{
        AdminStatus,
        session::{ADMIN_ABSOLUTE_TTL_SECS, Session},
        web::{self, ADMIN_COOKIE, SESSION_COOKIE},
    },
    error::{ApiError, Problem},
    state::AppState,
};

/// Сколько помним «это администратор» (сек): положительный ответ дольше, отрицательный короче, чтобы новый админ не ждал.
const ADMIN_CHECK_TTL_SECS: i64 = 300;
const NOT_ADMIN_CHECK_TTL_SECS: i64 = 60;

fn not_found() -> ApiError {
    ApiError::NotFound("not found".into())
}

fn moderation_token(state: &AppState) -> Result<&str, ApiError> {
    state
        .config
        .web
        .moderation_bot_token
        .as_deref()
        .filter(|_| state.config.web.moderation_chat_id.is_some())
        .ok_or_else(not_found)
}

fn admin_key(state: &AppState, telegram_id: i64) -> String {
    format!("{}admin:is:{telegram_id}", state.config.rate.prefix)
}

/// Недавний ответ «администратор ли человек» из Redis; `None` — его нет, спросить можно только Telegram.
async fn known_admin(state: &AppState, telegram_id: i64) -> Option<bool> {
    let cached: Option<String> = redis::cmd("GET")
        .arg(admin_key(state, telegram_id))
        .query_async(&mut state.redis.clone())
        .await
        .ok()?;
    cached.map(|v| v == "1")
}

/// Администратор ли человек: `getChatMember` с кешем в Redis. `fresh` пропускает кеш (при повышении сессии проверка всегда свежая).
pub(super) async fn is_admin(state: &AppState, telegram_id: i64, fresh: bool) -> bool {
    let Ok(token) = moderation_token(state) else {
        return false;
    };
    if !fresh && let Some(known) = known_admin(state, telegram_id).await {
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

/// Администратор, вошедший на сайт: сессия сайта (пользователь и Telegram id). Не вошёл или не администратор — 404.
pub(super) async fn site_admin(
    state: &AppState,
    headers: &HeaderMap,
    fresh: bool,
) -> Result<Session, ApiError> {
    let token = web::cookie_value(headers, SESSION_COOKIE).ok_or_else(not_found)?;
    let session = state
        .sessions()
        .resolve(token)
        .await?
        .ok_or_else(not_found)?;
    if !is_admin(state, session.telegram_id, fresh).await {
        return Err(not_found());
    }
    Ok(session)
}

/// Заводит админскую сессию и отвечает `204` с cookie `__Host-admin`.
pub(super) async fn open_admin_session(
    state: &AppState,
    admin: &Session,
) -> Result<Response, ApiError> {
    // Сессия привязана к пользователю: блокировка и «выйти везде» закрывают и её.
    let token = state
        .admin_sessions()
        .create(admin.user_id, admin.telegram_id)
        .await?;
    tracing::info!(telegram_id = admin.telegram_id, "admin session opened");
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([
            (
                axum::http::header::SET_COOKIE,
                web::set_cookie_strict(ADMIN_COOKIE, &token, ADMIN_ABSOLUTE_TTL_SECS),
            ),
            (axum::http::header::CACHE_CONTROL, "no-store".to_string()),
        ]),
    )
        .into_response())
}

/// Что нужно сайту, чтобы показать вход в админку. Не администратору (и не вошедшему) — 404.
#[utoipa::path(
    get,
    path = "/v1/auth/access/status",
    operation_id = "admin_status",
    tag = "auth",
    security(),
    responses(
        (status = 200, body = AdminStatus),
        (status = 404, description = "Не вошёл, не администратор или вход в админку не настроен", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let admin = site_admin(&state, &headers, false).await?;
    Ok((
        AppendHeaders([(axum::http::header::CACHE_CONTROL, "no-store")]),
        Json(admin_state(&state, &headers, admin.telegram_id).await?),
    )
        .into_response())
}

async fn admin_state(
    state: &AppState,
    headers: &HeaderMap,
    telegram_id: i64,
) -> Result<AdminStatus, ApiError> {
    let passkeys = super::passkey::count(state, telegram_id).await?;
    let elevated = match web::cookie_value(headers, ADMIN_COOKIE) {
        Some(token) => state.admin_sessions().peek(token).await?.is_some(),
        None => false,
    };
    Ok(AdminStatus { passkeys, elevated })
}

/// Состояние доступа для первого ответа сайту, без похода в Telegram: он может отвечать секунды, а профиля ждёт весь экран. Внешний `None` — ответа под
/// рукой нет (сайт спросит `status` отдельно), внутренний — точно не администратор.
pub(super) async fn status_at_hand(
    state: &AppState,
    headers: &HeaderMap,
    telegram_id: i64,
) -> Result<Option<Option<AdminStatus>>, ApiError> {
    if moderation_token(state).is_err() {
        return Ok(Some(None));
    }
    Ok(match known_admin(state, telegram_id).await {
        None => None,
        Some(false) => Some(None),
        Some(true) => Some(Some(admin_state(state, headers, telegram_id).await?)),
    })
}

/// Повышение сессии подтверждением сайтовой сессии администратора. Альтернатива входу по passkey: наличие ключей этот способ не закрывает.
#[utoipa::path(
    post,
    path = "/v1/auth/access/session",
    operation_id = "admin_session",
    tag = "auth",
    security(),
    responses(
        (status = 204, description = "Админская сессия открыта: cookie `__Host-admin`"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Не вошёл, не администратор или вход в админку не настроен", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn session(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    state
        .limiter
        .check("admin-login", &web::client_ip(&headers), 30)
        .await?;
    let admin = site_admin(&state, &headers, true).await?;
    open_admin_session(&state, &admin).await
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

/// Проверка для `forward_auth` Caddy: `204` только для действующей админской сессии, `404` во всех остальных случаях. Не 401 и не редирект:
/// посторонний не должен узнать, что здесь админка. Каждая проверка продлевает простой сессии.
#[utoipa::path(
    get,
    path = "/v1/auth/admin/verify",
    operation_id = "admin_verify",
    tag = "auth",
    security(),
    responses(
        (status = 204, description = "Действующая админская сессия"),
        (status = 404, description = "Нет сессии, она истекла или это не администратор", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn verify(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let not_found = || ApiError::NotFound("not found".into());
    let token = web::cookie_value(&headers, ADMIN_COOKIE).ok_or_else(not_found)?;
    let session = state
        .admin_sessions()
        .resolve(token)
        .await?
        .ok_or_else(not_found)?;
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([
            ("x-admin-id", session.telegram_id.to_string()),
            ("cache-control", "no-store".to_string()),
        ]),
    )
        .into_response())
}

/// Выход администратора: отзывает сессию и стирает cookie. Без сессии тоже 204.
#[utoipa::path(
    post,
    path = "/v1/auth/admin/logout",
    operation_id = "admin_logout",
    tag = "auth",
    security(),
    responses(
        (status = 204, description = "Сессия отозвана, cookie стёрта"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    if let Some(token) = web::cookie_value(&headers, ADMIN_COOKIE) {
        state.admin_sessions().revoke(token).await?;
    }
    Ok(no_content(web::clear_cookie_strict(ADMIN_COOKIE)))
}
