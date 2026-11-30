use super::*;

/// Мои подписки на выход русской озвучки и остаток лимита. `404`, если функция выключена (флаг или недопущенный источник озвучки).
#[utoipa::path(
    get,
    path = "/v1/me/diary/dub-subscriptions",
    operation_id = "list_dub_subscriptions",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = DubSubscriptions),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_dub_subscriptions(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<DubSubscriptions>, ApiError> {
    let mut list = dub::list(&state.db, state.providers.config(), ctx.user_id).await?;
    catalog::personal::decorate_briefs(
        &state.db,
        state.providers.config(),
        ctx.user_id,
        list.items.iter_mut().map(|i| &mut i.title).collect(),
    )
    .await?;
    Ok(Json(list))
}

/// Подписаться на выход русской озвучки тайтла (идемпотентно). Лимит числа подписок задаёт тариф. Нельзя подписаться на тайтл без озвучки (`409`).
#[utoipa::path(
    put,
    path = "/v1/me/diary/dub-subscriptions/{title_id}",
    operation_id = "subscribe_dub",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла в каталоге")),
    responses(
        (status = 201, description = "Подписка создана", body = DubSubscribeResult),
        (status = 200, description = "Подписка уже была", body = DubSubscribeResult),
        (status = 404, description = "Функция выключена, тайтла нет, он скрыт или 18+", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "У тайтла нет русской озвучки (dub_unavailable)", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Лимит подписок тарифа (limit_exceeded)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn subscribe_dub(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<(StatusCode, Json<DubSubscribeResult>), ApiError> {
    let r = dub::subscribe(&state.db, state.providers.config(), ctx.user_id, title_id).await?;
    let code = if r.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((code, Json(r)))
}

/// Отписаться от выхода русской озвучки тайтла (идемпотентно).
#[utoipa::path(
    delete,
    path = "/v1/me/diary/dub-subscriptions/{title_id}",
    operation_id = "unsubscribe_dub",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла в каталоге")),
    responses(
        (status = 204, description = "Подписки больше нет"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn unsubscribe_dub(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    dub::unsubscribe(&state.db, state.providers.config(), ctx.user_id, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
