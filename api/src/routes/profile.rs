//! Профиль человека: свой и друга. Хендлеры тонкие, правила видимости — в `services::friends::profile` и `services::friends::access`.

use axum::{Json, extract::State};

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::ApiPath,
    services::friends::profile::{self, PersonProfile},
    state::AppState,
};

/// Свой профиль: итоги дневника, «смотрю сейчас», любимое, жанры, лента событий. Показывается целиком.
#[utoipa::path(
    get,
    path = "/v1/me/profile",
    operation_id = "get_my_profile",
    tag = "profile",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = PersonProfile))
)]
pub async fn mine(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<PersonProfile>, ApiError> {
    Ok(Json(profile::mine(&state.db, ctx.user_id).await?))
}

/// Профиль друга ровно в той мере, в какой он разрешил: итоги и «смотрит сейчас» с уровня `list`, оценки и любимое с `ratings`, лента с `history`. Чужая, удалённая
/// и заблокированная связь — единый `404`. Никнейма и тарифа друга в ответе нет.
#[utoipa::path(
    get,
    path = "/v1/me/friends/{link_id}/profile",
    operation_id = "get_friend_profile",
    tag = "profile",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("link_id" = i64, Path, description = "идентификатор связи")),
    responses(
        (status = 200, body = PersonProfile),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn of_friend(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(link): ApiPath<i64>,
) -> Result<Json<PersonProfile>, ApiError> {
    Ok(Json(
        profile::of_friend(&state.db, ctx.user_id, link).await?,
    ))
}
