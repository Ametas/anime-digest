//! Слияние двух аккаунтов одного человека (`services::merge`, `docs/logins.md`).
//!
//! Предложение появляется, когда человек, уже войдя, подтвердил способ входа другого своего аккаунта: привязка отвечает `merge`, а
//! доказательство, что второй аккаунт тоже его, 10 минут лежит в Redis. Страница показывает, что сольётся, и только потом подтверждает.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::{
    auth::{LOGIN_PER_MIN, LOGIN_STATE_TTL_SECS, no_content_cookies},
    auth_oauth::current,
};
use crate::{
    auth::{
        session::IDLE_TTL_SECS,
        web::{self, SESSION_COOKIE},
    },
    error::{ApiError, Problem},
    services::{
        logins,
        merge::{self, MergePreview},
    },
    state::AppState,
};

/// Второй аккаунт и способ входа, которым человек доказал, что он его.
#[derive(Serialize, Deserialize)]
struct Offer {
    other: i64,
    provider: String,
    external_id: String,
}

/// Предложение принадлежит аккаунту, а не адресу страницы: чужая ссылка его не подсунет.
fn offer_key(state: &AppState, user_id: i64) -> String {
    format!("{}web:merge:{user_id}", state.config.rate.prefix)
}

/// Запоминает предложение слить аккаунты и отвечает причиной `merge` либо причиной, почему слить нельзя.
pub(super) async fn propose(
    state: &AppState,
    user_id: i64,
    other: i64,
    provider: &str,
    external_id: &str,
) -> Result<(), ApiError> {
    merge::check(&state.db, user_id, other).await?;
    let offer = Offer {
        other,
        provider: provider.to_string(),
        external_id: external_id.to_string(),
    };
    redis::cmd("SET")
        .arg(offer_key(state, user_id))
        .arg(serde_json::to_string(&offer).map_err(ApiError::internal)?)
        .arg("EX")
        .arg(LOGIN_STATE_TTL_SECS)
        .query_async::<()>(&mut state.redis.clone())
        .await
        .map_err(ApiError::internal)?;
    Err(ApiError::LoginRejected { reason: "merge" })
}

/// Второй аккаунт из предложения, если тот способ входа всё ещё его.
async fn offered(state: &AppState, user_id: i64) -> Result<i64, ApiError> {
    let raw: Option<String> = redis::cmd("GET")
        .arg(offer_key(state, user_id))
        .query_async(&mut state.redis.clone())
        .await
        .map_err(ApiError::internal)?;
    let offer: Option<Offer> = raw.and_then(|raw| serde_json::from_str(&raw).ok());
    let stale = ApiError::LoginRejected { reason: "state" };
    let Some(offer) = offer else {
        return Err(stale);
    };
    match logins::owner(&state.db, &offer.provider, &offer.external_id).await? {
        Some(id) if id == offer.other => Ok(id),
        _ => Err(stale),
    }
}

/// Что сольётся: имена, способы входа и размеры дневников обоих аккаунтов.
#[utoipa::path(
    get,
    path = "/v1/auth/merge",
    operation_id = "merge_preview",
    tag = "auth",
    security(),
    responses(
        (status = 200, body = MergePreview),
        (status = 401, description = "Нет сессии либо `login_rejected`: `state` (предложение устарело), `taken`, `another`, `disabled`", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn preview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let user_id = current(&state, &headers).await?.user_id;
    let other = offered(&state, user_id).await?;
    let preview = merge::preview(&state.db, user_id, other).await?;
    Ok((
        AppendHeaders([(header::CACHE_CONTROL, "no-store")]),
        Json(preview),
    )
        .into_response())
}

/// Слить аккаунты. Отменить нельзя. Второй аккаунт исчезает вместе со своими сессиями; если исчез тот, в который вошли, браузер получает
/// сессию оставшегося.
#[utoipa::path(
    post,
    path = "/v1/auth/merge",
    operation_id = "merge_accounts",
    tag = "auth",
    security(),
    responses(
        (status = 204, description = "Аккаунты слиты"),
        (status = 401, description = "Нет сессии либо `login_rejected`: `state` (предложение устарело), `busy` (в исчезающем аккаунте идёт импорт), `taken`, `another`, `disabled`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn confirm(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    state
        .limiter
        .check("login", &web::client_ip(&headers), LOGIN_PER_MIN)
        .await?;
    let user_id = current(&state, &headers).await?.user_id;
    let other = offered(&state, user_id).await?;
    let merged = merge::run(&state.db, user_id, other).await?;
    let sessions = state.sessions();
    // слияние уже состоялось: сбой Redis не должен выглядеть как неудача, сессии удалённого аккаунта и так ни к чему не ведут
    if let Err(error) = sessions.revoke_all(merged.removed).await {
        tracing::warn!(%error, "sessions of a merged account were not revoked");
    }
    let _ = redis::cmd("DEL")
        .arg(offer_key(&state, user_id))
        .query_async::<()>(&mut state.redis.clone())
        .await;
    if merged.kept == user_id {
        return Ok(no_content_cookies(Vec::new()));
    }
    let telegram_id = logins::telegram_id(&state.db, merged.kept).await?;
    let token = sessions.create(merged.kept, telegram_id).await?;
    let cookie = web::set_cookie(SESSION_COOKIE, &token, IDLE_TTL_SECS);
    Ok(no_content_cookies(vec![cookie]))
}
