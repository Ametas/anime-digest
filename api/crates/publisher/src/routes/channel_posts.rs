//! Сверка постов канала с ботом-анонсером.
use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::ApiJson,
    services::channel_posts::{self, ChannelSync, ChannelWork},
    state::AppState,
};
use axum::{Extension, Json, extract::State};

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
