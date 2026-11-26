//! Заготовка админки (scope `admin`): просмотр, выдача и отзыв подписок с записью в `hub.audit_log`.

use axum::{Extension, Json, extract::State};

use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::{
        admin::{self, AdminUserView, GrantRequest, RevokeResult},
        billing::SubscriptionInfo,
    },
    state::AppState,
};

/// Пользователь по Telegram id: профиль, тариф, подписки, последние платежи.
#[utoipa::path(
    get,
    path = "/v1/admin/users/{telegram_id}",
    tag = "admin",
    security(("service_token" = [])),
    params(("telegram_id" = i64, Path, description = "Telegram id пользователя")),
    responses(
        (status = 200, body = AdminUserView),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn view_user(
    State(state): State<AppState>,
    ApiPath(telegram_id): ApiPath<i64>,
) -> Result<Json<AdminUserView>, ApiError> {
    Ok(Json(admin::view_user(&state.db, telegram_id).await?))
}

/// Выдать подписку (источник `grant`). Период начинается с конца уже активной подписки того же тарифа.
#[utoipa::path(
    post,
    path = "/v1/admin/users/{telegram_id}/subscriptions",
    tag = "admin",
    security(("service_token" = [])),
    params(("telegram_id" = i64, Path, description = "Telegram id пользователя")),
    request_body = GrantRequest,
    responses(
        (status = 200, body = SubscriptionInfo),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn grant(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(telegram_id): ApiPath<i64>,
    ApiJson(body): ApiJson<GrantRequest>,
) -> Result<Json<SubscriptionInfo>, ApiError> {
    Ok(Json(
        admin::grant(&state.db, &principal.name, telegram_id, body).await?,
    ))
}

/// Отозвать подписку. Для подписок с автопродлением Telegram нужно ещё отменить в самом Telegram (см. поле в ответе).
#[utoipa::path(
    delete,
    path = "/v1/admin/subscriptions/{id}",
    tag = "admin",
    security(("service_token" = [])),
    params(("id" = i64, Path, description = "id подписки")),
    responses(
        (status = 200, body = RevokeResult),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn revoke(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<RevokeResult>, ApiError> {
    Ok(Json(admin::revoke(&state.db, &principal.name, id).await?))
}
