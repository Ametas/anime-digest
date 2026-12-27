//! Расписание выхода серий для сайта. Хендлер тонкий, правила — в `services::schedule`.

use axum::{Json, extract::State};
use chrono::NaiveDate;
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::ApiQuery,
    services::schedule::{self, Schedule, ScheduleKind, ScheduleScope, Window},
    state::AppState,
};

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ScheduleParams {
    /// Первый день окна (`YYYY-MM-DD`, в часовом поясе пользователя); по умолчанию сегодня.
    pub from: Option<NaiveDate>,
    /// Последний день окна включительно; по умолчанию `from` + 6 дней. Окно не длиннее 31 дня.
    pub to: Option<NaiveDate>,
    /// Только один вид события: `air_jp` (эфир в Японии) или `dub_ru` (русская озвучка).
    pub kind: Option<ScheduleKind>,
    /// `mine` (по умолчанию) — «Смотрю» и подписки, `catalog` — всё расписание каталога.
    #[serde(default)]
    #[param(inline)]
    pub scope: ScheduleScope,
}

/// Расписание выхода серий по дням часового пояса пользователя: по тайтлам, которые он смотрит («Смотрю») или на которые подписан, либо по всему каталогу.
/// Читается из собранного воркером, источники не опрашиваются; `approximate = true`, если расписание могло устареть или не собрано.
/// 18+ и скрытые тайтлы не возвращаются.
#[utoipa::path(
    get,
    path = "/v1/me/schedule",
    operation_id = "get_schedule",
    tag = "schedule",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(ScheduleParams),
    responses((status = 200, body = Schedule), (status = 400, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<ScheduleParams>,
) -> Result<Json<Schedule>, ApiError> {
    Ok(Json(
        schedule::get(
            &state.db,
            state.providers.config(),
            ctx.user_id,
            Window {
                from: p.from,
                to: p.to,
                kind: p.kind,
                scope: p.scope,
            },
        )
        .await?,
    ))
}
