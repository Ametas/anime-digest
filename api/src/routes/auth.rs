//! Вход пользователя на сайт через Telegram без виджета и без всплывающего окна (`docs/web-design.md`, §6.4–6.4а).
//!
//! Страница входа уводит браузер в той же вкладке на `https://oauth.telegram.org/auth?bot_id=…&origin=…&return_to=…`
//! (тот же протокол, что у виджета, но без скрипта Telegram и iframe на нашей странице). После подтверждения Telegram
//! возвращает на `return_to#tgAuthResult=<base64 JSON>`: подписанные поля приходят во фрагменте, на сервер и в журналы
//! они не попадают. Страница достаёт их и присылает в `POST /v1/auth/telegram/login`.
//!
//! Чтобы чужая ссылка не вошла в аккаунт злоумышленника в браузере жертвы (login CSRF), страница сначала берёт
//! `GET /v1/auth/telegram/config`: ответ ставит cookie `__Host-login` со случайной меткой и отдаёт её же странице,
//! а та держит метку в `sessionStorage` и присылает вместе с полями. Вход принимается, только если метка из тела
//! совпала с cookie этого же браузера.

use std::collections::BTreeMap;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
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

/// Что нужно странице входа, чтобы отправить человека в Telegram.
#[derive(Debug, Serialize, ToSchema)]
pub struct TelegramLoginConfig {
    /// Числовой id бота хаба (часть токена до `:`): параметр `bot_id` адреса `oauth.telegram.org/auth`.
    pub bot_id: String,
    /// Метка начатого входа; такая же лежит в cookie `__Host-login`. Страница присылает её обратно с полями Telegram.
    pub state: String,
}

/// Значение поля входа, как его присылает Telegram: строка (`first_name`, `hash`) или целое число (`id`, `auth_date`).
/// Только для описания контракта: тело разбирается как JSON и проверяется в [`login_fields`].
#[derive(Debug, ToSchema)]
#[serde(untagged)]
#[allow(dead_code)]
pub enum TelegramFieldValue {
    Text(String),
    Int(i64),
}

/// Поля, которые Telegram вернул во фрагменте `#tgAuthResult`, и метка начатого входа.
#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramLoginBody {
    /// Метка из `/v1/auth/telegram/config`: должна совпасть с cookie `__Host-login`.
    pub state: String,
    /// Поля как есть (`id`, `first_name`, `username`, `photo_url`, `auth_date`, `hash`): подпись покрывает все присланные.
    #[schema(value_type = std::collections::HashMap<String, TelegramFieldValue>)]
    pub fields: BTreeMap<String, serde_json::Value>,
}

/// Числовой id бота из токена (`123456:ABC…` → `123456`).
pub(super) fn bot_id(token: &str) -> Option<String> {
    let id = token.split(':').next()?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then(|| id.to_string())
}

/// Поля Telegram из JSON в строки для проверки подписи: строки как есть, целые числа в десятичном виде. Остальное — не наше.
pub(super) fn login_fields(
    raw: BTreeMap<String, serde_json::Value>,
) -> Option<BTreeMap<String, String>> {
    if raw.len() > 20 {
        return None;
    }
    raw.into_iter()
        .map(|(k, v)| {
            let text = match v {
                serde_json::Value::String(s) if s.len() <= 1024 => s,
                serde_json::Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string(),
                _ => return None,
            };
            (k.len() <= 64).then_some((k, text))
        })
        .collect()
}

/// Данные для кнопки «Войти через Telegram» и метка начатого входа (ставится в cookie `__Host-login`).
#[utoipa::path(
    get,
    path = "/v1/auth/telegram/config",
    tag = "auth",
    security(),
    responses(
        (status = 200, body = TelegramLoginConfig),
        (status = 404, description = "Вход с сайта не настроен (нет токена бота хаба)", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn login_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let id = bot_id(hub_token(&state)?)
        .ok_or_else(|| ApiError::NotFound("web login is not configured".into()))?;
    state
        .limiter
        .check("login", &web::client_ip(&headers), LOGIN_PER_MIN)
        .await?;
    let nonce = session::new_token()?;
    Ok((
        AppendHeaders([
            (
                header::SET_COOKIE,
                web::set_cookie(LOGIN_STATE_COOKIE, &nonce, LOGIN_STATE_TTL_SECS),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ]),
        Json(TelegramLoginConfig {
            bot_id: id,
            state: nonce,
        }),
    )
        .into_response())
}

/// Две строки равны, сравнение за постоянное время.
fn same_secret(a: &str, b: &str) -> bool {
    !a.is_empty() && a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// Разбор возврата из Telegram. `Err` — причина отказа для страницы входа.
async fn sign_in(
    state: &AppState,
    headers: &HeaderMap,
    body: TelegramLoginBody,
) -> Result<String, ApiError> {
    let rejected = |reason| ApiError::LoginRejected { reason };
    let token = hub_token(state).map_err(|_| rejected("disabled"))?;
    state
        .limiter
        .check("login", &web::client_ip(headers), LOGIN_PER_MIN)
        .await?;

    let from_cookie = web::cookie_value(headers, LOGIN_STATE_COOKIE).unwrap_or_default();
    if !same_secret(&body.state, from_cookie) {
        return Err(rejected("state"));
    }
    let fields = login_fields(body.fields).ok_or_else(|| rejected("malformed"))?;
    let now = chrono::Utc::now().timestamp();
    let login = telegram_login::verify(token, &fields, now).map_err(|e| rejected(e.code()))?;

    let sessions = state.sessions();
    // Одна подпись — один вход: повтор (в том числе из истории браузера) отклоняется.
    if !sessions.mark_login_seen(&login.hash).await? {
        return Err(rejected("replay"));
    }
    let (user_id, _) = users::ensure(&state.db, login.telegram_id, None)
        .await
        .map_err(|err| match err {
            // заблокированному вход закрыт: страница покажет «вход отключён для этого аккаунта»
            ApiError::AccountBlocked => rejected("disabled"),
            err => err,
        })?;
    sessions.create(user_id, login.telegram_id).await
}

/// Вход: проверяет метку, подпись и свежесть полей Telegram, заводит сессию и ставит cookie `__Host-session`.
/// Отказ — `401 login_rejected` с причиной в `extra.reason`: `state`, `signature`, `expired`, `replay`, `malformed`, `disabled`.
#[utoipa::path(
    post,
    path = "/v1/auth/telegram/login",
    tag = "auth",
    security(),
    request_body = TelegramLoginBody,
    responses(
        (status = 204, description = "Вход выполнен: cookie `__Host-session`, метка входа стёрта"),
        (status = 401, description = "Вход отклонён; `code = login_rejected`, причина в `extra.reason`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TelegramLoginBody>,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    let result = sign_in(&state, &headers, body).await;
    let token = match result {
        Ok(token) => token,
        Err(err) => {
            if let ApiError::LoginRejected { reason } = &err {
                tracing::info!(reason, "web login rejected");
            }
            return Err(err);
        }
    };
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([
            (
                header::SET_COOKIE,
                web::set_cookie(SESSION_COOKIE, &token, IDLE_TTL_SECS),
            ),
            (header::SET_COOKIE, web::clear_cookie(LOGIN_STATE_COOKIE)),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ]),
    )
        .into_response())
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
