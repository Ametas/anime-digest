//! Вход администратора: виджет Telegram Login бота модерации → админская сессия (`docs/web-design.md`, §6.3–6.4).
//!
//! Администратор — создатель или администратор чата модерации (`MODERATION_CHAT_ID`): так же решает бот модерации, кто вправе выносить
//! вердикты, новых таблиц и ролей нет. Подпись виджета проверяется токеном бота модерации, членство — `getChatMember` тем же токеном.
//! Посторонний с настоящей подписью Telegram получает ту же ошибку, что и при неверной подписи: страница входа не говорит, что здесь админка.
//! Сессия — отдельное хранилище (`admin:` в Redis), cookie `__Host-admin` (`SameSite=Strict`), простой 30 минут, предел 8 часов.

use std::collections::BTreeMap;

use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use subtle::ConstantTimeEq;

use super::auth::{
    LOGIN_PER_MIN, LOGIN_STATE_TTL_SECS, WidgetConfig, bot_username, no_content, redirect,
};
use crate::{
    auth::{
        session::{self, ADMIN_ABSOLUTE_TTL_SECS},
        telegram_login,
        web::{self, ADMIN_COOKIE, ADMIN_LOGIN_STATE_COOKIE},
    },
    error::{ApiError, Problem},
    state::AppState,
};

/// Страница входа админки и куда вести после успеха (пути хоста админки, из запроса не берутся).
const LOGIN_PAGE: &str = "/login/";
const HOME_PAGE: &str = "/";

fn moderation_token(state: &AppState) -> Result<&str, ApiError> {
    state
        .config
        .web
        .moderation_bot_token
        .as_deref()
        .filter(|_| state.config.web.moderation_chat_id.is_some())
        .ok_or_else(|| ApiError::NotFound("admin login is not configured".into()))
}

/// Настройки виджета админки и метка начатого входа (cookie `__Host-admin-login`).
#[utoipa::path(
    get,
    path = "/v1/auth/admin/widget",
    operation_id = "admin_widget",
    tag = "auth",
    security(),
    responses(
        (status = 200, body = WidgetConfig),
        (status = 404, description = "Вход в админку не настроен (нет токена бота модерации или чата модерации)", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Telegram не ответил на getMe", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn widget(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let token = moderation_token(&state)?;
    state
        .limiter
        .check("admin-login", &web::client_ip(&headers), LOGIN_PER_MIN)
        .await?;
    let username = bot_username(&state, token).await?;
    let nonce = session::new_token()?;
    Ok((
        AppendHeaders([
            (
                header::SET_COOKIE,
                web::set_cookie(ADMIN_LOGIN_STATE_COOKIE, &nonce, LOGIN_STATE_TTL_SECS),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ]),
        Json(WidgetConfig {
            bot_username: username,
            state: nonce,
        }),
    )
        .into_response())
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

/// Разбор возврата из Telegram. `Err` — короткий код причины для страницы входа.
async fn sign_in(
    state: &AppState,
    headers: &HeaderMap,
    mut params: BTreeMap<String, String>,
) -> Result<String, &'static str> {
    let token = moderation_token(state).map_err(|_| "disabled")?;
    state
        .limiter
        .check("admin-login", &web::client_ip(headers), LOGIN_PER_MIN)
        .await
        .map_err(|_| "rate")?;
    let from_url = params.remove("state").unwrap_or_default();
    let from_cookie = web::cookie_value(headers, ADMIN_LOGIN_STATE_COOKIE).unwrap_or_default();
    let same = !from_url.is_empty()
        && from_url.len() == from_cookie.len()
        && bool::from(from_url.as_bytes().ct_eq(from_cookie.as_bytes()));
    if !same {
        return Err("state");
    }
    let now = chrono::Utc::now().timestamp();
    let login = telegram_login::verify(token, &params, now).map_err(|e| e.code())?;
    let sessions = state.admin_sessions();
    if !sessions
        .mark_login_seen(&login.hash)
        .await
        .map_err(|_| "internal")?
    {
        return Err("replay");
    }
    // Не администратор получает тот же код, что и при неверной подписи: страница не подтверждает существование админки.
    if !is_moderation_admin(state, token, login.telegram_id).await {
        tracing::info!(
            telegram_id = login.telegram_id,
            "admin login by a non-admin"
        );
        return Err("signature");
    }
    sessions
        .create(0, login.telegram_id)
        .await
        .map_err(|_| "internal")
}

/// Успех входа: страница с мгновенным переходом на главную. Не `303`: строгий `SameSite` не отправляет cookie на запрос, который
/// продолжает переход из чужого сайта (Telegram); переход со страницы самой админки — свой.
fn entered(cookies: Vec<String>) -> Response {
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><meta http-equiv=\"refresh\" content=\"0;url={HOME_PAGE}\"><title></title>"
    );
    (
        StatusCode::OK,
        AppendHeaders(
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
                (header::CACHE_CONTROL, "no-store".to_string()),
                (
                    header::CONTENT_SECURITY_POLICY,
                    "default-src 'none'".to_string(),
                ),
            ]
            .into_iter()
            .chain(cookies.into_iter().map(|c| (header::SET_COOKIE, c))),
        ),
        page,
    )
        .into_response()
}

/// Возврат из виджета Telegram: проверяет метку, подпись, свежесть и членство в чате модерации, заводит админскую сессию.
/// Ошибка — `303` на страницу входа с кодом в `?error=`; подробностей наружу нет.
#[utoipa::path(
    get,
    path = "/v1/auth/admin/callback",
    operation_id = "admin_callback",
    tag = "auth",
    security(),
    params(
        ("state" = String, Query, description = "Метка из /v1/auth/admin/widget; должна совпасть с cookie `__Host-admin-login`"),
        ("id" = i64, Query, description = "Поля виджета Telegram (id, first_name, username, photo_url, auth_date, hash) передаются как есть"),
    ),
    responses(
        (status = 200, description = "Успех: cookie `__Host-admin` и страница с переходом на главную. Ошибка: `303` на `/login/?error=<код>`; коды: state, signature, expired, replay, malformed, rate, disabled, internal"),
    )
)]
pub async fn callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<BTreeMap<String, String>>,
) -> Response {
    let clear_state = web::clear_cookie(ADMIN_LOGIN_STATE_COOKIE);
    match sign_in(&state, &headers, params).await {
        Ok(token) => entered(vec![
            web::set_cookie_strict(ADMIN_COOKIE, &token, ADMIN_ABSOLUTE_TTL_SECS),
            clear_state,
        ]),
        Err(code) => {
            tracing::info!(code, "admin login rejected");
            redirect(&format!("{LOGIN_PAGE}?error={code}"), vec![clear_state])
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
