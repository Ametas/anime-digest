//! Админка (scope admin): списки пользователей и платежей, блокировка, сводка и состояние системы.
//! Остальное админское (подписки, каталог, оформление) — в `admin.rs`.

use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::{
        admin_overview::{self, Overview, SystemInfo},
        admin_payments::{self, PaymentList, PaymentListQuery},
        admin_users::{self, BlockResult, ReasonBody, UserList, UserListQuery},
        diary::achievements::{
            self as achievements, AchievementQuery, Achievements,
            icons::{self, IconInfo},
            management::{self, AchievementChange, SetAchievement},
            picker::{self, PickerItem},
            rules_admin::{self, PutRule, RuleView},
        },
    },
    state::AppState,
};
use axum::{Extension, Json, body::Bytes, extract::State};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

/// Пользователи: поиск по Telegram id, имени и @нику, фильтры, страницы. В ответе же счётчики для чипов фильтров.
#[utoipa::path(
    get,
    path = "/v1/admin/users",
    tag = "admin",
    security(("service_token" = [])),
    params(UserListQuery),
    responses(
        (status = 200, body = UserList),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn users_list(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<UserListQuery>,
) -> Result<Json<UserList>, ApiError> {
    Ok(Json(admin_users::list(&state.db, &q).await?))
}

/// Заблокировать пользователя: на любой его запрос (бот, сайт) отвечает `403 account_blocked`, сессии сайта сбрасываются, вход закрыт.
/// Причина обязательна и пишется в аудит. Повтор на уже заблокированном ничего не меняет (`changed: false`).
#[utoipa::path(
    post,
    path = "/v1/admin/users/{telegram_id}/block",
    tag = "admin",
    security(("service_token" = [])),
    params(("telegram_id" = i64, Path, description = "Telegram id пользователя; у аккаунта без Telegram — минус его `user_id`")),
    request_body = ReasonBody,
    responses(
        (status = 200, body = BlockResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn user_block(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(telegram_id): ApiPath<i64>,
    ApiJson(body): ApiJson<ReasonBody>,
) -> Result<Json<BlockResult>, ApiError> {
    Ok(Json(
        admin_users::block(
            &state.db,
            &state.sessions(),
            &principal.name,
            telegram_id,
            &body,
        )
        .await?,
    ))
}

/// Разблокировать пользователя. Причина обязательна и пишется в аудит.
#[utoipa::path(
    post,
    path = "/v1/admin/users/{telegram_id}/unblock",
    tag = "admin",
    security(("service_token" = [])),
    params(("telegram_id" = i64, Path, description = "Telegram id пользователя; у аккаунта без Telegram — минус его `user_id`")),
    request_body = ReasonBody,
    responses(
        (status = 200, body = BlockResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn user_unblock(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(telegram_id): ApiPath<i64>,
    ApiJson(body): ApiJson<ReasonBody>,
) -> Result<Json<BlockResult>, ApiError> {
    Ok(Json(
        admin_users::unblock(
            &state.db,
            &state.sessions(),
            &principal.name,
            telegram_id,
            &body,
        )
        .await?,
    ))
}

/// Платежи: фильтры по статусу, аномалиям, плательщику и id платежа Telegram; итоги по всем платежам.
#[utoipa::path(
    get,
    path = "/v1/admin/payments",
    tag = "admin",
    security(("service_token" = [])),
    params(PaymentListQuery),
    responses(
        (status = 200, body = PaymentList),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn payments_list(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<PaymentListQuery>,
) -> Result<Json<PaymentList>, ApiError> {
    Ok(Json(admin_payments::list(&state.db, &q).await?))
}

/// Сводка для «Обзора»: пользователи, деньги (Stars), каталог, очередь событий, регистрации и оплаты за 14 дней.
#[utoipa::path(
    get,
    path = "/v1/admin/overview",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = Overview), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn overview(State(state): State<AppState>) -> Result<Json<Overview>, ApiError> {
    Ok(Json(admin_overview::overview(&state.db).await?))
}

/// Состояние системы: версия и аптайм API, размер базы и крупнейшие таблицы, миграции, очередь событий, Redis.
#[utoipa::path(
    get,
    path = "/v1/admin/system",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = SystemInfo), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn system(State(state): State<AppState>) -> Result<Json<SystemInfo>, ApiError> {
    Ok(Json(admin_overview::system(&state.db, &state.redis).await?))
}

/// Полная коллекция пользователя, включая закрытые секреты и ручные решения.
#[utoipa::path(
    get,path="/v1/admin/users/{telegram_id}/achievements",tag="admin",
    security(("service_token"=[])),
    params(("telegram_id"=i64,Path),AchievementQuery),
    responses((status=200,body=Achievements),(status=400,body=Problem),(status=403,body=Problem),(status=404,body=Problem))
)]
pub async fn user_achievements(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(q): ApiQuery<AchievementQuery>,
) -> Result<Json<Achievements>, ApiError> {
    Ok(Json(management::list(&state.db, id, q).await?))
}

/// Выдать, отозвать или вернуть автоматический расчёт в заданном периоде. Повтор безопасен.
#[utoipa::path(
    put,path="/v1/admin/users/{telegram_id}/achievements/{code}",tag="admin",
    security(("service_token"=[])),
    params(("telegram_id"=i64,Path),("code"=String,Path),AchievementQuery),
    request_body=SetAchievement,
    responses((status=200,body=AchievementChange),(status=400,body=Problem),(status=403,body=Problem),(status=404,body=Problem),(status=409,body=Problem))
)]
pub async fn set_user_achievement(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath((id, code)): ApiPath<(i64, String)>,
    ApiQuery(q): ApiQuery<AchievementQuery>,
    ApiJson(body): ApiJson<SetAchievement>,
) -> Result<Json<AchievementChange>, ApiError> {
    Ok(Json(
        management::set(&state.db, &principal.name, id, &code, q, body).await?,
    ))
}

/// Правила секретных наград: за что и как выдаются, редкость и иконка.
#[utoipa::path(
    get,path="/v1/admin/achievements/rules",tag="admin",
    security(("service_token"=[])),
    responses((status=200,body=Vec<RuleView>),(status=403,body=Problem))
)]
pub async fn achievement_rules(
    State(state): State<AppState>,
) -> Result<Json<Vec<RuleView>>, ApiError> {
    Ok(Json(rules_admin::list(&state.db).await?))
}

/// Создать или изменить правило. Удаления нет: правило выключают (`enabled: false`), выданное остаётся. Изменение пишется в аудит.
#[utoipa::path(
    put,path="/v1/admin/achievements/rules/{code}",tag="admin",
    security(("service_token"=[])),
    params(("code"=String,Path,description="латиницей, 2..41 символ")),
    request_body=PutRule,
    responses((status=200,body=RuleView),(status=400,body=Problem),(status=403,body=Problem))
)]
pub async fn put_achievement_rule(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiPath(code): ApiPath<String>,
    ApiJson(body): ApiJson<PutRule>,
) -> Result<Json<RuleView>, ApiError> {
    Ok(Json(
        rules_admin::put(&state.db, &principal.name, &code, body).await?,
    ))
}

/// Загрузить иконку награды: тело запроса — квадратный PNG, JPEG или WebP от 512 до 4096 px (редактор делает 1024×1024). Сервер режет
/// его на уровни 128, 256, 512 и 1024 (не больше исходника) и возвращает `id` для правила (`icon: "custom"`, `icon_id`).
#[utoipa::path(
    put,path="/v1/admin/achievements/icons",tag="admin",
    security(("service_token"=[])),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status=200,body=IconInfo),(status=400,body=Problem),(status=403,body=Problem),(status=413,description="Файл больше 8 МиБ"))
)]
pub async fn upload_achievement_icon(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    body: Bytes,
) -> Result<Json<IconInfo>, ApiError> {
    Ok(Json(icons::store(&state.db, &principal.name, &body).await?))
}

/// Пустые рамки всех редкостей (SVG в base64 без префикса): подложка предпросмотра в редакторе иконки. Круг иконки — радиус 52 из 80.
#[derive(Serialize, ToSchema)]
pub struct FrameView {
    pub rarity: String,
    pub artwork: &'static str,
}

#[utoipa::path(
    get,path="/v1/admin/achievements/frames",tag="admin",
    security(("service_token"=[])),
    responses((status=200,body=Vec<FrameView>),(status=403,body=Problem))
)]
pub async fn achievement_frames() -> Json<Vec<FrameView>> {
    Json(
        achievements::frames()
            .into_iter()
            .map(|(r, artwork)| FrameView {
                rarity: r.as_str().into(),
                artwork,
            })
            .collect(),
    )
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PickerQuery {
    /// Часть названия, не короче 2 символов.
    pub q: String,
    /// `anime` (по умолчанию) или `manga`.
    #[serde(default)]
    #[param(inline)]
    pub media: crate::services::providers::MediaType,
}

/// Поиск тайтлов в каталоге для правил: название, внешний id Shikimori и франшиза.
#[utoipa::path(
    get,path="/v1/admin/achievements/titles",tag="admin",
    security(("service_token"=[])),
    params(PickerQuery),
    responses((status=200,body=Vec<PickerItem>),(status=400,body=Problem),(status=403,body=Problem))
)]
pub async fn achievement_titles(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<PickerQuery>,
) -> Result<Json<Vec<PickerItem>>, ApiError> {
    Ok(Json(picker::search(&state.db, q.media, &q.q).await?))
}

/// Картинка награды с загруженной иконкой для админки (то же, что отдаёт сайт, но по админской сессии).
#[utoipa::path(
    get,path="/v1/admin/achievements/art/{icon_id}/{rarity}",tag="admin",
    security(("service_token"=[])),
    params(("icon_id"=uuid::Uuid,Path),("rarity"=String,Path),crate::routes::achievements::ArtQuery),
    responses((status=200,content_type="image/svg+xml",body=String),(status=404,body=Problem))
)]
pub async fn admin_achievement_art(
    State(state): State<AppState>,
    ApiPath((id, rarity)): ApiPath<(uuid::Uuid, String)>,
    ApiQuery(q): ApiQuery<crate::routes::achievements::ArtQuery>,
) -> Result<axum::response::Response, ApiError> {
    crate::routes::achievements::art_response(&state, id, &rarity, q.size).await
}
