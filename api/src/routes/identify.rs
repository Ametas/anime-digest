//! «Что за аниме»: поиск тайтла по кадру. Хендлеры тонкие, правила — в `services::identify`. Пока функция выключена (`identify` в админке), ручки отвечают `404`,
//! как у остальных функций за флагом.

use axum::{Json, body::Bytes, extract::State};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::ApiQuery,
    services::identify::{self, IdentifyResponse, IdentifyStatus},
    state::AppState,
};

fn ensure_enabled(state: &AppState) -> Result<(), ApiError> {
    if state.providers.config().identify.get() {
        Ok(())
    } else {
        Err(ApiError::NotFound("not found".into()))
    }
}

/// Доступна ли функция и сколько поисков осталось сегодня. Сайт показывает пункт меню, только когда ответ `200`.
#[utoipa::path(
    get,
    path = "/v1/me/identify",
    operation_id = "get_identify_status",
    tag = "identify",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = IdentifyStatus),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn status(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<IdentifyStatus>, ApiError> {
    ensure_enabled(&state)?;
    Ok(Json(identify::status(&state, ctx.user_id).await))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct IdentifyParams {
    /// Кадр обрезан на устройстве (убраны подписи и интерфейс плеера): только для ответа и статистики.
    pub cropped: Option<bool>,
}

/// Найти тайтл по кадру: тело запроса — сам файл (JPEG, PNG, WebP или GIF до 10 МБ). Кадр сторонней службе поиска отправляется и не сохраняется.
#[utoipa::path(
    post,
    path = "/v1/me/identify",
    operation_id = "identify_frame",
    tag = "identify",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(IdentifyParams),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses(
        (status = 200, body = IdentifyResponse),
        (status = 400, description = "Не изображение или слишком большое", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Тело больше предела"),
        (status = 429, description = "Суточная квота пользователя или очередь поискового сервиса", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Поисковый сервис не отвечает", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn find(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(params): ApiQuery<IdentifyParams>,
    body: Bytes,
) -> Result<Json<IdentifyResponse>, ApiError> {
    ensure_enabled(&state)?;
    Ok(Json(
        identify::identify(
            &state,
            ctx.user_id,
            body.to_vec(),
            params.cropped.unwrap_or(false),
        )
        .await?,
    ))
}
