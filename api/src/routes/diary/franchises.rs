use super::*;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FacetParams {
    /// Считать только записи этого статуса; отсутствует — все.
    pub status: Option<Status>,
    /// Выбранный жанр: он всегда есть в ответе, даже если у него 0 записей.
    pub genre_id: Option<i64>,
    /// Раздел: `anime` (по умолчанию) или `manga`.
    #[serde(default)]
    #[param(inline)]
    pub media: MediaType,
}

/// Список записей, сгруппированный по франшизам: франшиза с двумя и более записями пользователя — одна строка (`franchise`), остальные записи —
/// обычные строки (`entry`). Группа попадает во вкладку статуса, если в ней есть запись этого статуса. Курсорная пагинация, 18+ и скрытые тайтлы не показываются.
#[utoipa::path(
    get,
    path = "/v1/me/diary/groups",
    operation_id = "list_diary_groups",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(ListParams),
    responses(
        (status = 200, body = GroupedPage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_groups(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<ListParams>,
) -> Result<Json<GroupedPage>, ApiError> {
    Ok(Json(
        groups::list(
            &state.db,
            state.providers.config(),
            ctx.user_id,
            ListFilter {
                media: p.media,
                status: p.status,
                genre: p.genre_id,
                rating: p.rating,
                tracked: p.tracked.unwrap_or(false),
            },
            p.sort.unwrap_or(Sort::Recent),
            p.cursor.as_deref(),
            p.limit,
        )
        .await?,
    ))
}

/// Вид списка дневника, который помнит API: вкладка (статус), сортировка и жанр. Бот и сайт открывают список в том виде, в каком его оставил пользователь.
#[utoipa::path(
    get,
    path = "/v1/me/diary/list-view",
    operation_id = "get_diary_list_view",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = ListView), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get_list_view(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<ListView>, ApiError> {
    Ok(Json(list_view::get(&state.db, ctx.user_id).await?))
}

/// Запомнить вид списка дневника (все три значения целиком: `null` в `status` — все статусы, в `genre_id` — все жанры).
#[utoipa::path(
    put,
    path = "/v1/me/diary/list-view",
    operation_id = "put_diary_list_view",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = ListView,
    responses(
        (status = 200, body = ListView),
        (status = 400, description = "Неизвестный жанр", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn put_list_view(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<ListView>,
) -> Result<Json<ListView>, ApiError> {
    Ok(Json(list_view::put(&state.db, ctx.user_id, body).await?))
}

/// Жанровые фасеты дневника для фильтров списка: самые частые жанры среди записей пользователя и сколько в каждом тайтлов (с учётом статуса).
#[utoipa::path(
    get,
    path = "/v1/me/diary/facets",
    operation_id = "get_diary_facets",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(FacetParams),
    responses((status = 200, body = DiaryFacets), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get_facets(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<FacetParams>,
) -> Result<Json<DiaryFacets>, ApiError> {
    Ok(Json(
        list_view::facets(&state.db, ctx.user_id, p.media, p.status, p.genre_id).await?,
    ))
}

/// Франшиза пользователя: все его записи в ней в порядке выхода. `404`, если франшизы нет или у пользователя в ней нет записей.
#[utoipa::path(
    get,
    path = "/v1/me/diary/franchises/{id}",
    operation_id = "get_diary_franchise",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "идентификатор франшизы каталога"), FranchiseViewParams),
    responses(
        (status = 200, body = FranchiseView),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get_franchise(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(p): ApiQuery<FranchiseViewParams>,
) -> Result<Json<FranchiseView>, ApiError> {
    let mut view = groups::view(&state.db, state.providers.config(), ctx.user_id, id).await?;
    let main_only = match p.main_only {
        Some(v) => v,
        None => catalog::franchise::main_story_only(&state, ctx.user_id).await,
    };
    if main_only {
        // фильтр по признаку, сохранённому в каталоге: источник нужен только для тайтлов без признака, и его сбой фильтр не отключает
        view.load_side_flags(&state.db).await?;
        if view.has_unknown_side()
            && franchise_add::refresh_story_flags(&state, ctx.user_id, id).await
        {
            view.load_side_flags(&state.db).await?;
        }
        view.keep_main();
    }
    Ok(Json(view))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FranchiseViewParams {
    /// Только основная история: побочные тайтлы каталога, которых нет в дневнике, скрываются; по умолчанию — как в настройке пользователя `main_story_only`.
    /// Основная история определяется по составу у источника; не удалось — показывается весь состав (`main_only = false` в ответе).
    pub main_only: Option<bool>,
}

/// Добавить в дневник весь состав франшизы: тайтлы, которых там ещё нет, добавляются так же, как результаты поиска (без дублей, 18+ не добавляется).
/// Состав берётся у допущенного источника, который знает франшизу. Лимит тарифа проверяется на каждом тайтле: при исчерпании остановка (`limit_reached = true`),
/// добавленное остаётся. Повтор безопасен. `404` — франшизы нет или её не знает ни один источник с франшизами; `409` — таких источников нет.
#[utoipa::path(
    post,
    path = "/v1/me/diary/franchises/{id}/add-all",
    operation_id = "add_diary_franchise",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "идентификатор франшизы каталога")),
    request_body = AddAll,
    responses(
        (status = 200, body = AddAllResult),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Квота запросов к источникам", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Источник недоступен", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn add_franchise(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<AddAll>,
) -> Result<Json<AddAllResult>, ApiError> {
    Ok(Json(
        franchise_add::add_all(
            &state,
            ctx.user_id,
            id,
            body.status.unwrap_or(Status::Planned),
            body.main_only,
        )
        .await?,
    ))
}

/// Добавить в дневник состав франшизы, найденной в поиске по источнику (франшизы может не быть в каталоге): `source` и `external_id` — любой тайтл франшизы
/// у источника с франшизами. Участники добавляются как результаты поиска (без дублей, 18+ не добавляется), лимит тарифа проверяется на каждом
/// (`limit_reached`). Учитывается «только основная история» (поле запроса или настройка пользователя). Повтор безопасен.
#[utoipa::path(
    post,
    path = "/v1/me/diary/franchises/from-source",
    operation_id = "add_diary_franchise_from_source",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = AddFromSourceFranchise,
    responses(
        (status = 200, body = AddAllResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Источник не допущен или не отдаёт франшизы", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Квота запросов к источникам", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Источник недоступен", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn add_franchise_from_source(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<AddFromSourceFranchise>,
) -> Result<Json<AddAllResult>, ApiError> {
    Ok(Json(
        franchise_add::add_from_source(&state, ctx.user_id, body).await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FranchiseChipsParams {
    /// Считать записи этого статуса (вкладка списка); отсутствует — все.
    pub status: Option<Status>,
}

/// Франшизы пользователя для фильтра над списком: те же, что группируются в `/v1/me/diary/groups` (две и больше записи), по названию.
/// С `status` у каждой есть `matching_count` — сколько записей этого статуса (0 — вкладка франшизы пуста). Название по предпочитаемому источнику.
#[utoipa::path(
    get,
    path = "/v1/me/diary/franchises",
    operation_id = "list_diary_franchises",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(FranchiseChipsParams),
    responses(
        (status = 200, body = FranchiseChips),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_franchises(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<FranchiseChipsParams>,
) -> Result<Json<FranchiseChips>, ApiError> {
    Ok(Json(
        chips::list(&state.db, state.providers.config(), ctx.user_id, p.status).await?,
    ))
}
