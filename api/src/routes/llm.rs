//! Доступ к подключениям только по сессии администратора, как у арены.
use super::arena::owner;
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiQuery},
    services::llm::{
        registry::{self, Connections, PutConnection},
        usage::{self, LlmUsage},
    },
    state::AppState,
};
use axum::{Extension, Json, extract::State};

#[utoipa::path(get,path="/v1/admin/arena/connections",operation_id="llm_connections",tag="admin",security(("service_token"=[])),responses((status=200,body=Connections),(status=403,body=Problem)))]
pub async fn list(
    State(s): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<Connections>, ApiError> {
    owner(&s, admin).await?;
    Ok(Json(registry::list(&s.db, &s.llm).await?))
}
#[utoipa::path(put,path="/v1/admin/arena/connections",operation_id="llm_connection_put",tag="admin",security(("service_token"=[])),request_body=PutConnection,responses((status=200,body=Connections),(status=400,body=Problem),(status=403,body=Problem),(status=409,body=Problem)))]
pub async fn save(
    State(s): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<PutConnection>,
) -> Result<Json<Connections>, ApiError> {
    let id = owner(&s, admin).await?;
    registry::save(&s.db, &s.llm, id, body).await?;
    Ok(Json(registry::list(&s.db, &s.llm).await?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in=Query)]
#[serde(deny_unknown_fields)]
pub struct Period {
    /// Сколько последних дней по Москве, включая сегодня.
    pub days: i32,
}
#[utoipa::path(get,path="/v1/admin/arena/usage",operation_id="llm_usage",tag="admin",params(Period),security(("service_token"=[])),responses((status=200,body=LlmUsage),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn spent(
    State(s): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiQuery(q): ApiQuery<Period>,
) -> Result<Json<LlmUsage>, ApiError> {
    owner(&s, admin).await?;
    Ok(Json(usage::summary(&s.db, &s.llm, q.days).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DigestModel {
    pub model: Option<String>,
}

#[utoipa::path(put,path="/v1/admin/arena/digest-model",operation_id="llm_digest_model",tag="admin",security(("service_token"=[])),request_body=DigestModel,responses((status=200,body=Connections),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn digest(
    State(s): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiJson(body): ApiJson<DigestModel>,
) -> Result<Json<Connections>, ApiError> {
    let id = owner(&s, admin).await?;
    registry::set_digest(&s.db, &s.llm, id, body.model).await?;
    Ok(Json(registry::list(&s.db, &s.llm).await?))
}
