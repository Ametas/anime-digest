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
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use utoipa::ToSchema;

use crate::{
    auth::{
        init_data,
        session::{self, IDLE_TTL_SECS},
        telegram_login,
        web::{self, LOGIN_STATE_COOKIE, SESSION_COOKIE},
    },
    error::{ApiError, Problem},
    services::{
        catalog::language::Lang,
        users,
        visits::{self, actions::guest_of},
    },
    state::AppState,
};

/// Сколько живёт метка начатого входа (сек): времени на подтверждение в Telegram.
pub(super) const LOGIN_STATE_TTL_SECS: i64 = 600;
/// Лимит входа с одного адреса в минуту (и для выдачи метки, и для callback).
pub(super) const LOGIN_PER_MIN: u32 = 30;

fn hub_token(state: &AppState) -> Result<&str, ApiError> {
    state
        .config
        .web
        .hub_bot_token
        .as_deref()
        .ok_or_else(|| ApiError::NotFound("web login is not configured".into()))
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
    /// Язык страницы, с которой входят: достаётся новому аккаунту. У того, кто уже есть, язык не меняется.
    #[serde(default)]
    pub language: Lang,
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
pub(super) fn same_secret(a: &str, b: &str) -> bool {
    !a.is_empty() && a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// Проверка возврата из Telegram: метка, подпись, свежесть. `Err` — причина отказа для страницы входа.
fn confirmed(
    state: &AppState,
    headers: &HeaderMap,
    body: TelegramLoginBody,
) -> Result<telegram_login::TelegramLogin, ApiError> {
    let rejected = |reason| ApiError::LoginRejected { reason };
    let token = hub_token(state).map_err(|_| rejected("disabled"))?;
    let from_cookie = web::cookie_value(headers, LOGIN_STATE_COOKIE).unwrap_or_default();
    if !same_secret(&body.state, from_cookie) {
        return Err(rejected("state"));
    }
    let fields = login_fields(body.fields).ok_or_else(|| rejected("malformed"))?;
    let now = chrono::Utc::now().timestamp();
    telegram_login::verify(token, &fields, now).map_err(|e| rejected(e.code()))
}

/// Возврат из Telegram проверен и больше не сработает: одна подпись — одно действие (в том числе при повторе из истории браузера).
pub(super) async fn redeem(
    state: &AppState,
    headers: &HeaderMap,
    body: TelegramLoginBody,
) -> Result<telegram_login::TelegramLogin, ApiError> {
    state
        .limiter
        .check("login", &web::client_ip(headers), LOGIN_PER_MIN)
        .await?;
    let login = confirmed(state, headers, body)?;
    spend(state, &login).await?;
    Ok(login)
}

async fn spend(state: &AppState, login: &telegram_login::TelegramLogin) -> Result<(), ApiError> {
    if state.sessions().mark_login_seen(&login.hash).await? {
        Ok(())
    } else {
        Err(ApiError::LoginRejected { reason: "replay" })
    }
}

/// Заблокированному вход закрыт: страница покажет «вход отключён для этого аккаунта».
pub(super) fn blocked_to_rejected(err: ApiError) -> ApiError {
    match err {
        ApiError::AccountBlocked => ApiError::LoginRejected { reason: "disabled" },
        err => err,
    }
}

/// Сессия подтверждённого человека. Второе значение — аккаунт только что создан.
async fn open_session(
    state: &AppState,
    telegram_id: i64,
    language: Lang,
) -> Result<(String, bool), ApiError> {
    let (user_id, created) = users::ensure(&state.db, telegram_id, None)
        .await
        .map_err(blocked_to_rejected)?;
    if created {
        users::greet_in(&state.db, user_id, language).await?;
    }
    let token = state.sessions().create(user_id, Some(telegram_id)).await?;
    Ok((token, created))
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
    let language = body.language;
    let result = match redeem(&state, &headers, body).await {
        Ok(login) => open_session(&state, login.telegram_id, language).await,
        Err(err) => Err(err),
    };
    let (token, created) = match result {
        Ok(done) => done,
        Err(err) => {
            if let ApiError::LoginRejected { reason } = &err {
                tracing::info!(reason, "web login rejected");
            }
            return Err(err);
        }
    };
    Ok(entered(
        &state,
        &headers,
        &token,
        created,
        vec![web::clear_cookie(LOGIN_STATE_COOKIE)],
    )
    .await)
}

/// Ответ удачного входа: cookie сессии, номер гостя стёрт, `extra` — что ещё стереть.
pub(super) async fn entered(
    state: &AppState,
    headers: &HeaderMap,
    token: &str,
    created: bool,
    extra: Vec<String>,
) -> Response {
    // учёт посещений входу не мешает: сбой только в лог
    if let Some(guest) = guest_of(headers)
        && let Err(error) = visits::guest_signed_in(&state.db, guest, created).await
    {
        tracing::warn!(%error, "guest sign-in was not counted");
    }
    let mut cookies = vec![
        web::set_cookie(SESSION_COOKIE, token, IDLE_TTL_SECS),
        web::clear_cookie(web::GUEST_COOKIE),
    ];
    cookies.extend(extra);
    let mut response = no_content_cookies(cookies);
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Данные запуска миниаппа, как их передал Telegram.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MiniAppLoginBody {
    /// Строка `initData` целиком: подпись покрывает все её поля.
    pub init_data: String,
}

/// Вход из миниаппа: Telegram сам подписывает, кто его открыл. Вызывается при каждом запуске, даже если сессия есть: аккаунтов Telegram на
/// устройстве бывает несколько, а cookie у них общие. Сессия того же человека остаётся как была (ответ без cookie), чужая заменяется.
/// Отказ — `401 login_rejected` с причиной в `extra.reason`: `signature`, `expired`, `replay`, `malformed`, `disabled`.
#[utoipa::path(
    post,
    path = "/v1/auth/telegram/miniapp",
    tag = "auth",
    security(),
    request_body = MiniAppLoginBody,
    responses(
        (status = 204, description = "Вошли: cookie `__Host-session`, если сессии этого человека ещё не было"),
        (status = 401, description = "Вход отклонён; `code = login_rejected`, причина в `extra.reason`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn miniapp(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<MiniAppLoginBody>,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    let rejected = |reason| ApiError::LoginRejected { reason };
    let token = hub_token(&state).map_err(|_| rejected("disabled"))?;
    state
        .limiter
        .check("login", &web::client_ip(&headers), LOGIN_PER_MIN)
        .await?;
    let now = chrono::Utc::now().timestamp();
    let login = init_data::verify(token, &body.init_data, now).map_err(|e| rejected(e.code()))?;
    // обновление страницы присылает те же данные: с живой сессией того же человека повтор ничего не даёт и не мешает
    if let Some(current) = web::cookie_value(&headers, SESSION_COOKIE)
        && let Some(session) = state.sessions().resolve(current).await?
        && session.telegram_id == Some(login.telegram_id)
    {
        return Ok(no_content_cookies(vec![]));
    }
    spend(&state, &login).await?;
    let (token, created) = open_session(&state, login.telegram_id, Lang::default()).await?;
    Ok(entered(&state, &headers, &token, created, vec![]).await)
}

pub(super) fn no_content(cookie: String) -> Response {
    no_content_cookies(vec![cookie])
}

pub(super) fn no_content_cookies(cookies: Vec<String>) -> Response {
    (
        StatusCode::NO_CONTENT,
        AppendHeaders(cookies.into_iter().map(|c| (header::SET_COOKIE, c))),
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
    // Выход с сайта закрывает и админскую сессию этого браузера.
    if let Some(token) = web::cookie_value(&headers, web::ADMIN_COOKIE) {
        state.admin_sessions().revoke(token).await?;
    }
    Ok(no_content_cookies(vec![
        web::clear_cookie(SESSION_COOKIE),
        web::clear_cookie_strict(web::ADMIN_COOKIE),
    ]))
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
    state.admin_sessions().revoke_all(current.user_id).await?;
    Ok(no_content_cookies(vec![
        web::clear_cookie(SESSION_COOKIE),
        web::clear_cookie_strict(web::ADMIN_COOKIE),
    ]))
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
    let token = state.sessions().create(user_id, Some(telegram_id)).await?;
    Ok(no_content(web::set_cookie(
        SESSION_COOKIE,
        &token,
        IDLE_TTL_SECS,
    )))
}
