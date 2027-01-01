//! Вход через Google и Discord и привязка способов входа к аккаунту (`docs/logins.md`).
//!
//! Порядок: страница просит `start` и уходит по выданному адресу, сервис возвращает на `/login.html?code=…&state=…`, страница убирает
//! их из адреса и присылает в `finish`. Метка начатого входа лежит в cookie `__Host-oauth` этого браузера, а всё, что нельзя доверить
//! странице (сервис, секрет PKCE, к кому привязываем), — в Redis под хешем метки и читается один раз.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

use super::auth::{
    LOGIN_PER_MIN, LOGIN_STATE_TTL_SECS, TelegramLoginBody, blocked_to_rejected, entered,
    no_content_cookies, redeem, same_secret,
};
use super::auth_merge;
use crate::{
    auth::{
        oauth::{self, ExchangeError, Provider},
        session::{self, IDLE_TTL_SECS, Session},
        web::{self, LOGIN_STATE_COOKIE, OAUTH_STATE_COOKIE, SESSION_COOKIE},
    },
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::{
        catalog::language::Lang,
        logins::{self, Attached, TELEGRAM},
        users,
    },
    state::AppState,
};

fn rejected(reason: &'static str) -> ApiError {
    ApiError::LoginRejected { reason }
}

/// Сервисы, через которые сейчас можно войти, кроме Telegram.
#[derive(Debug, Serialize, ToSchema)]
pub struct LoginProviders {
    pub items: Vec<Provider>,
}

/// Без адреса сайта сервису некуда возвращать человека, поэтому тогда выключены все.
fn enabled(state: &AppState) -> Vec<Provider> {
    match state.config.web.site_url {
        Some(_) => state.config.web.oauth.enabled(),
        None => Vec::new(),
    }
}

/// Единственный адрес возврата: он же вписан в настройках приложения у каждого сервиса.
fn redirect_uri(state: &AppState) -> Result<String, ApiError> {
    let site = state.config.web.site_url.as_deref();
    site.map(|url| format!("{url}/login.html"))
        .ok_or_else(|| ApiError::NotFound("login provider is not configured".into()))
}

/// Какие кнопки входа показать рядом с Telegram.
#[utoipa::path(
    get,
    path = "/v1/auth/providers",
    operation_id = "login_providers",
    tag = "auth",
    security(),
    responses((status = 200, body = LoginProviders))
)]
pub async fn providers(State(state): State<AppState>) -> Json<LoginProviders> {
    Json(LoginProviders {
        items: enabled(&state),
    })
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OauthStartBody {
    /// Язык страницы: достаётся новому аккаунту.
    #[serde(default)]
    pub language: Lang,
    /// Привязать к аккаунту, в который уже вошли, а не войти.
    #[serde(default)]
    pub link: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OauthStart {
    /// Страница подтверждения сервиса: браузер уходит на неё в этой же вкладке.
    pub url: String,
}

/// Начатый вход: лежит в Redis, пока человек подтверждает его у сервиса.
#[derive(Serialize, Deserialize)]
struct Pending {
    provider: Provider,
    verifier: String,
    language: Lang,
    /// К какому аккаунту привязываем; нет — это вход.
    link_to: Option<i64>,
}

fn pending_key(state: &AppState, label: &str) -> String {
    let prefix = &state.config.rate.prefix;
    format!("{prefix}web:oauth:{}", session::token_hash(label))
}

/// Кто вошёл на сайт в этом браузере.
pub(super) async fn current(state: &AppState, headers: &HeaderMap) -> Result<Session, ApiError> {
    let token = web::cookie_value(headers, SESSION_COOKIE).ok_or(ApiError::Unauthorized)?;
    let session = state.sessions().resolve(token).await?;
    let session = session.ok_or(ApiError::Unauthorized)?;
    users::ensure_not_blocked(&state.db, session.user_id).await?;
    Ok(session)
}

/// Начать вход или привязку: адрес страницы подтверждения и метка в cookie `__Host-oauth`.
#[utoipa::path(
    post,
    path = "/v1/auth/oauth/{provider}/start",
    operation_id = "oauth_start",
    tag = "auth",
    security(),
    params(("provider" = Provider, Path, description = "Сервис входа")),
    request_body = OauthStartBody,
    responses(
        (status = 200, body = OauthStart),
        (status = 401, description = "Привязка без входа на сайт", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub`, чужой Origin или аккаунт заблокирован", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Вход через этот сервис не настроен", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn start(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiPath(provider): ApiPath<Provider>,
    ApiJson(body): ApiJson<OauthStartBody>,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    state
        .limiter
        .check("login", &web::client_ip(&headers), LOGIN_PER_MIN)
        .await?;
    let redirect_uri = redirect_uri(&state)?;
    let keys = state.config.web.oauth.credentials(provider);
    let keys = keys.ok_or_else(|| ApiError::NotFound("login provider is not configured".into()))?;
    let link_to = match body.link {
        true => Some(current(&state, &headers).await?.user_id),
        false => None,
    };
    let label = session::new_token()?;
    let verifier = session::new_token()?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let url = oauth::authorize_url(provider, keys, &redirect_uri, &label, &challenge);
    let pending = Pending {
        provider,
        verifier,
        language: body.language,
        link_to,
    };
    redis::cmd("SET")
        .arg(pending_key(&state, &label))
        .arg(serde_json::to_string(&pending).map_err(ApiError::internal)?)
        .arg("EX")
        .arg(LOGIN_STATE_TTL_SECS)
        .query_async::<()>(&mut state.redis.clone())
        .await
        .map_err(ApiError::internal)?;
    Ok((
        AppendHeaders([
            (
                header::SET_COOKIE,
                web::set_cookie(OAUTH_STATE_COOKIE, &label, LOGIN_STATE_TTL_SECS),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ]),
        Json(OauthStart { url }),
    )
        .into_response())
}

/// Что сервис вернул в адресе.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OauthFinishBody {
    /// Метка из адреса возврата: должна совпасть с cookie `__Host-oauth`.
    pub state: String,
    /// Одноразовый код сервиса.
    pub code: String,
}

/// Завершить вход или привязку. Отказ — `401 login_rejected` с причиной в `extra.reason`: `state` (метка чужая, устарела или уже использована),
/// `expired` (сервис не принял код), `provider` (сервис не ответил), `disabled` (аккаунт заблокирован), `session` (вошёл уже другой человек),
/// `merge` (этим способом человек входит в другой свой аккаунт: их можно слить, `/v1/auth/merge`), `taken` (слить нельзя: Telegram есть у обоих), `another` (у человека привязан другой аккаунт сервиса).
#[utoipa::path(
    post,
    path = "/v1/auth/oauth/finish",
    operation_id = "oauth_finish",
    tag = "auth",
    security(),
    request_body = OauthFinishBody,
    responses(
        (status = 204, description = "Готово. При входе — cookie `__Host-session`"),
        (status = 401, description = "Отказ; `code = login_rejected`, причина в `extra.reason`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn finish(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<OauthFinishBody>,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    state
        .limiter
        .check("login", &web::client_ip(&headers), LOGIN_PER_MIN)
        .await?;
    let result = complete(&state, &headers, &body).await;
    if let Err(ApiError::LoginRejected { reason }) = &result {
        tracing::info!(reason, "oauth login rejected");
    }
    result
}

async fn complete(
    state: &AppState,
    headers: &HeaderMap,
    body: &OauthFinishBody,
) -> Result<Response, ApiError> {
    let from_cookie = web::cookie_value(headers, OAUTH_STATE_COOKIE).unwrap_or_default();
    if !same_secret(&body.state, from_cookie) {
        return Err(rejected("state"));
    }
    let pending: Option<String> = redis::cmd("GETDEL")
        .arg(pending_key(state, &body.state))
        .query_async(&mut state.redis.clone())
        .await
        .map_err(ApiError::internal)?;
    let pending: Pending = pending
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .ok_or_else(|| rejected("state"))?;
    if let Some(user_id) = pending.link_to {
        check_same_person(state, headers, user_id).await?;
    }
    let person = oauth::identify(
        &state.config.web.oauth,
        pending.provider,
        &redirect_uri(state)?,
        &body.code,
        &pending.verifier,
    )
    .await
    .map_err(|err| match err {
        ExchangeError::Refused => rejected("expired"),
        ExchangeError::Unavailable => rejected("provider"),
    })?;
    let provider = pending.provider.code();
    let spent = web::clear_cookie(OAUTH_STATE_COOKIE);
    if let Some(user_id) = pending.link_to {
        attach(
            state,
            user_id,
            provider,
            &person.external_id,
            person.username.as_deref(),
        )
        .await?;
        return Ok(no_content_cookies(vec![spent]));
    }
    let names = person.username.as_deref().zip(person.name.as_deref());
    let (user_id, created) =
        users::ensure_by(&state.db, provider, &person.external_id, names, None)
            .await
            .map_err(blocked_to_rejected)?;
    if created {
        users::greet_in(&state.db, user_id, pending.language).await?;
    }
    let telegram_id = logins::telegram_id(&state.db, user_id).await?;
    let token = state.sessions().create(user_id, telegram_id).await?;
    Ok(entered(state, headers, &token, created, vec![spent]).await)
}

/// Привязку завершает тот же человек, что её начал: за это время в браузере могли войти в другой аккаунт.
async fn check_same_person(
    state: &AppState,
    headers: &HeaderMap,
    user_id: i64,
) -> Result<(), ApiError> {
    match current(state, headers).await {
        Ok(session) if session.user_id == user_id => Ok(()),
        Ok(_) | Err(ApiError::Unauthorized) => Err(rejected("session")),
        Err(err) => Err(blocked_to_rejected(err)),
    }
}

async fn attach(
    state: &AppState,
    user_id: i64,
    provider: &str,
    external_id: &str,
    username: Option<&str>,
) -> Result<(), ApiError> {
    match logins::attach(&state.db, user_id, provider, external_id, username).await? {
        Attached::Done => Ok(()),
        Attached::Taken(other) => {
            auth_merge::propose(state, user_id, other, provider, external_id).await
        }
        Attached::Another => Err(rejected("another")),
    }
}

/// Привязать Telegram к аккаунту, в который вошли через другой сервис: после этого дневник в боте и на сайте один.
/// Поля и причины отказа — как у `/v1/auth/telegram/login`, плюс `session`, `merge`, `taken` и `another`.
#[utoipa::path(
    post,
    path = "/v1/auth/telegram/link",
    operation_id = "telegram_link",
    tag = "auth",
    security(),
    request_body = TelegramLoginBody,
    responses(
        (status = 204, description = "Telegram привязан, сессия этого браузера обновлена"),
        (status = 401, description = "Отказ; `code = login_rejected`, причина в `extra.reason`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn telegram_link(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<TelegramLoginBody>,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    let user_id = match current(&state, &headers).await {
        Ok(session) => session.user_id,
        Err(ApiError::Unauthorized) => return Err(rejected("session")),
        Err(err) => return Err(blocked_to_rejected(err)),
    };
    let username = body.fields.get("username").and_then(|v| v.as_str());
    let username = username.map(str::to_owned);
    let login = redeem(&state, &headers, body).await?;
    attach(
        &state,
        user_id,
        TELEGRAM,
        &login.telegram_id.to_string(),
        username.as_deref(),
    )
    .await?;
    // права администратора и другие проверки смотрят на Telegram id в сессии: заводим новую, прежнюю отзываем
    let sessions = state.sessions();
    let token = sessions.create(user_id, Some(login.telegram_id)).await?;
    if let Some(old) = web::cookie_value(&headers, SESSION_COOKIE) {
        sessions.revoke(old).await?;
    }
    Ok(no_content_cookies(vec![
        web::set_cookie(SESSION_COOKIE, &token, IDLE_TTL_SECS),
        web::clear_cookie(LOGIN_STATE_COOKIE),
    ]))
}
