use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::ApiJson,
    services::editorial::{
        self, EditorialGenerate, EditorialReply, EditorialRequest, EditorialSettings,
        EditorialStatus,
    },
    state::AppState,
};
use axum::{Extension, Json, extract::State};

#[utoipa::path(get,path="/v1/admin/editorial",operation_id="admin_editorial",tag="admin",security(("service_token"=[])),responses((status=200,body=EditorialStatus),(status=403,body=Problem)))]
pub async fn get(State(s): State<AppState>) -> Result<Json<EditorialStatus>, ApiError> {
    Ok(Json(editorial::status(&s.db, &s.llm).await?))
}
#[utoipa::path(put,path="/v1/admin/editorial",operation_id="admin_editorial_save",tag="admin",security(("service_token"=[])),request_body=EditorialSettings,responses((status=200,body=EditorialStatus),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn save(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<EditorialSettings>,
) -> Result<Json<EditorialStatus>, ApiError> {
    editorial::save(&s.db, &s.llm, &p.name, body).await?;
    get(State(s)).await
}
#[utoipa::path(post,path="/v1/admin/editorial/generate",operation_id="admin_editorial_generate",tag="admin",security(("service_token"=[])),request_body=EditorialGenerate,responses((status=200,body=EditorialStatus),(status=400,body=Problem),(status=403,body=Problem),(status=409,body=Problem)))]
pub async fn generate(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<EditorialGenerate>,
) -> Result<Json<EditorialStatus>, ApiError> {
    let channel = editorial::channel(&s.config);
    editorial::generate(&s.db, &p.name, body, channel).await?;
    get(State(s)).await
}
#[utoipa::path(post,path="/v1/channel/editorial",operation_id="editorial_exchange",tag="bots",security(("service_token"=[])),request_body=EditorialRequest,responses((status=200,body=EditorialReply),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn exchange(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<EditorialRequest>,
) -> Result<Json<EditorialReply>, ApiError> {
    if p.name != "announcer" || body.channel != editorial::channel(&s.config).unwrap_or(0) {
        return Err(ApiError::Forbidden("announcer channel mismatch".into()));
    }
    Ok(Json(editorial::exchange(&s.db, body).await?))
}
