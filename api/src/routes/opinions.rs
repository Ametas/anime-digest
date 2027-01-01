//! «Мнение маскота» в админке: запуск генерации, просмотр и одобрение текстов. Нужна админская сессия сайта. Хендлеры тонкие, правила —
//! в `services::opinions`.

use axum::{Extension, Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::arena::owner;
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::{
        opinions::{
            bulk::{self, OpinionBulk, OpinionsChanged},
            review::{self, OpinionFilter, OpinionItem, OpinionList, PutOpinion},
            runs::{self, MAX_TITLES, OpinionPreview, OpinionRun, StartOpinionRun},
        },
        providers::MediaType,
    },
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct OpinionsOverview {
    /// Модели, которыми можно писать.
    pub models: Vec<String>,
    /// Сколько тайтлов берёт один запуск.
    pub max_titles: i64,
    /// Ждут решения.
    pub drafts: i64,
    /// Из них с замечаниями проверки.
    pub flagged: i64,
    /// На сайте.
    pub approved: i64,
    /// Отклонены: следующий запуск напишет их заново.
    pub rejected: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApprovedCount {
    pub approved: u64,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OpinionPreviewQuery {
    pub model: String,
    pub limit: i64,
    /// Языки через запятую: `ru,en`.
    pub langs: String,
    /// Раздел каталога; без значения — аниме.
    #[serde(default)]
    pub media: MediaType,
}

/// Состояние текстов и доступные модели.
#[utoipa::path(get, path = "/v1/admin/opinions", operation_id = "opinions_overview", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = OpinionsOverview), (status = 403, body = Problem, content_type = "application/problem+json")))]
pub async fn overview(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<OpinionsOverview>, ApiError> {
    owner(&state, admin).await?;
    let (drafts, flagged, approved, rejected) = review::counts(&state.db).await?;
    let llm = state.models().await?;
    Ok(Json(OpinionsOverview {
        models: llm.config().models.iter().map(|m| m.id.clone()).collect(),
        max_titles: MAX_TITLES,
        drafts,
        flagged,
        approved,
        rejected,
    }))
}

/// Оценка запуска: сколько тайтлов и текстов, примерная цена. Ничего не тратит.
#[utoipa::path(get, path = "/v1/admin/opinions/preview", operation_id = "opinions_preview", tag = "admin", security(("service_token" = [])), params(OpinionPreviewQuery),
    responses(
        (status = 200, body = OpinionPreview),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Такой модели нет", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn preview(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiQuery(q): ApiQuery<OpinionPreviewQuery>,
) -> Result<Json<OpinionPreview>, ApiError> {
    owner(&state, admin).await?;
    let req = StartOpinionRun {
        model: q.model,
        limit: q.limit,
        langs: q.langs.split(',').map(str::to_owned).collect(),
        media: q.media,
    };
    Ok(Json(
        runs::preview(&state.db, &state.models().await?, &req).await?,
    ))
}

/// Последние запуски.
#[utoipa::path(get, path = "/v1/admin/opinions/runs", operation_id = "opinions_list_runs", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = [OpinionRun])))]
pub async fn list_runs(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<Vec<OpinionRun>>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(runs::list(&state.db).await?))
}

/// Запустить генерацию: самые популярные тайтлы без текста. Идёт в фоне.
#[utoipa::path(post, path = "/v1/admin/opinions/runs", operation_id = "opinions_start_run", tag = "admin", security(("service_token" = [])),
    request_body = StartOpinionRun,
    responses(
        (status = 201, body = OpinionRun),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Такой модели нет", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Запуск уже идёт или писать нечего", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn start_run(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<StartOpinionRun>,
) -> Result<(StatusCode, Json<OpinionRun>), ApiError> {
    let owner = owner(&state, admin).await?;
    Ok((
        StatusCode::CREATED,
        Json(runs::start(&state.db, &state.models().await?, owner, &body).await?),
    ))
}

/// Остановить запуск. Написанное остаётся.
#[utoipa::path(post, path = "/v1/admin/opinions/runs/{id}/stop", operation_id = "opinions_stop_run", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path)),
    responses((status = 200, body = OpinionRun), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn stop_run(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<OpinionRun>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(runs::stop(&state.db, id).await?))
}

/// Тексты в одном состоянии, популярные тайтлы сначала.
#[utoipa::path(get, path = "/v1/admin/opinions/texts", operation_id = "opinions_list_texts", tag = "admin", security(("service_token" = [])), params(OpinionFilter),
    responses((status = 200, body = OpinionList), (status = 400, body = Problem, content_type = "application/problem+json")))]
pub async fn list_texts(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiQuery(q): ApiQuery<OpinionFilter>,
) -> Result<Json<OpinionList>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(review::list(&state.db, &q).await?))
}

/// Сохранить текст и решение: одобрить, оставить черновиком или отклонить.
#[utoipa::path(put, path = "/v1/admin/opinions/texts/{title_id}/{lang}", operation_id = "opinions_save_text", tag = "admin", security(("service_token" = [])),
    params(("title_id" = i64, Path), ("lang" = String, Path)), request_body = PutOpinion,
    responses(
        (status = 200, body = OpinionItem),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn save_text(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath((title_id, lang)): ApiPath<(i64, String)>,
    ApiJson(body): ApiJson<PutOpinion>,
) -> Result<Json<OpinionItem>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(review::save(&state.db, title_id, &lang, &body).await?))
}

/// Одобрить все черновики, к которым у проверки нет замечаний.
#[utoipa::path(post, path = "/v1/admin/opinions/approve", operation_id = "opinions_approve_clean", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = ApprovedCount)))]
pub async fn approve_clean(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<ApprovedCount>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(ApprovedCount {
        approved: review::approve_clean(&state.db).await?,
    }))
}

/// Одно действие над несколькими текстами: одобрить, убрать с сайта, переписать, удалить или отдать другому маскоту.
#[utoipa::path(post, path = "/v1/admin/opinions/bulk", operation_id = "opinions_bulk", tag = "admin", security(("service_token" = [])),
    request_body = OpinionBulk,
    responses((status = 200, body = OpinionsChanged), (status = 400, body = Problem, content_type = "application/problem+json")))]
pub async fn bulk(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<OpinionBulk>,
) -> Result<Json<OpinionsChanged>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(OpinionsChanged {
        changed: bulk::apply(&state.db, &body).await?,
    }))
}
