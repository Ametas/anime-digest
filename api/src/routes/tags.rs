//! Теги каталога в админке (R10, пилот): прогон модели на выборке, проверка владельцем, метрики качества. Нужна админская сессия сайта:
//! в выборку входят тайтлы из дневника вошедшего администратора. Хендлеры тонкие, правила — в `services::tags`.

use axum::{Extension, Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::arena::owner;
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::providers::MediaType,
    services::tags::{
        batch::{self, BatchPreview, Scope, StartBatch},
        manual::{self, ManualCards, ManualImport, ManualImportResult, ManualInstructions},
        metrics::{self, TagRunMetrics},
        review::{self, PutTagReview, TagReviewItem, TagReviewPage},
        runs::{self, MAX_RUN_TITLES, StartRun, TagRunView},
        vocab::{self, Kind},
    },
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct VocabEntry {
    pub key: String,
    pub ru: String,
    /// `flag` или `level`.
    pub kind: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagsOverview {
    pub vocab_version: String,
    /// Модели, на которых можно запустить прогон.
    pub models: Vec<String>,
    /// Сколько тайтлов можно разметить сегодня.
    pub titles_left_today: i64,
    pub max_run_titles: i64,
    pub vocabulary: Vec<VocabEntry>,
}

/// Состояние разметки: версия словаря, доступные модели, суточный остаток.
#[utoipa::path(get, path = "/v1/admin/tags", operation_id = "tags_overview", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = TagsOverview), (status = 403, body = Problem, content_type = "application/problem+json")))]
pub async fn overview(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<TagsOverview>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(TagsOverview {
        vocab_version: vocab::VOCAB_VERSION.to_string(),
        models: state
            .models()
            .await?
            .config()
            .models
            .iter()
            .map(|m| m.id.clone())
            .collect(),
        titles_left_today: runs::left_today(&state.db, &state.llm).await?,
        max_run_titles: MAX_RUN_TITLES,
        vocabulary: vocab::TAGS
            .iter()
            .map(|t| VocabEntry {
                key: t.key.to_string(),
                ru: t.ru.to_string(),
                kind: if t.kind == Kind::Level {
                    "level"
                } else {
                    "flag"
                }
                .to_string(),
            })
            .collect(),
    }))
}

/// Запустить прогон: модель размечает выборку (тайтлы из вашего дневника и случайные популярные). Идёт в фоне, прогресс виден в списке.
#[utoipa::path(post, path = "/v1/admin/tags/runs", operation_id = "tags_start_run", tag = "admin", security(("service_token" = [])),
    request_body = StartRun,
    responses(
        (status = 201, body = TagRunView),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Такой модели нет", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Исчерпан суточный предел тайтлов", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn start_run(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<StartRun>,
) -> Result<(StatusCode, Json<TagRunView>), ApiError> {
    let owner = owner(&state, admin).await?;
    Ok((
        StatusCode::CREATED,
        Json(runs::start(&state.db, &state.models().await?, owner, &body).await?),
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BatchPreviewQuery {
    pub model: String,
    /// Сколько тайтлов взять; без значения — все ещё не размеченные.
    pub limit: Option<i64>,
    /// Версия словаря (`v2` или `v3`); без значения — действующая.
    pub vocab_version: Option<String>,
    /// Пилотная выборка: франшизы вашего дневника и столько случайных голов франшиз.
    pub sample_heads: Option<i64>,
    /// Раздел каталога; без значения — аниме.
    #[serde(default)]
    pub media: MediaType,
}

/// Предпросмотр боевой разметки: сколько тайтлов уйдёт в пакет и примерно сколько это стоит.
#[utoipa::path(get, path = "/v1/admin/tags/batch/preview", operation_id = "tags_batch_preview", tag = "admin", security(("service_token" = [])), params(BatchPreviewQuery),
    responses(
        (status = 200, body = BatchPreview),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Такой модели нет", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn batch_preview(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiQuery(q): ApiQuery<BatchPreviewQuery>,
) -> Result<Json<BatchPreview>, ApiError> {
    let owner = owner(&state, admin).await?;
    let scope = Scope::parse(q.vocab_version.as_deref(), q.sample_heads, q.media)?;
    Ok(Json(
        batch::preview(
            &state.db,
            &state.models().await?,
            owner,
            &q.model,
            q.limit,
            &scope,
        )
        .await?,
    ))
}

/// Запустить боевую разметку каталога пакетом (Batch API, половина цены): компактный ответ, только теги. Идёт в фоне, результаты приходят от минут до суток.
#[utoipa::path(post, path = "/v1/admin/tags/batch", operation_id = "tags_start_batch", tag = "admin", security(("service_token" = [])),
    request_body = StartBatch,
    responses(
        (status = 201, body = TagRunView),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Такой модели нет", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Пакет уже идёт или размечать нечего", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn start_batch(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<StartBatch>,
) -> Result<(StatusCode, Json<TagRunView>), ApiError> {
    let owner = owner(&state, admin).await?;
    Ok((
        StatusCode::CREATED,
        Json(batch::start(&state.db, &state.models().await?, owner, &body).await?),
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ManualInstructionsQuery {
    /// Версия словаря (`v2` или `v3`); без значения — действующая.
    pub vocab_version: Option<String>,
    /// Раздел каталога; без значения — аниме.
    #[serde(default)]
    pub media: MediaType,
}

/// Инструкция для ручной разметки: вставляется в чат с моделью один раз перед первой порцией (когда API поставщика недоступен).
#[utoipa::path(get, path = "/v1/admin/tags/manual/instructions", operation_id = "tags_manual_instructions", tag = "admin", security(("service_token" = [])), params(ManualInstructionsQuery),
    responses((status = 200, body = ManualInstructions), (status = 400, body = Problem, content_type = "application/problem+json")))]
pub async fn manual_instructions(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiQuery(q): ApiQuery<ManualInstructionsQuery>,
) -> Result<Json<ManualInstructions>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(manual::instructions(
        q.vocab_version.as_deref(),
        q.media,
    )?))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ManualCardsQuery {
    /// Версия словаря (`v2` или `v3`); без значения — действующая.
    pub vocab_version: Option<String>,
    /// Пилотная выборка: франшизы вашего дневника и столько случайных голов франшиз (как у пакетной разметки).
    pub sample_heads: Option<i64>,
    /// Раздел каталога; без значения — аниме.
    #[serde(default)]
    pub media: MediaType,
    /// Сколько карточек в порции (1–100, по умолчанию 40).
    pub limit: Option<i64>,
}

/// Следующая порция карточек для ручной разметки: ещё не размеченные тайтлы выборки, самые популярные первыми.
#[utoipa::path(get, path = "/v1/admin/tags/manual/next", operation_id = "tags_manual_next", tag = "admin", security(("service_token" = [])), params(ManualCardsQuery),
    responses((status = 200, body = ManualCards), (status = 400, body = Problem, content_type = "application/problem+json")))]
pub async fn manual_next(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiQuery(q): ApiQuery<ManualCardsQuery>,
) -> Result<Json<ManualCards>, ApiError> {
    let owner = owner(&state, admin).await?;
    let scope = Scope::parse(q.vocab_version.as_deref(), q.sample_heads, q.media)?;
    Ok(Json(
        manual::next_cards(&state.db, owner, &scope, q.limit).await?,
    ))
}

/// Внести ответ модели: разбирается строго по словарю версии и сохраняется прогоном `manual:<метка>`.
#[utoipa::path(post, path = "/v1/admin/tags/manual/import", operation_id = "tags_manual_import", tag = "admin", security(("service_token" = [])),
    request_body = ManualImport,
    responses((status = 201, body = ManualImportResult), (status = 400, body = Problem, content_type = "application/problem+json")))]
pub async fn manual_import(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<ManualImport>,
) -> Result<(StatusCode, Json<ManualImportResult>), ApiError> {
    let owner = owner(&state, admin).await?;
    Ok((
        StatusCode::CREATED,
        Json(manual::import(&state.db, owner, &body).await?),
    ))
}

/// Последние прогоны.
#[utoipa::path(get, path = "/v1/admin/tags/runs", operation_id = "tags_list_runs", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = Vec<TagRunView>), (status = 403, body = Problem, content_type = "application/problem+json")))]
pub async fn list_runs(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<Vec<TagRunView>>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(runs::list(&state.db).await?))
}

/// Прогон: счётчики и стоимость (обновляются, пока он идёт).
#[utoipa::path(get, path = "/v1/admin/tags/runs/{id}", operation_id = "tags_get_run", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Прогон")),
    responses((status = 200, body = TagRunView), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn get_run(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<TagRunView>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(runs::get(&state.db, id).await?))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReviewParams {
    /// Только ещё не проверенные.
    pub unreviewed: Option<bool>,
    pub offset: Option<i64>,
    /// 1–50, по умолчанию 10.
    pub limit: Option<i64>,
}

/// Тайтлы прогона с тегами для проверки; знакомые из дневника идут первыми.
#[utoipa::path(get, path = "/v1/admin/tags/runs/{id}/titles", operation_id = "tags_review_page", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Прогон"), ReviewParams),
    responses((status = 200, body = TagReviewPage), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn review_page(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(p): ApiQuery<ReviewParams>,
) -> Result<Json<TagReviewPage>, ApiError> {
    owner(&state, admin).await?;
    runs::get(&state.db, id).await?;
    Ok(Json(
        review::page(
            &state.db,
            id,
            p.unreviewed.unwrap_or(false),
            p.offset.unwrap_or(0),
            p.limit.unwrap_or(10),
        )
        .await?,
    ))
}

/// Сохранить проверку тайтла: неверные теги и «чего не хватает». Неотмеченные теги считаются верными.
#[utoipa::path(put, path = "/v1/admin/tags/runs/{id}/titles/{title_id}/review", operation_id = "tags_review_save", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Прогон"), ("title_id" = i64, Path, description = "Тайтл")), request_body = PutTagReview,
    responses(
        (status = 200, body = TagReviewItem),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn review_save(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath((id, title_id)): ApiPath<(i64, i64)>,
    ApiJson(body): ApiJson<PutTagReview>,
) -> Result<Json<TagReviewItem>, ApiError> {
    let owner = owner(&state, admin).await?;
    Ok(Json(
        review::save(&state.db, owner, id, title_id, &body).await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MetricsParams {
    /// Второй прогон для сравнения согласованности (та же модель ещё раз или другая).
    pub compare: Option<i64>,
}

/// Метрики прогона: точность по вашей проверке, доля «неизвестно» и «по памяти», стоимость, согласованность с другим прогоном и польза тегов для
/// предсказания ваших оценок против одних жанров.
#[utoipa::path(get, path = "/v1/admin/tags/runs/{id}/metrics", operation_id = "tags_run_metrics", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Прогон"), MetricsParams),
    responses((status = 200, body = TagRunMetrics), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn run_metrics(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(p): ApiQuery<MetricsParams>,
) -> Result<Json<TagRunMetrics>, ApiError> {
    let owner = owner(&state, admin).await?;
    runs::get(&state.db, id).await?;
    if let Some(c) = p.compare {
        runs::get(&state.db, c).await?;
    }
    Ok(Json(
        metrics::run_metrics(&state.db, owner, id, p.compare).await?,
    ))
}
