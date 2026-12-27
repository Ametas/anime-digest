//! Проверка моделей на кадрах из аниме (`services::arena::frames`): набор, отметки владельца, опрос моделей, картинки. Нужна админская сессия, как у арены.

use axum::{
    Extension, Json,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::arena::owner;
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::arena::frames::{self, FrameMark, FramePickers, FrameTest, PutFramePickers},
    state::AppState,
};

/// Последний набор кадров.
#[derive(Debug, Serialize, ToSchema)]
pub struct FrameTestState {
    /// `null` — ни одного набора ещё не собирали.
    pub test: Option<FrameTest>,
    /// Кто выбирает кадры для слайдов канала.
    pub pickers: FramePickers,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutFrameMark {
    /// `null` снимает отметку.
    pub mark: Option<FrameMark>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AskFrameModels {
    /// Подключённые модели (id из настроек арены), от одной до четырёх.
    pub models: Vec<String>,
}

/// Последний набор: кадры, отметки владельца, а после опроса ещё и выбор моделей с итогами.
#[utoipa::path(get, path = "/v1/admin/arena/frames", operation_id = "frame_test", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = FrameTestState), (status = 403, body = Problem, content_type = "application/problem+json")))]
pub async fn latest(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<FrameTestState>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(current(&state).await?))
}

async fn current(state: &AppState) -> Result<FrameTestState, ApiError> {
    let llm = state.models().await?;
    Ok(FrameTestState {
        test: frames::latest(&state.db).await?,
        pickers: frames::pickers(&state.db, &llm).await?,
    })
}

/// Кто выбирает кадры для постов канала. `main: null` — снова лучшие по последней проверке.
#[utoipa::path(put, path = "/v1/admin/arena/frames/pickers", operation_id = "put_frame_pickers", tag = "admin", security(("service_token" = [])), request_body = PutFramePickers,
    responses(
        (status = 200, body = FrameTestState),
        (status = 400, description = "Обе модели одинаковы", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Модель не подключена", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn put_pickers(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<PutFramePickers>,
) -> Result<Json<FrameTestState>, ApiError> {
    let owner = owner(&state, admin).await?;
    let llm = state.models().await?;
    frames::put_pickers(&state.db, &llm, owner, body).await?;
    Ok(Json(current(&state).await?))
}

/// Собрать новый набор: десять тайтлов по двенадцать кадров. Прошлый набор остаётся в базе, но больше не показывается.
#[utoipa::path(post, path = "/v1/admin/arena/frames", operation_id = "create_frame_test", tag = "admin", security(("service_token" = [])),
    responses(
        (status = 201, body = FrameTest),
        (status = 409, description = "В каталоге нет новых тайтлов, у которых хватает кадров", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Источник кадров недоступен или выключен", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn create(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<(StatusCode, Json<FrameTest>), ApiError> {
    let owner = owner(&state, admin).await?;
    let id = frames::create(&state, owner).await?;
    Ok((StatusCode::CREATED, Json(frames::get(&state.db, id).await?)))
}

/// Отметить кадр. После опроса моделей отметки закрыты: иначе их ответы повлияли бы на оценку.
#[utoipa::path(put, path = "/v1/admin/arena/frames/{id}/marks/{frame}", operation_id = "put_frame_mark", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Идентификатор набора"), ("frame" = String, Path, description = "Идентификатор кадра")), request_body = PutFrameMark,
    responses(
        (status = 200, body = FrameTest),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Моделей уже спросили", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn mark(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath((id, frame)): ApiPath<(i64, String)>,
    ApiJson(body): ApiJson<PutFrameMark>,
) -> Result<Json<FrameTest>, ApiError> {
    owner(&state, admin).await?;
    frames::mark(&state.db, id, &frame, body.mark).await?;
    Ok(Json(frames::get(&state.db, id).await?))
}

/// Спросить модели. Отвечают в фоне, ход виден в наборе; повторный запуск спрашивает только то, на что ответа нет.
#[utoipa::path(post, path = "/v1/admin/arena/frames/{id}/ask", operation_id = "ask_frame_models", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Идентификатор набора")), request_body = AskFrameModels,
    responses(
        (status = 202, body = FrameTest),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Мало отметок или опрос уже идёт", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn ask(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<AskFrameModels>,
) -> Result<(StatusCode, Json<FrameTest>), ApiError> {
    owner(&state, admin).await?;
    frames::ask(&state, id, &body.models).await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(frames::get(&state.db, id).await?),
    ))
}

/// Уменьшенный кадр (JPEG). Кадр набора не меняется, поэтому браузер хранит его сутки.
#[utoipa::path(get, path = "/v1/admin/arena/frames/{id}/pictures/{frame}", operation_id = "frame_picture", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Идентификатор набора"), ("frame" = String, Path, description = "Идентификатор кадра")),
    responses(
        (status = 200, description = "Картинка", content_type = "image/jpeg"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn picture(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath((id, frame)): ApiPath<(i64, String)>,
) -> Result<Response, ApiError> {
    owner(&state, admin).await?;
    let data = frames::picture(&state, id, &frame).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "private, max-age=86400"),
        ],
        data,
    )
        .into_response())
}
