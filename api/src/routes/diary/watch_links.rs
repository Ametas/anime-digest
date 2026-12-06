use super::*;
use crate::services::diary::watch_link::{self, PutWatchLink, WatchLink, WatchLinks};

/// Все ссылки «где смотрел» пользователя одним ответом: по ним карточки списка показывают кнопку «Смотреть» без запроса на каждую запись.
/// Ссылки видны только владельцу.
#[utoipa::path(
    get,
    path = "/v1/me/diary/links",
    operation_id = "list_watch_links",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = WatchLinks))
)]
pub async fn list_watch_links(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<WatchLinks>, ApiError> {
    Ok(Json(watch_link::list(&state.db, ctx.user_id).await?))
}

/// Ссылка «где смотрел» у записи дневника. `404` — записи нет или ссылка не задана. Статус сайта: `pending` (ещё не проверен) или `approved`.
/// Ссылки на отклонённые модерацией сайты не хранятся: при отклонении сайта они молча удаляются.
#[utoipa::path(
    get,
    path = "/v1/me/diary/entries/{title_id}/link",
    operation_id = "get_watch_link",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses(
        (status = 200, body = WatchLink),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get_watch_link(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<Json<WatchLink>, ApiError> {
    watch_link::get(&state.db, ctx.user_id, title_id)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound("watch link not found".into()))
}

/// Сохранить (заменить) ссылку записи. Сохраняется сразу; сайт, которого ещё не видели, уходит на проверку админам. `400` — адрес не годится
/// (не http/https, IP, `localhost`, логин в адресе, слишком длинный), `404` — тайтла нет в дневнике, `409` (`detail` = `site_rejected`) — сайт
/// отклонён модерацией, ссылку на него добавить нельзя (прежняя ссылка записи остаётся).
#[utoipa::path(
    put,
    path = "/v1/me/diary/entries/{title_id}/link",
    operation_id = "put_watch_link",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    request_body = PutWatchLink,
    responses(
        (status = 200, body = WatchLink),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn put_watch_link(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
    ApiJson(body): ApiJson<PutWatchLink>,
) -> Result<Json<WatchLink>, ApiError> {
    Ok(Json(
        watch_link::put(&state.db, ctx.user_id, title_id, body).await?,
    ))
}

/// Убрать ссылку записи (идемпотентно).
#[utoipa::path(
    delete,
    path = "/v1/me/diary/entries/{title_id}/link",
    operation_id = "delete_watch_link",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses((status = 204, description = "Ссылки больше нет"))
)]
pub async fn delete_watch_link(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    watch_link::delete(&state.db, ctx.user_id, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
