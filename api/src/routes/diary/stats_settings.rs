use super::*;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StatsParams {
    /// `all` (по умолчанию) или `year`.
    pub period: Option<Period>,
    /// Раздел: `anime` (по умолчанию) или `manga`.
    #[serde(default)]
    #[param(inline)]
    pub media: MediaType,
}

/// Статистика: тайтлы по статусам, серии, примерное время, средняя оценка, жанры, распределение оценок.
/// Период `year` считается по журналу за последние 365 дней.
#[utoipa::path(
    get,
    path = "/v1/me/diary/stats",
    operation_id = "diary_stats",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(StatsParams),
    responses((status = 200, body = Stats), (status = 400, body = Problem, content_type = "application/problem+json"))
)]
pub async fn stats(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<StatsParams>,
) -> Result<Json<Stats>, ApiError> {
    Ok(Json(
        stats::stats(
            &state.db,
            ctx.user_id,
            p.period.unwrap_or(Period::All),
            p.media,
        )
        .await?,
    ))
}

/// Настройки модуля (флаги только хранятся).
#[utoipa::path(
    get,
    path = "/v1/me/diary/settings",
    operation_id = "get_diary_settings",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = DiarySettings))
)]
pub async fn get_settings(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<DiarySettings>, ApiError> {
    Ok(Json(settings::get(&state.db, ctx.user_id).await?))
}

/// Заменить настройки модуля (оба флага; повтор безопасен).
#[utoipa::path(
    put,
    path = "/v1/me/diary/settings",
    operation_id = "put_diary_settings",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PutDiarySettings,
    responses((status = 200, body = DiarySettings), (status = 400, body = Problem, content_type = "application/problem+json"))
)]
pub async fn put_settings(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<PutDiarySettings>,
) -> Result<Json<DiarySettings>, ApiError> {
    Ok(Json(
        settings::put(&state.db, state.providers.config(), ctx.user_id, body).await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ActivityParams {
    /// Сколько недель показать (1..53), по умолчанию 18. Окно кончается сегодняшним днём пользователя и начинается с понедельника.
    pub weeks: Option<i64>,
    /// Раздел: `anime` (по умолчанию) или `manga`.
    #[serde(default)]
    #[param(inline)]
    pub media: MediaType,
}

/// Активность по дням (тепловая карта) и серия дней подряд: в какие дни отмечены серии. Дни — по часовому поясу пользователя, по журналу дневника;
/// импорт списка действием не считается. Все дни окна присутствуют, в том числе пустые.
#[utoipa::path(
    get,
    path = "/v1/me/diary/activity",
    operation_id = "diary_activity",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(ActivityParams),
    responses(
        (status = 200, body = Activity),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn activity(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<ActivityParams>,
) -> Result<Json<Activity>, ApiError> {
    Ok(Json(
        activity::activity(&state.db, ctx.user_id, p.weeks, p.media).await?,
    ))
}
