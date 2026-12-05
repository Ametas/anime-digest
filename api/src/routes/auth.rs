//! Вход пользователя на сайт: виджет Telegram Login → серверная сессия (`docs/web-design.md`, §6.4–6.4а).
//!
//! Виджет работает в режиме `data-auth-url`: после подтверждения в Telegram браузер переходит на
//! `GET /v1/auth/telegram/callback` с подписанными полями в строке запроса. Режим `data-onauth` не годится:
//! скрипт виджета вызывает в нём `eval`, а CSP страницы входа запрещает `unsafe-eval`.
//!
//! Чтобы чужая ссылка не вошла в аккаунт злоумышленника в браузере жертвы (login CSRF), страница входа
//! сначала берёт `GET /v1/auth/telegram/widget`: ответ ставит cookie `__Host-login` со случайной меткой и
//! отдаёт ту же метку странице, а она добавляет её в `auth-url`. Callback принимает вход, только если метка
//! из строки запроса совпала с cookie этого же браузера.

use std::collections::BTreeMap;

use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use serde::Serialize;
use subtle::ConstantTimeEq;
use utoipa::ToSchema;

use crate::{
    auth::{
        session::{self, IDLE_TTL_SECS},
        telegram_login,
        web::{self, LOGIN_STATE_COOKIE, SESSION_COOKIE},
    },
    error::{ApiError, Problem},
    services::users,
    state::AppState,
};

/// Сколько живёт метка начатого входа (сек): времени на подтверждение в Telegram.
pub(super) const LOGIN_STATE_TTL_SECS: i64 = 600;
/// Лимит входа с одного адреса в минуту (и для выдачи метки, и для callback).
pub(super) const LOGIN_PER_MIN: u32 = 30;
/// Сколько помним имя бота из `getMe` (сек).
const BOT_NAME_TTL_SECS: i64 = 3600;
/// Страница входа и куда вести после успеха: пути сайта, не настраиваются и не берутся из запроса (нет открытого редиректа).
const LOGIN_PAGE: &str = "/login.html";
const HOME_PAGE: &str = "/";

/// Всё, что нужно странице входа, чтобы показать виджет.
#[derive(Debug, Serialize, ToSchema)]
pub struct WidgetConfig {
    /// Имя бота (без `@`) для `data-telegram-login`; API берёт его у Telegram (`getMe`).
    pub bot_username: String,
    /// Метка начатого входа: добавляется в `data-auth-url` как `?state=`. Такая же лежит в cookie `__Host-login`.
    pub state: String,
}

fn hub_token(state: &AppState) -> Result<&str, ApiError> {
    state
        .config
        .web
        .hub_bot_token
        .as_deref()
        .ok_or_else(|| ApiError::NotFound("web login is not configured".into()))
}

/// Имя бота по токену: из Redis, иначе `getMe`. Токен в адрес запроса попадает по правилам Bot API,
/// поэтому ошибки `reqwest` чистим от URL, прежде чем писать в журнал.
pub(super) async fn bot_username(state: &AppState, token: &str) -> Result<String, ApiError> {
    let key = format!(
        "{}web:bot-username:{}",
        state.config.rate.prefix,
        &session::token_hash(token)[..16]
    );
    let mut redis = state.redis.clone();
    if let Ok(Some(name)) = redis::cmd("GET")
        .arg(&key)
        .query_async::<Option<String>>(&mut redis)
        .await
    {
        return Ok(name);
    }
    let unavailable = || ApiError::SourceUnavailable("Telegram is unavailable".into());
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(ApiError::internal)?;
    let url = format!("{}/bot{token}/getMe", state.config.web.telegram_api_url);
    let body: serde_json::Value = async {
        client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }
    .await
    .map_err(|err: reqwest::Error| {
        tracing::warn!(error = %err.without_url(), "telegram getMe failed");
        unavailable()
    })?;
    let name = body["result"]["username"]
        .as_str()
        .filter(|n| !n.is_empty())
        .ok_or_else(unavailable)?
        .to_string();
    let _ = redis::cmd("SET")
        .arg(&key)
        .arg(&name)
        .arg("EX")
        .arg(BOT_NAME_TTL_SECS)
        .query_async::<()>(&mut redis)
        .await;
    Ok(name)
}

/// Настройки виджета для страницы входа и метка начатого входа (ставится в cookie `__Host-login`).
#[utoipa::path(
    get,
    path = "/v1/auth/telegram/widget",
    tag = "auth",
    security(),
    responses(
        (status = 200, body = WidgetConfig),
        (status = 404, description = "Вход с сайта не настроен (нет токена бота хаба)", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Telegram не ответил на getMe", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn widget(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let token = hub_token(&state)?;
    state
        .limiter
        .check("login", &web::client_ip(&headers), LOGIN_PER_MIN)
        .await?;
    let username = bot_username(&state, token).await?;
    let nonce = session::new_token()?;
    Ok((
        AppendHeaders([
            (
                header::SET_COOKIE,
                web::set_cookie(LOGIN_STATE_COOKIE, &nonce, LOGIN_STATE_TTL_SECS),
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

/// Разбор возврата из Telegram. `Err` — короткий код причины для страницы входа.
async fn sign_in(
    state: &AppState,
    headers: &HeaderMap,
    mut params: BTreeMap<String, String>,
) -> Result<String, &'static str> {
    let token = state
        .config
        .web
        .hub_bot_token
        .as_deref()
        .ok_or("disabled")?;
    state
        .limiter
        .check("login", &web::client_ip(headers), LOGIN_PER_MIN)
        .await
        .map_err(|_| "rate")?;

    // Наша метка не входит в подпись Telegram: убираем её до проверки и сверяем с cookie этого браузера.
    let from_url = params.remove("state").unwrap_or_default();
    let from_cookie = web::cookie_value(headers, LOGIN_STATE_COOKIE).unwrap_or_default();
    let same = !from_url.is_empty()
        && from_url.len() == from_cookie.len()
        && bool::from(from_url.as_bytes().ct_eq(from_cookie.as_bytes()));
    if !same {
        return Err("state");
    }

    let now = chrono::Utc::now().timestamp();
    let login = telegram_login::verify(token, &params, now).map_err(|e| e.code())?;

    let sessions = state.sessions();
    // Одна подпись — один вход: повтор (в том числе из истории браузера) отклоняется.
    if !sessions
        .mark_login_seen(&login.hash)
        .await
        .map_err(|_| "internal")?
    {
        return Err("replay");
    }
    let (user_id, _) = users::ensure(&state.db, login.telegram_id, None)
        .await
        .map_err(|err| match err {
            // заблокированному вход закрыт: страница входа покажет «вход отключён для этого аккаунта»
            ApiError::AccountBlocked => "disabled",
            err => {
                tracing::error!(error = %err, "ensure user on web login");
                "internal"
            }
        })?;
    sessions
        .create(user_id, login.telegram_id)
        .await
        .map_err(|_| "internal")
}

pub(super) fn redirect(to: &str, cookies: Vec<String>) -> Response {
    (
        StatusCode::SEE_OTHER,
        AppendHeaders(
            [
                (header::LOCATION, to.to_string()),
                (header::CACHE_CONTROL, "no-store".to_string()),
            ]
            .into_iter()
            .chain(cookies.into_iter().map(|c| (header::SET_COOKIE, c))),
        ),
    )
        .into_response()
}

/// Возврат из виджета Telegram: проверяет метку, подпись и свежесть, заводит сессию и ведёт на главную.
/// При любой ошибке — на страницу входа с кодом причины в `?error=`; подробностей наружу нет.
#[utoipa::path(
    get,
    path = "/v1/auth/telegram/callback",
    tag = "auth",
    security(),
    params(
        ("state" = String, Query, description = "Метка из /v1/auth/telegram/widget; должна совпасть с cookie `__Host-login`"),
        ("id" = i64, Query, description = "Поля виджета Telegram (id, first_name, username, photo_url, auth_date, hash) передаются как есть"),
    ),
    responses(
        (status = 303, description = "Успех: `Location: /` и cookie `__Host-session`. Ошибка: `Location: /login.html?error=<код>`; коды: state, signature, expired, replay, malformed, rate, disabled, internal"),
    )
)]
pub async fn callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<BTreeMap<String, String>>,
) -> Response {
    let clear_state = web::clear_cookie(LOGIN_STATE_COOKIE);
    match sign_in(&state, &headers, params).await {
        Ok(token) => redirect(
            HOME_PAGE,
            vec![
                web::set_cookie(SESSION_COOKIE, &token, IDLE_TTL_SECS),
                clear_state,
            ],
        ),
        Err(code) => {
            tracing::info!(code, "web login rejected");
            redirect(&format!("{LOGIN_PAGE}?error={code}"), vec![clear_state])
        }
    }
}

pub(super) fn no_content(cookie: String) -> Response {
    (
        StatusCode::NO_CONTENT,
        AppendHeaders([(header::SET_COOKIE, cookie)]),
    )
        .into_response()
}

/// Выход: отзывает текущую сессию и стирает cookie. Без сессии тоже 204.
#[utoipa::path(
    post,
    path = "/v1/auth/logout",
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
    if let Some(token) = web::cookie_value(&headers, SESSION_COOKIE) {
        state.sessions().revoke(token).await?;
    }
    Ok(no_content(web::clear_cookie(SESSION_COOKIE)))
}

/// Выйти на всех устройствах: отзывает все сессии пользователя.
#[utoipa::path(
    post,
    path = "/v1/auth/logout-all",
    tag = "auth",
    security(),
    responses(
        (status = 204, description = "Все сессии пользователя отозваны"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn logout_all(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    let token = web::cookie_value(&headers, SESSION_COOKIE).ok_or(ApiError::Unauthorized)?;
    let sessions = state.sessions();
    let current = sessions
        .resolve(token)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    sessions.revoke_all(current.user_id).await?;
    Ok(no_content(web::clear_cookie(SESSION_COOKIE)))
}

/// Вход-заглушка для разработки интерфейса: виджет не работает на `localhost` (BotFather принимает только домен).
/// Включается `WEB_DEV_LOGIN_TELEGRAM_ID` и работает только для запросов на loopback-адрес; иначе маршрута «нет».
/// В контракт (OpenAPI) и в Caddy не входит.
pub async fn dev_login(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let telegram_id = state
        .config
        .web
        .dev_login_telegram_id
        .filter(|_| web::is_loopback_host(&headers))
        .ok_or_else(|| ApiError::NotFound("route not found".into()))?;
    web::check_csrf(&Method::POST, &headers)?;
    let (user_id, _) = users::ensure(&state.db, telegram_id, None).await?;
    let token = state.sessions().create(user_id, telegram_id).await?;
    Ok(no_content(web::set_cookie(
        SESSION_COOKIE,
        &token,
        IDLE_TTL_SECS,
    )))
}
