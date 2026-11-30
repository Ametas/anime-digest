use super::*;

/// Выбрать источник данных для одного тайтла (карточка → «Изм.» у подписи источников). Выбор действует только для этого тайтла и перекрывает
/// общий из настроек; `source = null` — сбросить. В ответе — предложение применить выбор ко всей франшизе (если есть что переключать). `404` — тайтла нет
/// или он скрыт, источник не допущен.
#[utoipa::path(
    put,
    path = "/v1/me/diary/titles/{title_id}/source",
    operation_id = "put_title_source",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "идентификатор тайтла каталога")),
    request_body = PutTitleSource,
    responses(
        (status = 200, body = TitleSourceResult),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn put_title_source(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
    ApiJson(body): ApiJson<PutTitleSource>,
) -> Result<Json<TitleSourceResult>, ApiError> {
    Ok(Json(
        title_source::set(
            &state.db,
            state.providers.config(),
            ctx.user_id,
            title_id,
            body,
        )
        .await?,
    ))
}

/// Применить источник ко всей франшизе: каждому видимому тайтлу, у которого есть записи этого источника. Вызывается после явного согласия человека
/// на предложение из `put_title_source`. `source = null` — сбросить выбор у всех тайтлов франшизы. `404` — франшизы нет, источник не допущен.
#[utoipa::path(
    put,
    path = "/v1/me/diary/franchises/{id}/source",
    operation_id = "put_franchise_source",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "идентификатор франшизы каталога")),
    request_body = PutTitleSource,
    responses(
        (status = 200, body = FranchiseSourceResult),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn put_franchise_source(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<PutTitleSource>,
) -> Result<Json<FranchiseSourceResult>, ApiError> {
    Ok(Json(
        title_source::set_franchise(&state.db, state.providers.config(), ctx.user_id, id, body)
            .await?,
    ))
}
