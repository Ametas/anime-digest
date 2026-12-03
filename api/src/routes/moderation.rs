//! Эндпоинты бота модерации (scope `moderation`): вердикты по сайтам из ссылок «где смотрел». Без `X-On-Behalf-Of`: действует сервис,
//! права админа чата бот проверяет сам, а Telegram id админа передаёт для журнала аудита.

use axum::{Json, extract::State};

use crate::{
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::diary::watch_link::{self, PutVerdict, SiteReview},
    state::AppState,
};

/// Вынести вердикт по сайту. Первый вердикт окончательный: если по сайту уже решено, в ответе `changed = false` и действующее решение.
#[utoipa::path(
    post,
    path = "/v1/moderation/site-reviews/{id}/verdict",
    operation_id = "put_site_verdict",
    tag = "moderation",
    security(("service_token" = [])),
    params(("id" = i64, Path, description = "id проверки (`site_id` из события `moderation.site_review`)")),
    request_body = PutVerdict,
    responses(
        (status = 200, body = SiteReview),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn put_site_verdict(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<PutVerdict>,
) -> Result<Json<SiteReview>, ApiError> {
    Ok(Json(watch_link::decide(&state.db, id, body).await?))
}
