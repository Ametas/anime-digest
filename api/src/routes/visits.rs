//! Приём посещений сайта и отказ от учёта (`docs/analytics.md`). Без входа: гость и пользователь шлют одно и то же, кто это, решает cookie.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use uuid::Uuid;

use super::auth::no_content_cookies;
use crate::{
    auth::web,
    error::{ApiError, Problem},
    services::visits::{
        self, KEEP_DAYS, VisitBody, VisitChoice, VisitChoiceBody, Visitor, actions::guest_of,
    },
    state::AppState,
};

/// Страница шлёт событие на переход и раз в минуту. За одним адресом бывает много людей, поэтому с запасом.
const PER_MIN: u32 = 240;
/// Тело с десятком событий занимает меньше килобайта.
pub const MAX_BODY_BYTES: usize = 8 * 1024;
const DAY_SECS: i64 = 24 * 3600;

/// Вошедший по сессии, если она действует.
async fn user(state: &AppState, headers: &HeaderMap) -> Result<Option<Visitor>, ApiError> {
    let Some(token) = web::cookie_value(headers, web::SESSION_COOKIE) else {
        return Ok(None);
    };
    let session = state.sessions().resolve(token).await?;
    Ok(session.map(|s| Visitor::User(s.user_id)))
}

/// События посещения: открытые страницы и время на них. Ответ всегда пустой; роботы, отказавшиеся и лишнее сверх лимита молча отбрасываются.
/// Гостю ставится cookie `__Host-guest` со случайным номером, после входа она стирается.
#[utoipa::path(
    post,
    path = "/v1/public/visit",
    operation_id = "record_visit",
    tag = "public",
    request_body = VisitBody,
    responses(
        (status = 204, description = "Принято (или отброшено)"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn record(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<VisitBody>,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    let nothing = StatusCode::NO_CONTENT.into_response();
    let Some(client) = visits::client(&headers).filter(|_| !web::visits_refused(&headers)) else {
        return Ok(nothing);
    };
    let ip = web::client_ip(&headers);
    if state.limiter.check("visit", &ip, PER_MIN).await.is_err() {
        return Ok(nothing);
    }
    let known = guest_of(&headers);
    let (who, cookies) = match user(&state, &headers).await? {
        // вошёл: номер гостя больше не нужен и с аккаунтом не связывается
        Some(user) => (
            user,
            known
                .map(|_| web::clear_cookie(web::GUEST_COOKIE))
                .into_iter()
                .collect(),
        ),
        None => {
            let id = known.unwrap_or_else(Uuid::new_v4);
            let age = i64::from(KEEP_DAYS) * DAY_SECS;
            let cookie = web::set_cookie(web::GUEST_COOKIE, &id.to_string(), age);
            (Visitor::Guest(id), vec![cookie])
        }
    };
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok());
    let own = host.and_then(|h| h.split(':').next());
    let from = visits::origin(body.referrer.as_deref(), body.from.as_deref(), own);
    visits::record(&state.db, who, &client, &from, &body.events).await?;
    Ok(no_content_cookies(cookies))
}

/// Считаются ли посещения этого браузера и сколько дней хранятся.
#[utoipa::path(get, path = "/v1/public/visit", operation_id = "get_visit_choice", tag = "public", responses((status = 200, body = VisitChoice)))]
pub async fn choice(headers: HeaderMap) -> Response {
    let choice = VisitChoice {
        counted: !web::visits_refused(&headers),
        keep_days: KEEP_DAYS,
    };
    (
        AppendHeaders([(header::CACHE_CONTROL, "no-store")]),
        Json(choice),
    )
        .into_response()
}

/// Отказ от учёта: накопленное удаляется, отказ помнит cookie `__Host-visits`. `counted: true` снова включает учёт.
#[utoipa::path(
    put,
    path = "/v1/public/visit",
    operation_id = "put_visit_choice",
    tag = "public",
    request_body = VisitChoiceBody,
    responses(
        (status = 204, description = "Сохранено"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub` или чужой Origin", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn choose(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<VisitChoiceBody>,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::PUT, &headers)?;
    if body.counted {
        return Ok(no_content_cookies(vec![web::clear_cookie(
            web::VISITS_COOKIE,
        )]));
    }
    let guest = guest_of(&headers).map(Visitor::Guest);
    for who in [user(&state, &headers).await?, guest].into_iter().flatten() {
        visits::forget(&state.db, who).await?;
    }
    Ok(no_content_cookies(vec![
        web::set_cookie(web::VISITS_COOKIE, web::VISITS_OFF, 365 * DAY_SECS),
        web::clear_cookie(web::GUEST_COOKIE),
    ]))
}
