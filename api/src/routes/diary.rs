//! Дневник просмотра: записи, сводка, статистика, настройки, импорт. Хендлеры тонкие, правила — в `services::diary`.

use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::catalog::{
        self,
        franchise_add::{self, AddAll, AddAllResult, AddFromSourceFranchise},
        source_add::{self, AddFromSource},
    },
    services::diary::{
        Status,
        dub::{self, DubSubscribeResult, DubSubscriptions},
        entries::{
            self, CreateEntry, CreateResult, Entry, EntryNeighbors, EntryPage, ListFilter,
            PatchEntry, Sort, Summary,
        },
        groups::{self, FranchiseView, GroupedPage},
        imports::{self, ActiveImport, ImportJob, StartImport},
        list_view::{self, DiaryFacets, ListView},
        settings::{self, DiarySettings, PutDiarySettings},
        stats::{self, Period, Stats},
    },
    state::AppState,
};

/// Источники и личный приоритет источника для записей в ответе (подпись источников, подмена названия, постера).
async fn decorate(
    state: &AppState,
    user_id: i64,
    entries: Vec<&mut Entry>,
) -> Result<(), ApiError> {
    catalog::personal::decorate_briefs(
        &state.db,
        state.providers.config(),
        user_id,
        entries.into_iter().map(|e| &mut e.title).collect(),
    )
    .await
}

/// Счётчики записей по статусам, всего и остаток лимита тарифа (для меню бота).
#[utoipa::path(
    get,
    path = "/v1/me/diary/summary",
    operation_id = "diary_summary",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = Summary), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn summary(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<Summary>, ApiError> {
    Ok(Json(entries::summary(&state.db, ctx.user_id).await?))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListParams {
    /// Фильтр по статусу.
    pub status: Option<Status>,
    /// `recent` (по умолчанию) или `name`.
    pub sort: Option<Sort>,
    /// Фильтр по жанру каталога (`id` из `GET /v1/me/diary/facets`); отсутствует — все жанры.
    pub genre_id: Option<i64>,
    /// Фильтр по своей оценке записи, 1..10; отсутствует — любые.
    pub rating: Option<i16>,
    /// Курсор из `next_cursor` предыдущей страницы.
    pub cursor: Option<String>,
    /// Размер страницы, 1..50 (по умолчанию 8).
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FacetParams {
    /// Считать только записи этого статуса; отсутствует — все.
    pub status: Option<Status>,
    /// Выбранный жанр: он всегда есть в ответе, даже если у него 0 записей.
    pub genre_id: Option<i64>,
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
                status: p.status,
                genre: p.genre_id,
                rating: p.rating,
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
        list_view::facets(&state.db, ctx.user_id, p.status, p.genre_id).await?,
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

/// Список записей с курсорной пагинацией. 18+ и скрытые тайтлы не показываются.
#[utoipa::path(
    get,
    path = "/v1/me/diary/entries",
    operation_id = "list_diary_entries",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(ListParams),
    responses(
        (status = 200, body = EntryPage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<ListParams>,
) -> Result<Json<EntryPage>, ApiError> {
    let mut page = entries::list(
        &state.db,
        ctx.user_id,
        ListFilter {
            status: p.status,
            genre: p.genre_id,
            rating: p.rating,
        },
        p.sort.unwrap_or(Sort::Recent),
        p.cursor.as_deref(),
        p.limit,
    )
    .await?;
    decorate(&state, ctx.user_id, page.items.iter_mut().collect()).await?;
    Ok(Json(page))
}

/// Добавить тайтл в дневник. Если запись уже есть, возвращается она (`created = false`). Лимит записей тарифа проверяется
/// здесь: при превышении `429 limit_exceeded` (бот предлагает Pro). 18+ и скрытые тайтлы добавить нельзя (`404`).
#[utoipa::path(
    post,
    path = "/v1/me/diary/entries",
    operation_id = "create_diary_entry",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = CreateEntry,
    responses(
        (status = 201, description = "Запись создана", body = CreateResult),
        (status = 200, description = "Запись уже была", body = CreateResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Тайтла нет, он скрыт или 18+", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Лимит записей тарифа (limit_exceeded)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<CreateEntry>,
) -> Result<(StatusCode, Json<CreateResult>), ApiError> {
    let mut result = entries::create(&state.db, ctx.user_id, body).await?;
    decorate(&state, ctx.user_id, vec![&mut result.entry]).await?;
    let code = if result.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((code, Json(result)))
}

/// Добавить в дневник результат живого поиска: тайтл сопоставляется с каталогом по идентификаторам (дубля не создаётся, даже если он уже
/// добавлен из другого источника), иначе создаётся из данных источника. Тайтл 18+ не добавляется ни при каком сочетании источников.
/// Лимит тарифа проверяется до приёма тайтла. Происхождение пишется в журнал и в событие `diary.entry_added` (поле `provider`).
#[utoipa::path(
    post,
    path = "/v1/me/diary/entries/from-source",
    operation_id = "create_diary_entry_from_source",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = AddFromSource,
    responses(
        (status = 201, description = "Запись создана", body = CreateResult),
        (status = 200, description = "Запись уже была", body = CreateResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Источник не допущен, тайтла нет у источника, он скрыт или 18+", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Добавить нельзя: источник не разрешает хранить тайтл или не создаёт тайтлы без перекрёстного идентификатора", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Лимит записей тарифа (limit_exceeded) или квота запросов к источникам (rate_limited)", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Источник недоступен, запрос можно повторить позже", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_from_source(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<AddFromSource>,
) -> Result<(StatusCode, Json<CreateResult>), ApiError> {
    let mut result = source_add::add(&state, ctx.user_id, body).await?;
    decorate(&state, ctx.user_id, vec![&mut result.entry]).await?;
    let code = if result.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((code, Json(result)))
}

/// Запись по тайтлу.
#[utoipa::path(
    get,
    path = "/v1/me/diary/entries/{title_id}",
    operation_id = "get_diary_entry",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses((status = 200, body = Entry), (status = 404, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<Json<Entry>, ApiError> {
    let mut entry = entries::get(&state.db, ctx.user_id, title_id).await?;
    decorate(&state, ctx.user_id, vec![&mut entry]).await?;
    Ok(Json(entry))
}

/// Соседи записи по франшизе для кнопок «Пред» / «След»: только записи пользователя, в порядке выхода. Тайтл без франшизы — `total = 0`.
#[utoipa::path(
    get,
    path = "/v1/me/diary/entries/{title_id}/neighbors",
    operation_id = "get_entry_neighbors",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses((status = 200, body = EntryNeighbors), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn entry_neighbors(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<Json<EntryNeighbors>, ApiError> {
    Ok(Json(
        entries::neighbors(&state.db, ctx.user_id, title_id).await?,
    ))
}

/// Изменить запись абсолютными значениями (`progress` — целевая серия, а не «+1»). Повтор той же операции безопасен.
/// В ответе `completed_now = true`, если запись только что завершена.
#[utoipa::path(
    patch,
    path = "/v1/me/diary/entries/{title_id}",
    operation_id = "patch_diary_entry",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    request_body = PatchEntry,
    responses(
        (status = 200, body = Entry),
        (status = 400, description = "Нарушено правило записи (потолок прогресса, оценка, заметка)", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn patch(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
    ApiJson(body): ApiJson<PatchEntry>,
) -> Result<Json<Entry>, ApiError> {
    let mut entry = entries::patch(&state.db, ctx.user_id, title_id, body).await?;
    decorate(&state, ctx.user_id, vec![&mut entry]).await?;
    Ok(Json(entry))
}

/// Убрать тайтл из дневника (место на тарифе освобождается).
#[utoipa::path(
    delete,
    path = "/v1/me/diary/entries/{title_id}",
    operation_id = "delete_diary_entry",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses((status = 204, description = "Удалено"), (status = 404, body = Problem, content_type = "application/problem+json"))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    entries::delete(&state.db, ctx.user_id, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StatsParams {
    /// `all` (по умолчанию) или `year`.
    pub period: Option<Period>,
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
        stats::stats(&state.db, ctx.user_id, p.period.unwrap_or(Period::All)).await?,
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

/// Мои подписки на выход русской озвучки и остаток лимита. `404`, если функция выключена (флаг или недопущенный источник озвучки).
#[utoipa::path(
    get,
    path = "/v1/me/diary/dub-subscriptions",
    operation_id = "list_dub_subscriptions",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = DubSubscriptions),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_dub_subscriptions(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<DubSubscriptions>, ApiError> {
    let mut list = dub::list(&state.db, state.providers.config(), ctx.user_id).await?;
    catalog::personal::decorate_briefs(
        &state.db,
        state.providers.config(),
        ctx.user_id,
        list.items.iter_mut().map(|i| &mut i.title).collect(),
    )
    .await?;
    Ok(Json(list))
}

/// Подписаться на выход русской озвучки тайтла (идемпотентно). Лимит числа подписок задаёт тариф. Нельзя подписаться на тайтл без озвучки (`409`).
#[utoipa::path(
    put,
    path = "/v1/me/diary/dub-subscriptions/{title_id}",
    operation_id = "subscribe_dub",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла в каталоге")),
    responses(
        (status = 201, description = "Подписка создана", body = DubSubscribeResult),
        (status = 200, description = "Подписка уже была", body = DubSubscribeResult),
        (status = 404, description = "Функция выключена, тайтла нет, он скрыт или 18+", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "У тайтла нет русской озвучки (dub_unavailable)", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Лимит подписок тарифа (limit_exceeded)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn subscribe_dub(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<(StatusCode, Json<DubSubscribeResult>), ApiError> {
    let r = dub::subscribe(&state.db, state.providers.config(), ctx.user_id, title_id).await?;
    let code = if r.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((code, Json(r)))
}

/// Отписаться от выхода русской озвучки тайтла (идемпотентно).
#[utoipa::path(
    delete,
    path = "/v1/me/diary/dub-subscriptions/{title_id}",
    operation_id = "unsubscribe_dub",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла в каталоге")),
    responses(
        (status = 204, description = "Подписки больше нет"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn unsubscribe_dub(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    dub::unsubscribe(&state.db, state.providers.config(), ctx.user_id, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
