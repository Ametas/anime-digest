use super::*;

/// Запустить импорт публичного списка из внешнего источника (`source`: включённый провайдер со списками пользователей). Ответ приходит сразу, работу делает воркер; прогресс — `GET /v1/me/diary/imports/{id}`.
/// Доступно по флагу тарифа `diary.import` (иначе `403 feature_disabled`); не больше одной активной задачи (`409`).
#[utoipa::path(
    post,
    path = "/v1/me/diary/imports",
    operation_id = "start_diary_import",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = StartImport,
    responses(
        (status = 202, body = ImportJob),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Импорт недоступен на тарифе (feature_disabled)", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Уже есть активная задача", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn start_import(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<StartImport>,
) -> Result<(StatusCode, Json<ImportJob>), ApiError> {
    let job = imports::start(&state.db, &state.providers, ctx.user_id, body).await?;
    Ok((StatusCode::ACCEPTED, Json(job)))
}

/// Активная задача импорта пользователя (если есть): бот восстанавливает по ней экран прогресса.
#[utoipa::path(
    get,
    path = "/v1/me/diary/imports/active",
    operation_id = "active_diary_import",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = ActiveImport))
)]
pub async fn active_import(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<ActiveImport>, ApiError> {
    Ok(Json(imports::active(&state.db, ctx.user_id).await?))
}

/// Задача импорта и её счётчики.
#[utoipa::path(
    get,
    path = "/v1/me/diary/imports/{id}",
    operation_id = "get_diary_import",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = uuid::Uuid, Path, description = "id задачи")),
    responses((status = 200, body = ImportJob), (status = 404, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get_import(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<uuid::Uuid>,
) -> Result<Json<ImportJob>, ApiError> {
    Ok(Json(imports::get(&state.db, ctx.user_id, id).await?))
}
