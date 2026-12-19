//! Приём отчётов CSP от браузеров и сводка для админки (S1, `docs/web-design.md`, §6.5а).

use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};

use crate::{
    auth::web,
    error::{ApiError, Problem},
    services::csp::{self, CspReportList},
    state::AppState,
};

/// Сколько запросов с отчётами в минуту принимаем с одного IP: браузер шлёт их пачками, этого хватает с запасом.
const REPORTS_PER_MIN: u32 = 60;

/// Отчёт браузера о нарушении политики CSP: старый формат `report-uri` (`application/csp-report`) и Reporting API
/// (`application/reports+json`). Без входа и без cookie. Ответ всегда `204`: отправителю нечего узнавать, даже при отказе лимита
/// и испорченном теле. Тело — до 16 КБ.
#[utoipa::path(
    post,
    path = "/v1/public/csp-report",
    operation_id = "csp_report",
    tag = "public",
    request_body(content = String, description = "Отчёт браузера (JSON)", content_type = "application/csp-report"),
    responses((status = 204, description = "Принято (или отброшено)"), (status = 413, body = Problem, content_type = "application/problem+json"))
)]
pub async fn report(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> StatusCode {
    if body.len() > csp::MAX_BODY_BYTES {
        return StatusCode::NO_CONTENT;
    }
    if state
        .limiter
        .check("csp", &web::client_ip(&headers), REPORTS_PER_MIN)
        .await
        .is_err()
    {
        return StatusCode::NO_CONTENT;
    }
    for violation in csp::parse(&body) {
        if let Err(err) = csp::record(&state.db, &violation).await {
            tracing::warn!(error = %err, "csp report was not recorded");
            break;
        }
    }
    StatusCode::NO_CONTENT
}

/// Сводка нарушений CSP по сигнатурам: свежие сверху (до 200). Шум расширений сюда не попадает.
#[utoipa::path(
    get,
    path = "/v1/admin/csp-reports",
    operation_id = "admin_csp_reports",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = CspReportList), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn admin_list(State(state): State<AppState>) -> Result<Json<CspReportList>, ApiError> {
    Ok(Json(csp::list(&state.db).await?))
}
