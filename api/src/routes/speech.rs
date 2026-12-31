//! Голосовой ввод. Возвращаем редактируемый текст без изменения дневника.
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, header},
};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::ApiQuery,
    services::speech::{self, SpeechStatus, Transcript},
    state::AppState,
};

#[utoipa::path(
    get, path = "/v1/me/speech", operation_id = "get_speech_status", tag = "speech",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = SpeechStatus),
        (status = 404, description = "Серверное распознавание выключено", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Сервис недоступен", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn status(
    State(state): State<AppState>,
    _ctx: AuthContext,
) -> Result<Json<SpeechStatus>, ApiError> {
    Ok(Json(speech::status(&state).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SpeechQuery {
    /// Один код языка из ответа GET /v1/me/speech.
    pub lang: String,
}

/// Распознать запись без сохранения. Тело — PCM signed 16-bit little-endian, моно 16 кГц, без заголовка.
#[utoipa::path(
    post, path = "/v1/me/speech", operation_id = "transcribe_speech", tag = "speech",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(SpeechQuery),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses(
        (status = 200, body = Transcript),
        (status = 400, description = "Неверный язык или формат записи", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Серверное распознавание выключено", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Слишком длинная запись"),
        (status = 429, description = "Превышен лимит или занята очередь", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Сервис недоступен", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn transcribe(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(query): ApiQuery<SpeechQuery>,
    headers: HeaderMap,
    pcm: Bytes,
) -> Result<([(header::HeaderName, &'static str); 1], Json<Transcript>), ApiError> {
    let mime = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let result = speech::transcribe(&state, ctx.user_id, &query.lang, mime, pcm).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(result)))
}
