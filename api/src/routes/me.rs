//! Пользовательские эндпоинты: бот действует от имени пользователя (`X-On-Behalf-Of`).

use axum::{Json, body::Bytes, extract::State};

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::{
        diary,
        entitlements::{self, Entitlements, FeatureState, UsageRequest, UsageResult},
        referrals::{self, ReferralInfo},
        users::{
            self, BotState, BotStateRequest, Features, PatchProfile, Profile, PutSettings, Settings,
        },
    },
    state::AppState,
};

/// Профиль с включёнными функциями: их знает приложение, а не база.
fn with_features(state: &AppState, mut profile: Profile) -> Json<Profile> {
    let config = state.providers.config();
    profile.features = Features {
        recommendations: config.recommendations.get(),
        identify: config.identify.get(),
    };
    Json(profile)
}

/// Профиль и общие настройки. Пользователь создаётся при первом обращении.
#[utoipa::path(
    get,
    path = "/v1/me",
    tag = "me",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = Profile),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get_me(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<Profile>, ApiError> {
    let profile = users::profile(&state.db, ctx.user_id).await?;
    Ok(with_features(&state, profile))
}

/// Изменить часовой пояс (IANA), язык и имя. Передавать нужно только меняемые поля.
#[utoipa::path(
    patch,
    path = "/v1/me",
    tag = "me",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PatchProfile,
    responses(
        (status = 200, body = Profile),
        (status = 400, description = "Неизвестный часовой пояс, язык и т.п. (код invalid_payload)", body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn patch_me(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<PatchProfile>,
) -> Result<Json<Profile>, ApiError> {
    let languages = &state.config.supported_languages;
    let profile = users::patch_profile(&state.db, languages, ctx.user_id, body).await?;
    Ok(with_features(&state, profile))
}

/// Заменить общие настройки: время дайджеста, тихие часы, общий выключатель уведомлений.
#[utoipa::path(
    put,
    path = "/v1/me/settings",
    tag = "me",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PutSettings,
    responses(
        (status = 200, body = Settings),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn put_settings(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<PutSettings>,
) -> Result<Json<Settings>, ApiError> {
    Ok(Json(
        users::put_settings(&state.db, ctx.user_id, body).await?,
    ))
}

/// Бот сообщает факт про пользователя: старт, активность, блокировка, разблокировка. Нужно для рассылок («кому можно писать»).
#[utoipa::path(
    post,
    path = "/v1/me/bot-state",
    tag = "me",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = BotStateRequest,
    responses(
        (status = 200, body = BotState),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn bot_state(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<BotStateRequest>,
) -> Result<Json<BotState>, ApiError> {
    Ok(Json(users::bot_state(&state.db, &ctx, body).await?))
}

/// Мой тариф и все мои фичи с остатками лимитов. Кеша нет: данные всегда свежие.
#[utoipa::path(
    get,
    path = "/v1/me/entitlements",
    tag = "entitlements",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = Entitlements),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get_entitlements(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<Entitlements>, ApiError> {
    let mut all = entitlements::entitlements(&state.db, ctx.user_id).await?;
    let hidden = diary::hidden_features(state.providers.config());
    all.features.retain(|f| !hidden.contains(&f.key.as_str()));
    Ok(Json(all))
}

/// Состояние одной фичи по ключу (например `diary.max_entries`).
#[utoipa::path(
    get,
    path = "/v1/me/features/{key}",
    tag = "entitlements",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("key" = String, Path, description = "Ключ фичи `<бот>.<фича>`")),
    responses(
        (status = 200, body = FeatureState),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get_feature(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(key): ApiPath<String>,
) -> Result<Json<FeatureState>, ApiError> {
    entitlements::feature(&state.db, ctx.user_id, &key)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound(format!("feature {key} not found")))
}

/// Атомарно потребить лимит: счётчик растёт не выше предела (одна SQL-операция). Исчерпан: 429 `limit_exceeded`;
/// фича выключена на тарифе: 403 `feature_disabled`.
#[utoipa::path(
    post,
    path = "/v1/me/usage/{key}",
    tag = "entitlements",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("key" = String, Path, description = "Ключ лимитной фичи")),
    request_body(content = UsageRequest, description = "Тело можно не передавать: по умолчанию 1 единица"),
    responses(
        (status = 200, body = UsageResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "feature_disabled или нет прав", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "limit_exceeded или rate_limited", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn post_usage(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(key): ApiPath<String>,
    body: Bytes,
) -> Result<Json<UsageResult>, ApiError> {
    // Тело необязательно: пустое = одна единица.
    let amount = if body.iter().all(u8::is_ascii_whitespace) {
        None
    } else {
        serde_json::from_slice::<UsageRequest>(&body)
            .map_err(|e| ApiError::invalid(e.to_string()))?
            .amount
    };
    Ok(Json(
        entitlements::consume(&state.db, ctx.user_id, &key, amount).await?,
    ))
}

/// Мой код приглашения и статистика приглашённых.
#[utoipa::path(
    get,
    path = "/v1/me/referrals",
    tag = "me",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = ReferralInfo),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get_referrals(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<ReferralInfo>, ApiError> {
    Ok(Json(
        referrals::info(&state.db, &state.config.referral, ctx.user_id).await?,
    ))
}
