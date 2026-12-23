//! Посты канала: сверка с ботом и лента для сайта.
use crate::{
    auth::{AuthContext, Principal},
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiQuery},
    services::{
        channel_feed::{self, ChannelFeed, ChannelFeedQuery},
        channel_posts::{self, ChannelSync, ChannelWork},
        channel_titles::{self, DigestTitles},
        editorial,
    },
    state::AppState,
};
use axum::{
    Extension, Json,
    extract::{Path, State},
};

/// Бот сообщает, что нового и чего больше нет в канале, и берёт следующую порцию проверок и удалений.
#[utoipa::path(post,path="/v1/channel/posts",operation_id="channel_sync",tag="bots",security(("service_token"=[])),request_body=ChannelSync,responses((status=200,body=ChannelWork),(status=403,body=Problem)))]
pub async fn sync(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(b): ApiJson<ChannelSync>,
) -> Result<Json<ChannelWork>, ApiError> {
    super::editorial::announcer(&s, &p, b.channel)?;
    Ok(Json(channel_posts::sync(&s.db, b).await?))
}

/// Последние посты канала и свежий утренний дайджест.
#[utoipa::path(
    get,
    path = "/v1/site/channel",
    operation_id = "site_channel",
    tag = "site",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(ChannelFeedQuery),
    responses((status = 200, body = ChannelFeed),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn feed(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<ChannelFeedQuery>,
) -> Result<Json<ChannelFeed>, ApiError> {
    let channel = editorial::channel(&s.config);
    Ok(Json(channel_feed::feed(&s.db, channel, q).await?))
}

/// Тайтлы утреннего дайджеста с сериями дня и статусом в дневнике пользователя.
#[utoipa::path(
    get,
    path = "/v1/site/channel/{message_id}/titles",
    operation_id = "site_digest_titles",
    tag = "site",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("message_id" = i32, Path, description = "Номер сообщения дайджеста")),
    responses((status = 200, body = DigestTitles),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Такого дайджеста в канале нет", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn digest_titles(
    State(s): State<AppState>,
    ctx: AuthContext,
    Path(id): Path<i32>,
) -> Result<Json<DigestTitles>, ApiError> {
    let channel = editorial::channel(&s.config);
    let cfg = s.providers.config();
    Ok(Json(
        channel_titles::get(&s.db, cfg, channel, ctx.user_id, id).await?,
    ))
}
