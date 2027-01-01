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
        session::ADMIN_ABSOLUTE_TTL_SECS,
        web::{self, ADMIN_COOKIE, SESSION_COOKIE},
    },
    error::{ApiError, Problem},
    services::moderators,
    state::AppState,
};

fn not_found() -> ApiError {
    ApiError::NotFound("not found".into())
}

/// Администратор, вошедший на сайт.
pub(super) struct SiteAdmin {
    pub user_id: i64,
    pub telegram_id: i64,
}

/// Администратор по сессии сайта. Не вошёл, не привязал Telegram или не администратор — 404.
pub(super) async fn site_admin(
    state: &AppState,
    headers: &HeaderMap,
    fresh: bool,
) -> Result<SiteAdmin, ApiError> {
    let token = web::cookie_value(headers, SESSION_COOKIE).ok_or_else(not_found)?;
    let session = state
        .sessions()
        .resolve(token)
        .await?
        .ok_or_else(not_found)?;
    let telegram_id = session.telegram_id.ok_or_else(not_found)?;
    if !moderators::is_admin(state, telegram_id, fresh).await {
        return Err(not_found());
    }
    Ok(SiteAdmin {
        user_id: session.user_id,
        telegram_id,
    })
}

/// Заводит админскую сессию и отвечает `204` с cookie `__Host-admin`.
pub(super) async fn open_admin_session(
    state: &AppState,
    admin: &SiteAdmin,
) -> Result<Response, ApiError> {
    // Сессия привязана к пользователю: блокировка и «выйти везде» закрывают и её.
    let token = state
        .admin_sessions()
        .create(admin.user_id, Some(admin.telegram_id))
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
    telegram_id: Option<i64>,
) -> Result<Option<Option<AdminStatus>>, ApiError> {
    let Some(telegram_id) = telegram_id.filter(|_| moderators::configured(state)) else {
        return Ok(Some(None));
    };
    Ok(match moderators::known(state, telegram_id).await {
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
    let telegram_id = session.telegram_id.ok_or_else(not_found)?;
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([
            ("x-admin-id", telegram_id.to_string()),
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
