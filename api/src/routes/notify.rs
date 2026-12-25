//! Уведомления о выходе серий: подписка на тайтл, время уведомления, реакция на уведомление. Хендлеры тонкие, правила — в `services::notify`.

use axum::{Json, extract::State, http::StatusCode};

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::notify::{
        self, AckRequest, AckResult, NotifySettings, PutNotifySettings, PutSubscription,
        Subscriptions, TitleNotify,
    },
    state::AppState,
};

/// Подписки пользователя на выход серий (активные и завершающиеся) и остаток лимита тарифа.
#[utoipa::path(
    get,
    path = "/v1/me/notify/subscriptions",
    operation_id = "list_notify_subscriptions",
    tag = "notify",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = Subscriptions), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<Subscriptions>, ApiError> {
    Ok(Json(
        notify::list(&state.db, state.providers.config(), ctx.user_id).await?,
    ))
}

/// Состояние уведомлений по тайтлу для подменю: можно ли подписаться, подписан ли, абзац об озвучке, подписка на выход озвучки, время уведомления.
#[utoipa::path(
    get,
    path = "/v1/me/notify/titles/{title_id}",
    operation_id = "get_title_notify",
    tag = "notify",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла в каталоге")),
    responses((status = 200, body = TitleNotify), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get_title(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<Json<TitleNotify>, ApiError> {
    Ok(Json(
        notify::title_state(&state.db, state.providers.config(), ctx.user_id, title_id).await?,
    ))
}

/// Подписаться на выход серий тайтла (идемпотентно; повтор может изменить `with_dub`). Лимит подписок задаёт тариф. Завершённый тайтл — `409`.
#[utoipa::path(
    put,
    path = "/v1/me/notify/titles/{title_id}",
    operation_id = "subscribe_title_notify",
    tag = "notify",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла в каталоге")),
    request_body = PutSubscription,
    responses(
        (status = 200, body = TitleNotify),
        (status = 404, description = "Тайтла нет, он скрыт или 18+", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Тайтл завершён (notify_unavailable) или абзац об озвучке недоступен (dub_unavailable)", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Лимит подписок тарифа (limit_exceeded)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn subscribe(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
    ApiJson(req): ApiJson<PutSubscription>,
) -> Result<Json<TitleNotify>, ApiError> {
    Ok(Json(
        notify::subscribe(
            &state.db,
            state.providers.config(),
            ctx.user_id,
            title_id,
            req,
        )
        .await?,
    ))
}

/// Отписаться от выхода серий тайтла (идемпотентно).
#[utoipa::path(
    delete,
    path = "/v1/me/notify/titles/{title_id}",
    operation_id = "unsubscribe_title_notify",
    tag = "notify",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла в каталоге")),
    responses((status = 204, description = "Подписки нет"), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn unsubscribe(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    notify::unsubscribe(&state.db, ctx.user_id, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Время уведомления пользователя (с учётом тарифа).
#[utoipa::path(
    get,
    path = "/v1/me/notify/settings",
    operation_id = "get_notify_settings",
    tag = "notify",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = NotifySettings), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get_settings(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<NotifySettings>, ApiError> {
    Ok(Json(notify::settings(&state.db, ctx.user_id).await?))
}

/// Сменить время уведомления: текстом (`lead`: «3ч», «1ч34м», «час 25», «1 час 25 минут») или минутами (`lead_minutes`, 0..180; 0 — в момент выхода).
/// Только Pro (`403 feature_disabled`); непонятный текст — `400` с подсказкой формата.
#[utoipa::path(
    put,
    path = "/v1/me/notify/settings",
    operation_id = "put_notify_settings",
    tag = "notify",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PutNotifySettings,
    responses(
        (status = 200, body = NotifySettings),
        (status = 400, description = "Время не разобрано или вне 0..180 минут", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Тариф не позволяет менять время (feature_disabled)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn put_settings(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<PutNotifySettings>,
) -> Result<Json<NotifySettings>, ApiError> {
    Ok(Json(
        notify::put_settings(&state.db, ctx.user_id, body).await?,
    ))
}

/// Реакция на уведомление: `open` — открыл дневник, `unsubscribe` — отписался (подписка снимается). Идемпотентно. Чужое уведомление — `404`.
#[utoipa::path(
    post,
    path = "/v1/me/notify/deliveries/{id}/ack",
    operation_id = "ack_notify_delivery",
    tag = "notify",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "идентификатор уведомления из события")),
    request_body = AckRequest,
    responses(
        (status = 200, body = AckResult),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn ack(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<AckRequest>,
) -> Result<Json<AckResult>, ApiError> {
    Ok(Json(
        notify::ack(&state.db, ctx.user_id, id, body.action).await?,
    ))
}
