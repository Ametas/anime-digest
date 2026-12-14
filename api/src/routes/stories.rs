//! Истории и новости сайта. Редактирование доступно только внутри админского маршрутизатора.
use crate::{
    auth::{AuthContext, Principal},
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::{
        diary::achievements::{self, AchievementQuery, Achievements},
        stories::{self, Feed, PutStory, Story, StoryPage, StoryQuery},
    },
    state::AppState,
};
use axum::{Extension, Json, extract::State};

/// Опубликованные истории, сначала новые.
#[utoipa::path(
    get,
    path = "/v1/site/stories",
    tag = "site",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(StoryQuery),
    responses((status = 200, body = StoryPage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn site_stories(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<StoryQuery>,
) -> Result<Json<StoryPage>, ApiError> {
    Ok(Json(stories::list(&state.db, Feed::Stories, q).await?))
}

/// Новости. Полный текст и слайды доступны по slug через site/stories/{slug}.
#[utoipa::path(
    get,
    path = "/v1/site/news",
    tag = "site",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(StoryQuery),
    responses((status = 200, body = StoryPage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn site_news(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<StoryQuery>,
) -> Result<Json<StoryPage>, ApiError> {
    Ok(Json(stories::list(&state.db, Feed::News, q).await?))
}

/// Открыть опубликованную историю или новость.
#[utoipa::path(
    get,
    path = "/v1/site/stories/{slug}",
    tag = "site",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("slug" = String, Path, description = "1–64 символа a-z, 0-9 и дефис")),
    responses((status = 200, body = Story),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn site_story(
    State(state): State<AppState>,
    ApiPath(slug): ApiPath<String>,
) -> Result<Json<Story>, ApiError> {
    Ok(Json(stories::get(&state.db, &slug, false).await?))
}

/// Все истории, включая черновики и архив, по времени изменения.
#[utoipa::path(
    get,
    path = "/v1/admin/site/stories",
    tag = "admin",
    security(("service_token" = [])),
    params(StoryQuery),
    responses((status = 200, body = StoryPage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn admin_stories(
    State(state): State<AppState>,
    ApiQuery(q): ApiQuery<StoryQuery>,
) -> Result<Json<StoryPage>, ApiError> {
    Ok(Json(stories::list(&state.db, Feed::Admin, q).await?))
}

/// Предпросмотр истории в любом состоянии.
#[utoipa::path(
    get,
    path = "/v1/admin/site/stories/{slug}",
    tag = "admin",
    security(("service_token" = [])),
    params(("slug" = String, Path, description = "1–64 символа a-z, 0-9 и дефис")),
    responses((status = 200, body = Story),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn admin_story(
    State(state): State<AppState>,
    ApiPath(slug): ApiPath<String>,
) -> Result<Json<Story>, ApiError> {
    Ok(Json(stories::get(&state.db, &slug, true).await?))
}

/// Создать или заменить историю. Для публикации задать published, для снятия archived.
#[utoipa::path(
    put,
    path = "/v1/admin/site/stories/{slug}",
    tag = "admin",
    security(("service_token" = [])),
    params(("slug" = String, Path, description = "1–64 символа a-z, 0-9 и дефис")),
    request_body = PutStory,
    responses((status = 200, body = Story),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn admin_put_story(
    State(state): State<AppState>,
    ApiPath(slug): ApiPath<String>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<PutStory>,
) -> Result<Json<Story>, ApiError> {
    Ok(Json(
        stories::put(&state.db, &principal.name, &slug, body).await?,
    ))
}

/// Прогресс по текущему дневнику. За календарный год учитываются только события активности без импорта.
#[utoipa::path(
    get,
    path = "/v1/me/achievements",
    tag = "diary",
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
