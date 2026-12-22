use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiQuery},
    services::editorial::{
        self, EditorialGenerate, EditorialNote, EditorialReply, EditorialRequest, EditorialRubric,
        EditorialSettings, EditorialStatus,
    },
    state::AppState,
};
use axum::{Extension, Json, extract::State};

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in=Query)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub rubric: Option<EditorialRubric>,
}

#[utoipa::path(get,path="/v1/admin/editorial",operation_id="admin_editorial",tag="admin",params(Selection),security(("service_token"=[])),responses((status=200,body=EditorialStatus),(status=403,body=Problem)))]
pub async fn get(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<Selection>,
) -> Result<Json<EditorialStatus>, ApiError> {
    Ok(Json(
        editorial::status(&s.db, &s.llm, q.rubric.unwrap_or_default()).await?,
    ))
}
#[utoipa::path(put,path="/v1/admin/editorial",operation_id="admin_editorial_save",tag="admin",params(Selection),security(("service_token"=[])),request_body=EditorialSettings,responses((status=200,body=EditorialStatus),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn save(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiQuery(q): ApiQuery<Selection>,
    ApiJson(body): ApiJson<EditorialSettings>,
) -> Result<Json<EditorialStatus>, ApiError> {
    editorial::save(&s.db, &s.llm, q.rubric.unwrap_or_default(), &p.name, body).await?;
    get(State(s), ApiQuery(q)).await
}
#[utoipa::path(post,path="/v1/admin/editorial/generate",operation_id="admin_editorial_generate",tag="admin",params(Selection),security(("service_token"=[])),request_body=EditorialGenerate,responses((status=200,body=EditorialStatus),(status=400,body=Problem),(status=403,body=Problem),(status=409,body=Problem)))]
pub async fn generate(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiQuery(q): ApiQuery<Selection>,
    ApiJson(body): ApiJson<EditorialGenerate>,
) -> Result<Json<EditorialStatus>, ApiError> {
    let channel = editorial::channel(&s.config);
    editorial::generate(&s.db, q.rubric.unwrap_or_default(), &p.name, body, channel).await?;
    get(State(s), ApiQuery(q)).await
}
#[utoipa::path(post,path="/v1/admin/editorial/note",operation_id="admin_editorial_note",tag="admin",security(("service_token"=[])),request_body=EditorialNote,responses((status=200,body=EditorialStatus),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn note(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<EditorialNote>,
) -> Result<Json<EditorialStatus>, ApiError> {
    let channel = editorial::channel(&s.config);
    editorial::submit(&s.db, &p.name, body, channel).await?;
    let rubric = Some(EditorialRubric::Note);
    get(State(s), ApiQuery(Selection { rubric })).await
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
