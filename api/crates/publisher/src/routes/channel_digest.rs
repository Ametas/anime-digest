//! Управление утренним выпуском и транспортный контракт announcer.
use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::ApiJson,
    services::channel_digest::{
        self as digest, DigestPublish, DigestReply, DigestRequest, DigestSettings, DigestStatus,
        DigestTest, DigestUpdate,
    },
    state::AppState,
};
use axum::{Extension, Json, extract::State};

#[utoipa::path(get,path="/v1/admin/channel/digest",operation_id="admin_digest",tag="admin",security(("service_token"=[])),responses((status=200,body=DigestStatus),(status=403,body=Problem)))]
pub async fn get(State(s): State<AppState>) -> Result<Json<DigestStatus>, ApiError> {
    Ok(Json(digest::status(&s.db).await?))
}
#[utoipa::path(put,path="/v1/admin/channel/digest",operation_id="admin_save_digest",tag="admin",security(("service_token"=[])),request_body=DigestSettings,responses((status=200,body=DigestStatus),(status=403,body=Problem)))]
pub async fn save(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<DigestSettings>,
) -> Result<Json<DigestStatus>, ApiError> {
    digest::save(&s.db, &p.name, body).await?;
    get(State(s)).await
}
#[utoipa::path(post,path="/v1/admin/channel/digest/test",operation_id="admin_test_digest",tag="admin",security(("service_token"=[])),request_body=DigestTest,responses((status=200,body=DigestStatus),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn test(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<DigestTest>,
) -> Result<Json<DigestStatus>, ApiError> {
    digest::enqueue(&s.db, &p.name, body).await?;
    get(State(s)).await
}
#[utoipa::path(post,path="/v1/admin/channel/digest/publish",operation_id="admin_publish_digest",tag="admin",security(("service_token"=[])),request_body=DigestPublish,responses((status=200,body=DigestStatus),(status=400,body=Problem),(status=403,body=Problem),(status=409,body=Problem)))]
pub async fn publish(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<DigestPublish>,
) -> Result<Json<DigestStatus>, ApiError> {
    let channel = crate::services::editorial::channel(&s.config);
    digest::publish(&s.db, &p.name, body, channel).await?;
    get(State(s)).await
}
#[utoipa::path(post,path="/v1/admin/channel/digest/update",operation_id="admin_update_digest",tag="admin",security(("service_token"=[])),request_body=DigestUpdate,responses((status=200,body=DigestStatus),(status=403,body=Problem),(status=409,body=Problem)))]
pub async fn update(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<DigestUpdate>,
) -> Result<Json<DigestStatus>, ApiError> {
    let channel = crate::services::editorial::channel(&s.config);
    let site = s.config.web.site_url.as_deref();
    digest::update(&s.db, &p.name, body, channel, site).await?;
    get(State(s)).await
}
#[utoipa::path(post,path="/v1/channel/digest",operation_id="digest_exchange",tag="bots",security(("service_token"=[])),request_body=DigestRequest,responses((status=200,body=DigestReply),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn exchange(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<DigestRequest>,
) -> Result<Json<DigestReply>, ApiError> {
    if p.name != "announcer" {
        return Err(ApiError::Forbidden("announcer only".into()));
    }
    Ok(Json(digest::exchange(&s.db, body).await?))
}
