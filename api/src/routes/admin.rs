//! Заготовка админки (scope `admin`): просмотр, выдача и отзыв подписок с записью в `hub.audit_log`.

use axum::{Extension, Json, extract::State, http::StatusCode};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    auth::{AdminUser, Principal},
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::{
        admin::{self, AdminUserView, GrantRequest, RevokeResult},
        billing::SubscriptionInfo,
        catalog::{
            admin::{
                self as catalog_admin, DetachBody, PinBody, ProvidersHealth, PurgeBody,
                PurgeResult, QuarantineList, QuarantineQuery, UnlinkBody, UnlinkResult,
            },
            admin_coverage::{self, FranchiseCoverage},
            franchise_link::{DetachResult, DissolveResult},
            vibix::{self, VibixSettings},
        },
    },
    state::AppState,
};

/// Кто вошёл в админку.
#[derive(Debug, Serialize, ToSchema)]
pub struct AdminMe {
    /// Имя принципала: `admin:tg<id>` для сессии админки, `admin:<имя>` для служебного токена.
    pub name: String,
    /// Telegram id администратора; у служебного токена нет.
    pub telegram_id: Option<i64>,
}

/// Текущий администратор: имя в аудите и Telegram id. Страница админки показывает его в шапке.
#[utoipa::path(
    get,
    path = "/v1/admin/me",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = AdminMe), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn me(
    Extension(principal): Extension<Principal>,
    admin: Option<Extension<AdminUser>>,
) -> Json<AdminMe> {
    Json(AdminMe {
        name: principal.name,
        telegram_id: admin.map(|Extension(a)| a.telegram_id),
    })
}

/// Пользователь по Telegram id: профиль, тариф, подписки, последние платежи.
#[utoipa::path(
    get,
    path = "/v1/admin/users/{telegram_id}",
    tag = "admin",
    security(("service_token" = [])),
    params(("telegram_id" = i64, Path, description = "Telegram id пользователя; у аккаунта без Telegram — минус его `user_id`")),
    responses(
        (status = 200, body = AdminUserView),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn view_user(
    State(state): State<AppState>,
    ApiPath(telegram_id): ApiPath<i64>,
) -> Result<Json<AdminUserView>, ApiError> {
    Ok(Json(admin::view_user(&state.db, telegram_id).await?))
}

/// Выдать подписку (источник `grant`). Период начинается с конца уже активной подписки того же тарифа.
#[utoipa::path(
    post,
    path = "/v1/admin/users/{telegram_id}/subscriptions",
    tag = "admin",
    security(("service_token" = [])),
    params(("telegram_id" = i64, Path, description = "Telegram id пользователя; у аккаунта без Telegram — минус его `user_id`")),
    request_body = GrantRequest,
    responses(
        (status = 200, body = SubscriptionInfo),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn grant(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(telegram_id): ApiPath<i64>,
    ApiJson(body): ApiJson<GrantRequest>,
) -> Result<Json<SubscriptionInfo>, ApiError> {
    Ok(Json(
        admin::grant(&state.db, &principal.name, telegram_id, body).await?,
    ))
}

/// Отозвать подписку. Для подписок с автопродлением Telegram нужно ещё отменить в самом Telegram (см. поле в ответе).
#[utoipa::path(
    delete,
    path = "/v1/admin/subscriptions/{id}",
    tag = "admin",
    security(("service_token" = [])),
    params(("id" = i64, Path, description = "id подписки")),
    responses(
        (status = 200, body = RevokeResult),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn revoke(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<RevokeResult>, ApiError> {
    Ok(Json(admin::revoke(&state.db, &principal.name, id).await?))
}

/// Здоровье источников каталога: включён ли, возможности, выключатель, пауза после 429, счётчики, последняя ошибка.
#[utoipa::path(
    get,
    path = "/v1/admin/catalog/providers",
    tag = "admin",
    security(("service_token" = [])),
    responses(
        (status = 200, body = ProvidersHealth),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn catalog_providers(State(state): State<AppState>) -> Json<ProvidersHealth> {
    Json(catalog_admin::health(&state.providers).await)
}

/// Тело переключения источника.
#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProviderSwitchBody {
    /// `true`/`false` — включить или выключить источник (сильнее `.env`); `null` — снять переключатель и вернуть значение из `.env`.
    pub enabled: Option<bool>,
}

/// Включить или выключить источник каталога на ходу. Переключатель сильнее `CATALOG_PROVIDERS`, но не сильнее политики источников и учётных
/// данных: недопущенный или без ключа источник включить нельзя (`409`). API и воркер подхватывают изменение за секунды.
#[utoipa::path(
    put,
    path = "/v1/admin/catalog/providers/{code}",
    operation_id = "admin_provider_switch",
    tag = "admin",
    security(("service_token" = [])),
    params(("code" = String, Path, description = "Код источника: shikimori, anilist, mal, anilibria, annict, kitsu, yummyanime, mangaupdates")),
    request_body = ProviderSwitchBody,
    responses(
        (status = 200, body = ProvidersHealth),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Источник нельзя включить: политика не допускает или нет учётных данных", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn catalog_provider_switch(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    axum::extract::Path(code): axum::extract::Path<String>,
    Json(body): Json<ProviderSwitchBody>,
) -> Result<Json<ProvidersHealth>, ApiError> {
    crate::services::providers::switches::set(
        &state.db,
        state.providers.config(),
        &principal.name,
        &code,
        body.enabled,
    )
    .await?;
    Ok(Json(catalog_admin::health(&state.providers).await))
}

/// Переключаемые функции (замена флагов `.env`).
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct FeaturesList {
    pub items: Vec<crate::services::providers::switches::FeatureStatus>,
}

/// Функции, которые переключаются из админки, и их состояние.
#[utoipa::path(
    get,
    path = "/v1/admin/features",
    operation_id = "admin_features",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = FeaturesList), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn features(State(state): State<AppState>) -> Json<FeaturesList> {
    Json(FeaturesList {
        items: crate::services::providers::switches::features(state.providers.config()),
    })
}

/// Включить или выключить функцию на ходу; `null` возвращает значение из `.env`. Изменение пишется в аудит, API и воркер подхватывают его за секунды.
#[utoipa::path(
    put,
    path = "/v1/admin/features/{key}",
    operation_id = "admin_feature_switch",
    tag = "admin",
    security(("service_token" = [])),
    params(("key" = String, Path, description = "Ключ функции: dub_subscriptions, recommendations")),
    request_body = ProviderSwitchBody,
    responses(
        (status = 200, body = FeaturesList),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn feature_switch(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    axum::extract::Path(key): axum::extract::Path<String>,
    Json(body): Json<ProviderSwitchBody>,
) -> Result<Json<FeaturesList>, ApiError> {
    crate::services::providers::switches::set_feature(
        &state.db,
        state.providers.config(),
        &principal.name,
        &key,
        body.enabled,
    )
    .await?;
    Ok(Json(FeaturesList {
        items: crate::services::providers::switches::features(state.providers.config()),
    }))
}

/// Охват франшиз в каталоге: сколько тайтлов во франшизах, сколько одиночных и у скольких не известна побочность.
#[utoipa::path(
    get,
    path = "/v1/admin/catalog/franchise-coverage",
    operation_id = "admin_franchise_coverage",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = FranchiseCoverage), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn franchise_coverage(
    State(state): State<AppState>,
) -> Result<Json<FranchiseCoverage>, ApiError> {
    Ok(Json(admin_coverage::franchise_coverage(&state.db).await?))
}

/// Карантин каталога: записи, которые нельзя было принять или сопоставить автоматически.
#[utoipa::path(
    get,
    path = "/v1/admin/catalog/quarantine",
    tag = "admin",
    security(("service_token" = [])),
    params(QuarantineQuery),
    responses(
        (status = 200, body = QuarantineList),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn catalog_quarantine(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<QuarantineQuery>,
) -> Result<Json<QuarantineList>, ApiError> {
    Ok(Json(catalog_admin::quarantine(&state.db, &q).await?))
}

/// Закрыть запись карантина без привязки.
#[utoipa::path(
    post,
    path = "/v1/admin/catalog/quarantine/{id}/ignore",
    tag = "admin",
    security(("service_token" = [])),
    params(("id" = i64, Path, description = "id записи карантина")),
    responses(
        (status = 204, description = "Закрыта"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn catalog_quarantine_ignore(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    catalog_admin::ignore(&state.db, &principal.name, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Закрепить внешний тайтл за каноническим вручную. Ручное решение сильнее автоматики и сохраняется.
#[utoipa::path(
    post,
    path = "/v1/admin/catalog/pins",
    tag = "admin",
    security(("service_token" = [])),
    request_body = PinBody,
    responses(
        (status = 204, description = "Закреплено, тайтлы пересобраны"),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn catalog_pin(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<PinBody>,
) -> Result<StatusCode, ApiError> {
    catalog_admin::pin(&state.db, &state.providers, &principal.name, &body).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Разорвать соответствие: внешний тайтл отвязывается от канонического и больше не привязывается к нему автоматически.
#[utoipa::path(
    post,
    path = "/v1/admin/catalog/unlink",
    tag = "admin",
    security(("service_token" = [])),
    request_body = UnlinkBody,
    responses(
        (status = 200, body = UnlinkResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn catalog_unlink(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<UnlinkBody>,
) -> Result<Json<UnlinkResult>, ApiError> {
    Ok(Json(
        catalog_admin::unlink(&state.db, &state.providers, &principal.name, &body).await?,
    ))
}

/// Вынуть тайтл из франшизы и запретить ему автоматически к ней возвращаться (ошибочно слитые франшизы). Идемпотентно; пустая франшиза удаляется.
#[utoipa::path(
    post,
    path = "/v1/admin/catalog/franchises/detach",
    tag = "admin",
    security(("service_token" = [])),
    request_body = DetachBody,
    responses(
        (status = 200, body = DetachResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn franchise_detach(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<DetachBody>,
) -> Result<Json<DetachResult>, ApiError> {
    Ok(Json(
        catalog_admin::franchise_detach(&state.db, &principal.name, &body).await?,
    ))
}

/// Снять запрет автоматической привязки тайтла к франшизам. Идемпотентно.
#[utoipa::path(
    delete,
    path = "/v1/admin/catalog/franchises/blocks/{title_id}",
    tag = "admin",
    security(("service_token" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses(
        (status = 204, description = "Запрет снят"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn franchise_allow(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    catalog_admin::franchise_allow(&state.db, &principal.name, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Распустить франшизу (с ключами) и пересобрать её тайтлы по слагам Shikimori: так расходятся франшизы, склеенные общим тайтлом (его сначала отсоединяют).
#[utoipa::path(
    post,
    path = "/v1/admin/catalog/franchises/{id}/dissolve",
    tag = "admin",
    security(("service_token" = [])),
    params(("id" = i64, Path, description = "идентификатор франшизы каталога")),
    responses(
        (status = 200, body = DissolveResult),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn franchise_dissolve(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<DissolveResult>, ApiError> {
    Ok(Json(
        catalog_admin::franchise_dissolve(&state.db, &principal.name, id).await?,
    ))
}

/// Удалить из каталога всё, что получено от провайдера (требование правообладателя, отзыв ключа). Необратимо.
#[utoipa::path(
    post,
    path = "/v1/admin/catalog/providers/{code}/purge",
    tag = "admin",
    security(("service_token" = [])),
    params(("code" = String, Path, description = "код провайдера: shikimori, anilist, mal, anilibria")),
    request_body = PurgeBody,
    responses(
        (status = 200, body = PurgeResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn catalog_purge(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(code): ApiPath<String>,
    ApiJson(body): ApiJson<PurgeBody>,
) -> Result<Json<PurgeResult>, ApiError> {
    Ok(Json(
        catalog_admin::purge(&state.db, &state.providers, &principal.name, &code, &body).await?,
    ))
}

/// Текущие параметры синхронизации каталога видео.
#[utoipa::path(get, path="/v1/admin/catalog/vibix", operation_id="admin_vibix_settings",
    tag="admin", security(("service_token"=[])),
    responses((status=200,body=VibixSettings),(status=403,body=Problem,content_type="application/problem+json")))]
pub async fn vibix_settings(
    State(state): State<AppState>,
) -> Result<Json<VibixSettings>, ApiError> {
    Ok(Json(vibix::settings(&state.db).await?))
}

/// Изменить частоту и размер страниц без перезапуска воркера.
#[utoipa::path(put, path="/v1/admin/catalog/vibix", operation_id="admin_save_vibix_settings",
    tag="admin", security(("service_token"=[])), request_body=VibixSettings,
    responses((status=200,body=VibixSettings),(status=400,body=Problem,content_type="application/problem+json"),
    (status=403,body=Problem,content_type="application/problem+json")))]
pub async fn save_vibix_settings(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<VibixSettings>,
) -> Result<Json<VibixSettings>, ApiError> {
    Ok(Json(vibix::save(&state.db, &principal.name, body).await?))
}
