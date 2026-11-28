//! Дневник просмотра: записи, сводка, статистика, настройки, импорт. Хендлеры тонкие, правила — в `services::diary`.

use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::catalog::source_add::{self, AddFromSource},
    services::diary::{
        Status,
        dub::{self, DubSubscribeResult, DubSubscriptions},
        entries::{self, CreateEntry, CreateResult, Entry, EntryPage, PatchEntry, Sort, Summary},
        imports::{self, ActiveImport, ImportJob, StartImport},
        settings::{self, DiarySettings, PutDiarySettings},
        stats::{self, Period, Stats},
    },
    state::AppState,
};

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
    /// Курсор из `next_cursor` предыдущей страницы.
    pub cursor: Option<String>,
    /// Размер страницы, 1..50 (по умолчанию 8).
    pub limit: Option<i64>,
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
    Ok(Json(
        entries::list(
            &state.db,
            ctx.user_id,
            p.status,
            p.sort.unwrap_or(Sort::Recent),
            p.cursor.as_deref(),
            p.limit,
        )
        .await?,
    ))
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
    let result = entries::create(&state.db, ctx.user_id, body).await?;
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
    let result = source_add::add(&state, ctx.user_id, body).await?;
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
    Ok(Json(entries::get(&state.db, ctx.user_id, title_id).await?))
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
    Ok(Json(
        entries::patch(&state.db, ctx.user_id, title_id, body).await?,
    ))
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
    Ok(Json(settings::put(&state.db, ctx.user_id, body).await?))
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
    Ok(Json(
        dub::list(&state.db, state.providers.config(), ctx.user_id).await?,
    ))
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
