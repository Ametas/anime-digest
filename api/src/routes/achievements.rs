//! Достижения пользователя (правила и расчёт — `services::diary::achievements`).
use axum::{
    Json,
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiPath, ApiQuery},
    services::diary::achievements::{
        self, AchievementQuery, AchievementRarity, Achievements, custom_svg, icons,
    },
    state::AppState,
};

/// Прогресс по текущему дневнику. За календарный год учитываются только события активности без импорта.
#[utoipa::path(
    get,
    path = "/v1/me/achievements",
    tag = "achievements",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(AchievementQuery),
    responses((status = 200, body = Achievements),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn my_achievements(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(q): ApiQuery<AchievementQuery>,
) -> Result<Json<Achievements>, ApiError> {
    Ok(Json(achievements::get(&state.db, ctx.user_id, q).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ArtQuery {
    /// Разрешение иконки: 128, 256 (по умолчанию), 512 или 1024; отдаётся ближайший сохранённый уровень не меньше запрошенного.
    pub size: Option<u32>,
}

/// Картинка награды с загруженной иконкой (SVG: фон, иконка и рамка редкости). Ссылку отдают коллекция и полка профиля; она не меняется,
/// пока не меняется иконка, поэтому кешируется надолго. Иконка выключенного правила не отдаётся.
#[utoipa::path(
    get,
    path = "/v1/achievements/art/{icon_id}/{rarity}",
    tag = "achievements",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("icon_id" = Uuid, Path), ("rarity" = String, Path, description = "common, uncommon, rare, epic, legendary, mythic"), ArtQuery),
    responses((status = 200, content_type = "image/svg+xml", body = String), (status = 404, body = Problem))
)]
pub async fn art(
    State(state): State<AppState>,
    _ctx: AuthContext,
    ApiPath((id, rarity)): ApiPath<(Uuid, String)>,
    ApiQuery(q): ApiQuery<ArtQuery>,
) -> Result<Response, ApiError> {
    art_response(&state, id, &rarity, q.size).await
}

/// Тело ответа с картинкой награды; общее для сайта и админки (у админа своя сессия и свой маршрут).
pub(crate) async fn art_response(
    state: &AppState,
    id: Uuid,
    rarity: &str,
    size: Option<u32>,
) -> Result<Response, ApiError> {
    let rarity =
        AchievementRarity::parse(rarity).ok_or_else(|| ApiError::NotFound("not found".into()))?;
    let png = icons::level(&state.db, id, size.unwrap_or(256))
        .await?
        .ok_or_else(|| ApiError::NotFound("not found".into()))?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/svg+xml"),
            (header::CACHE_CONTROL, "private, max-age=31536000, immutable"),
            // собственная политика: картинка встроена как data:, больше ничего не грузится и не исполняется
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'; img-src data:; style-src 'unsafe-inline'; frame-ancestors 'none'"),
        ],
        custom_svg(rarity, &png),
    )
        .into_response())
}
