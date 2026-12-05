//! Админка (scope admin): списки пользователей и платежей, блокировка, сводка и состояние системы.
//! Остальное админское (подписки, каталог, оформление) — в `admin.rs`.

use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::{
        admin_overview::{self, Overview, SystemInfo},
        admin_payments::{self, PaymentList, PaymentListQuery},
        admin_users::{self, BlockResult, ReasonBody, UserList, UserListQuery},
    },
    state::AppState,
};
use axum::{Extension, Json, extract::State};

/// Пользователи: поиск по Telegram id, имени и @нику, фильтры, страницы. В ответе же счётчики для чипов фильтров.
#[utoipa::path(
    get,
    path = "/v1/admin/users",
    tag = "admin",
    security(("service_token" = [])),
    params(UserListQuery),
    responses(
        (status = 200, body = UserList),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn users_list(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<UserListQuery>,
) -> Result<Json<UserList>, ApiError> {
    Ok(Json(admin_users::list(&state.db, &q).await?))
}

/// Заблокировать пользователя: на любой его запрос (бот, сайт) отвечает `403 account_blocked`, сессии сайта сбрасываются, вход закрыт.
/// Причина обязательна и пишется в аудит. Повтор на уже заблокированном ничего не меняет (`changed: false`).
#[utoipa::path(
    post,
    path = "/v1/admin/users/{telegram_id}/block",
    tag = "admin",
    security(("service_token" = [])),
    params(("telegram_id" = i64, Path, description = "Telegram id пользователя")),
    request_body = ReasonBody,
    responses(
        (status = 200, body = BlockResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn user_block(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(telegram_id): ApiPath<i64>,
    ApiJson(body): ApiJson<ReasonBody>,
) -> Result<Json<BlockResult>, ApiError> {
    Ok(Json(
        admin_users::block(
            &state.db,
            &state.sessions(),
            &principal.name,
            telegram_id,
            &body,
        )
        .await?,
    ))
}

/// Разблокировать пользователя. Причина обязательна и пишется в аудит.
#[utoipa::path(
    post,
    path = "/v1/admin/users/{telegram_id}/unblock",
    tag = "admin",
    security(("service_token" = [])),
    params(("telegram_id" = i64, Path, description = "Telegram id пользователя")),
    request_body = ReasonBody,
    responses(
        (status = 200, body = BlockResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn user_unblock(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(telegram_id): ApiPath<i64>,
    ApiJson(body): ApiJson<ReasonBody>,
) -> Result<Json<BlockResult>, ApiError> {
    Ok(Json(
        admin_users::unblock(
            &state.db,
            &state.sessions(),
            &principal.name,
            telegram_id,
            &body,
        )
        .await?,
    ))
}

/// Платежи: фильтры по статусу, аномалиям, плательщику и id платежа Telegram; итоги по всем платежам.
#[utoipa::path(
    get,
    path = "/v1/admin/payments",
    tag = "admin",
    security(("service_token" = [])),
    params(PaymentListQuery),
    responses(
        (status = 200, body = PaymentList),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn payments_list(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<PaymentListQuery>,
) -> Result<Json<PaymentList>, ApiError> {
    Ok(Json(admin_payments::list(&state.db, &q).await?))
}

/// Сводка для «Обзора»: пользователи, деньги (Stars), каталог, очередь событий, регистрации и оплаты за 14 дней.
#[utoipa::path(
    get,
    path = "/v1/admin/overview",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = Overview), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn overview(State(state): State<AppState>) -> Result<Json<Overview>, ApiError> {
    Ok(Json(admin_overview::overview(&state.db).await?))
}

/// Состояние системы: версия и аптайм API, размер базы и крупнейшие таблицы, миграции, очередь событий, Redis.
#[utoipa::path(
    get,
    path = "/v1/admin/system",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = SystemInfo), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn system(State(state): State<AppState>) -> Result<Json<SystemInfo>, ApiError> {
    Ok(Json(admin_overview::system(&state.db, &state.redis).await?))
}
