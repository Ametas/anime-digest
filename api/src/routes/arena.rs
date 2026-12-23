//! Арена моделей в админке (R6): слепое сравнение двух моделей на запросах владельца. Нужна админская сессия сайта: контекст берётся из дневника
//! вошедшего администратора, а служебный токен дневника не имеет. Хендлеры тонкие, правила — в `services::arena`.

use axum::{Extension, Json, extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::arena::{
        self, ArenaBattle, ArenaBattleList, ArenaSettings, ArenaStats, ArenaStatus, PutArenaSetting,
    },
    state::AppState,
};

/// Пользователь-владелец арены: тот, кто вошёл в админку по сессии.
pub(super) async fn owner(
    state: &AppState,
    admin: Option<Extension<AdminUser>>,
) -> Result<i64, ApiError> {
    let Some(Extension(admin)) = admin else {
        return Err(ApiError::Forbidden(
            "the arena needs an admin session of the site".into(),
        ));
    };
    sqlx::query_scalar::<_, i64>(
        "select user_id from hub.identities where provider = 'telegram' and external_id = $1",
    )
    .bind(admin.telegram_id.to_string())
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::Forbidden("the admin has no account".into()))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ArenaTextBody {
    /// Запрос владельца, до 4000 знаков.
    pub text: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ArenaStartBody {
    /// Запрос владельца, до 4000 знаков.
    pub text: String,
    /// Характер маскота для этого диалога; не задан — первый из `personas` состояния арены.
    #[serde(default)]
    pub persona: Option<arena::Mascot>,
    /// Из каких подключённых моделей выбирать (id из настроек арены): не задано — из всех; одна — одиночный диалог с ней; две и больше —
    /// случайная пара из них вслепую.
    #[serde(default)]
    pub models: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutSiteModel {
    /// Id подключённой модели (как в `models` настроек арены).
    pub model: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutSiteGuard {
    /// Идентификатор подключённой модели; `null` выключает проверку вопросов.
    pub model: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ArenaVoteBody {
    /// Сравнение: `a`, `b`, `tie` (одинаково хороши) или `bad` (обе плохие); одиночный диалог: `good` или `bad`.
    pub vote: String,
}

/// Состояние арены: хватает ли моделей и сколько ходов осталось на сегодня.
#[utoipa::path(get, path = "/v1/admin/arena", operation_id = "arena_status", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = ArenaStatus), (status = 403, body = Problem, content_type = "application/problem+json")))]
pub async fn status(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<ArenaStatus>, ApiError> {
    let owner = owner(&state, admin).await?;
    Ok(Json(
        arena::status(&state.db, &state.models().await?, owner).await?,
    ))
}

/// Начать диалог: две случайные модели отвечают на запрос, их названия скрыты до оценки; если подключена одна модель — одиночный диалог.
/// Характер маскота выбирается для диалога.
#[utoipa::path(post, path = "/v1/admin/arena/battles", operation_id = "arena_start_battle", tag = "admin", security(("service_token" = [])),
    request_body = ArenaStartBody,
    responses(
        (status = 201, body = ArenaBattle),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Нет ни одной подключённой модели", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Исчерпан дневной лимит ходов", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn start(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<ArenaStartBody>,
) -> Result<(StatusCode, Json<ArenaBattle>), ApiError> {
    let owner = owner(&state, admin).await?;
    Ok((
        StatusCode::CREATED,
        Json(
            arena::start(
                &state.db,
                &state.models().await?,
                owner,
                &body.text,
                body.persona.unwrap_or_default(),
                &body.models,
            )
            .await?,
        ),
    ))
}

/// Последние диалоги; названия моделей только у оценённых.
#[utoipa::path(get, path = "/v1/admin/arena/battles", operation_id = "arena_list_battles", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = ArenaBattleList), (status = 403, body = Problem, content_type = "application/problem+json")))]
pub async fn list(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<ArenaBattleList>, ApiError> {
    let owner = owner(&state, admin).await?;
    Ok(Json(arena::list(&state.db, owner).await?))
}

/// Диалог целиком; расходы и названия моделей показываются после оценки.
#[utoipa::path(get, path = "/v1/admin/arena/battles/{id}", operation_id = "arena_get_battle", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Идентификатор диалога")),
    responses((status = 200, body = ArenaBattle), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn get(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ArenaBattle>, ApiError> {
    let owner = owner(&state, admin).await?;
    Ok(Json(arena::get(&state.db, owner, id).await?))
}

/// Следующий ход: каждая модель продолжает свой собственный разговор.
#[utoipa::path(post, path = "/v1/admin/arena/battles/{id}/turns", operation_id = "arena_battle_turn", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Идентификатор диалога")), request_body = ArenaTextBody,
    responses(
        (status = 200, body = ArenaBattle),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Диалог уже оценён или ходов больше нет", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn turn(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<ArenaTextBody>,
) -> Result<Json<ArenaBattle>, ApiError> {
    let owner = owner(&state, admin).await?;
    Ok(Json(
        arena::continue_battle(&state.db, &state.models().await?, owner, id, &body.text).await?,
    ))
}

/// Оценить диалог вслепую: раскрывает модели, расходы и закрывает диалог.
#[utoipa::path(post, path = "/v1/admin/arena/battles/{id}/vote", operation_id = "arena_battle_vote", tag = "admin", security(("service_token" = [])),
    params(("id" = i64, Path, description = "Идентификатор диалога")), request_body = ArenaVoteBody,
    responses(
        (status = 200, body = ArenaBattle),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Диалог уже оценён", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn vote(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<ArenaVoteBody>,
) -> Result<Json<ArenaBattle>, ApiError> {
    let owner = owner(&state, admin).await?;
    Ok(Json(arena::vote(&state.db, owner, id, &body.vote).await?))
}

/// Сводка по моделям: исходы оценённых диалогов, стоимость, задержка, доля кэша.
#[utoipa::path(get, path = "/v1/admin/arena/stats", operation_id = "arena_stats", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = ArenaStats), (status = 403, body = Problem, content_type = "application/problem+json")))]
pub async fn stats(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<ArenaStats>, ApiError> {
    let owner = owner(&state, admin).await?;
    Ok(Json(arena::stats(&state.db, owner).await?))
}

/// Настройки арены: усилие Claude по моделям.
#[utoipa::path(get, path = "/v1/admin/arena/settings", operation_id = "arena_settings", tag = "admin", security(("service_token" = [])),
    responses((status = 200, body = ArenaSettings), (status = 403, body = Problem, content_type = "application/problem+json")))]
pub async fn settings(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<ArenaSettings>, ApiError> {
    owner(&state, admin).await?;
    Ok(Json(
        arena::settings::get(&state.db, &state.models().await?).await?,
    ))
}

/// Выбрать модель ИИ-подбора на сайте: одна на всех пользователей, действует на следующие вопросы.
#[utoipa::path(put, path = "/v1/admin/arena/site-model", operation_id = "arena_put_site_model", tag = "admin", security(("service_token" = [])),
    request_body = PutSiteModel,
    responses(
        (status = 200, body = ArenaSettings),
        (status = 400, description = "Такой модели нет в подключённых", body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn put_site_model(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<PutSiteModel>,
) -> Result<Json<ArenaSettings>, ApiError> {
    let owner = owner(&state, admin).await?;
    let active = state.models().await?;
    crate::services::recommend::ai_chat::set_site_model(&state.db, &active, owner, &body.model)
        .await?;
    Ok(Json(arena::settings::get(&state.db, &active).await?))
}

/// Выбрать модель, которая проверяет вопросы в чате сайта до основной; `null` выключает проверку.
#[utoipa::path(put, path = "/v1/admin/arena/site-guard", operation_id = "arena_put_site_guard", tag = "admin", security(("service_token" = [])),
    request_body = PutSiteGuard,
    responses(
        (status = 200, body = ArenaSettings),
        (status = 400, description = "Такой модели нет в подключённых", body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn put_site_guard(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<PutSiteGuard>,
) -> Result<Json<ArenaSettings>, ApiError> {
    let owner = owner(&state, admin).await?;
    let active = state.models().await?;
    crate::services::recommend::ai_guard::set_model(
        &state.db,
        &active,
        owner,
        body.model.as_deref(),
    )
    .await?;
    Ok(Json(arena::settings::get(&state.db, &active).await?))
}

/// Задать усилие модели (`null` возвращает умолчание). Действует на новые диалоги; в уже начатых усилие не меняется.
#[utoipa::path(put, path = "/v1/admin/arena/settings", operation_id = "arena_put_setting", tag = "admin", security(("service_token" = [])),
    request_body = PutArenaSetting,
    responses(
        (status = 200, body = ArenaSettings),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Такой модели нет в настройках", body = Problem, content_type = "application/problem+json"),
    ))]
pub async fn put_setting(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<PutArenaSetting>,
) -> Result<Json<ArenaSettings>, ApiError> {
    let owner = owner(&state, admin).await?;
    Ok(Json(
        arena::settings::put(&state.db, &state.models().await?, owner, &body).await?,
    ))
}
