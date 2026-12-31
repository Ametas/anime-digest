use crate::services::editorial::ChannelRules;
use crate::{
    auth::Principal,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::channel_memory::{self, MascotMemory},
    services::channel_posts,
    services::editorial::{
        self, ChannelSchedule, EditorialChannel, EditorialGenerate, EditorialNote, EditorialPost,
        EditorialReply, EditorialRequest, EditorialRubric, EditorialSearch, EditorialSettings,
        EditorialStatus, EditorialTopic, SchedulePlan,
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

/// Какой канал: по умолчанию аниме.
#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in=Query)]
#[serde(deny_unknown_fields)]
pub struct ChannelChoice {
    pub channel: Option<EditorialChannel>,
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
    let rubric = q.rubric.unwrap_or_default();
    let channel = editorial::channels(&s.config).of(rubric.channel());
    editorial::generate(&s.db, rubric, &p.name, body, channel).await?;
    get(State(s), ApiQuery(q)).await
}
#[utoipa::path(post,path="/v1/admin/editorial/note",operation_id="admin_editorial_note",tag="admin",security(("service_token"=[])),request_body=EditorialNote,responses((status=200,body=EditorialStatus),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn note(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<EditorialNote>,
) -> Result<Json<EditorialStatus>, ApiError> {
    let rubric = Some(body.channel.note());
    editorial::submit(&s.db, &p.name, body, editorial::channels(&s.config)).await?;
    get(State(s), ApiQuery(Selection { rubric })).await
}
#[utoipa::path(get,path="/v1/admin/editorial/schedule",operation_id="admin_channel_schedule",tag="admin",params(ChannelChoice),security(("service_token"=[])),responses((status=200,body=ChannelSchedule),(status=403,body=Problem)))]
pub async fn schedule(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<ChannelChoice>,
) -> Result<Json<ChannelSchedule>, ApiError> {
    let kind = q.channel.unwrap_or_default();
    let channel = editorial::channels(&s.config).of(kind);
    Ok(Json(
        editorial::schedule(&s.db, &s.llm, kind, channel).await?,
    ))
}
#[utoipa::path(put,path="/v1/admin/editorial/schedule",operation_id="admin_save_channel_schedule",tag="admin",params(ChannelChoice),security(("service_token"=[])),request_body=SchedulePlan,responses((status=200,body=ChannelSchedule),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn save_schedule(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiQuery(q): ApiQuery<ChannelChoice>,
    ApiJson(body): ApiJson<SchedulePlan>,
) -> Result<Json<ChannelSchedule>, ApiError> {
    editorial::save_schedule(&s.db, &s.llm, &p.name, body).await?;
    schedule(State(s), ApiQuery(q)).await
}
#[utoipa::path(get,path="/v1/admin/editorial/history",operation_id="admin_editorial_history",tag="admin",security(("service_token"=[])),responses((status=200,body=Vec<EditorialPost>),(status=403,body=Problem)))]
pub async fn history(State(s): State<AppState>) -> Result<Json<Vec<EditorialPost>>, ApiError> {
    Ok(Json(editorial::whole_history(&s.db).await?))
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialVersion {
    pub id: i64,
    pub revision: i32,
}
#[utoipa::path(post,path="/v1/admin/editorial/withdraw",operation_id="admin_editorial_withdraw",tag="admin",params(Selection),security(("service_token"=[])),request_body=EditorialVersion,responses((status=200,body=EditorialStatus),(status=403,body=Problem),(status=404,body=Problem),(status=409,body=Problem)))]
pub async fn withdraw(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiQuery(q): ApiQuery<Selection>,
    ApiJson(b): ApiJson<EditorialVersion>,
) -> Result<Json<EditorialStatus>, ApiError> {
    editorial::withdraw(
        &s.db,
        &p.name,
        q.rubric.unwrap_or_default(),
        b.id,
        b.revision,
    )
    .await?;
    get(State(s), ApiQuery(q)).await
}
#[utoipa::path(post,path="/v1/admin/editorial/publish",operation_id="admin_editorial_publish",tag="admin",params(Selection),security(("service_token"=[])),request_body=EditorialVersion,responses((status=200,body=EditorialStatus),(status=403,body=Problem),(status=404,body=Problem),(status=409,body=Problem)))]
pub async fn publish(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiQuery(q): ApiQuery<Selection>,
    ApiJson(b): ApiJson<EditorialVersion>,
) -> Result<Json<EditorialStatus>, ApiError> {
    let rubric = q.rubric.unwrap_or_default();
    editorial::publish(&s.db, &p.name, rubric, b.id, b.revision).await?;
    get(State(s), ApiQuery(q)).await
}
#[utoipa::path(get,path="/v1/admin/editorial/memory",operation_id="admin_mascot_memory",tag="admin",params(ChannelChoice),security(("service_token"=[])),responses((status=200,body=MascotMemory),(status=403,body=Problem)))]
pub async fn memory(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<ChannelChoice>,
) -> Result<Json<MascotMemory>, ApiError> {
    let channel = q.channel.unwrap_or_default();
    Ok(Json(channel_memory::overview(&s.db, channel).await?))
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MascotForget {
    /// Номер сообщения в канале.
    pub message_id: i32,
    /// `false` — вспомнить снова.
    pub forgotten: bool,
}
#[utoipa::path(post,path="/v1/admin/editorial/memory",operation_id="admin_mascot_forget",tag="admin",params(ChannelChoice),security(("service_token"=[])),request_body=MascotForget,responses((status=200,body=MascotMemory),(status=403,body=Problem),(status=404,body=Problem)))]
pub async fn forget(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiQuery(q): ApiQuery<ChannelChoice>,
    ApiJson(b): ApiJson<MascotForget>,
) -> Result<Json<MascotMemory>, ApiError> {
    let channel = editorial::channels(&s.config).of(q.channel.unwrap_or_default());
    channel_memory::forget(&s.db, &p.name, channel, b.message_id, b.forgotten).await?;
    memory(State(s), ApiQuery(q)).await
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialRemoval {
    /// Номер сообщения в канале.
    pub message_id: i32,
}
#[utoipa::path(post,path="/v1/admin/editorial/remove",operation_id="admin_editorial_remove",tag="admin",params(Selection),security(("service_token"=[])),request_body=EditorialRemoval,responses((status=200,body=EditorialStatus),(status=403,body=Problem),(status=404,body=Problem)))]
pub async fn remove(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiQuery(q): ApiQuery<Selection>,
    ApiJson(b): ApiJson<EditorialRemoval>,
) -> Result<Json<EditorialStatus>, ApiError> {
    let channel = editorial::channels(&s.config).of(q.rubric.unwrap_or_default().channel());
    channel_posts::remove(&s.db, &p.name, channel, b.message_id).await?;
    get(State(s), ApiQuery(q)).await
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialTopicVerdict {
    pub approve: bool,
}
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct EditorialTopics {
    pub items: Vec<EditorialTopic>,
    /// Последний поиск тем: идёт, закончился или сорвался.
    pub search: Option<EditorialSearch>,
}
#[utoipa::path(get,path="/v1/admin/editorial/topics",operation_id="admin_editorial_topics",tag="admin",params(Selection),security(("service_token"=[])),responses((status=200,body=EditorialTopics),(status=403,body=Problem)))]
pub async fn topics(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<Selection>,
) -> Result<Json<EditorialTopics>, ApiError> {
    let rubric = q.rubric.unwrap_or(EditorialRubric::Thoughts);
    Ok(Json(EditorialTopics {
        items: editorial::topics(&s.db, rubric).await?,
        search: editorial::last_search(&s.db, rubric).await?,
    }))
}
#[utoipa::path(post,path="/v1/admin/editorial/topics",operation_id="admin_editorial_topics_more",tag="admin",params(Selection),security(("service_token"=[])),responses((status=200,body=EditorialTopics),(status=403,body=Problem),(status=409,body=Problem)))]
pub async fn more_topics(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiQuery(q): ApiQuery<Selection>,
) -> Result<Json<EditorialTopics>, ApiError> {
    let rubric = q.rubric.unwrap_or(EditorialRubric::Thoughts);
    editorial::want_topics(&s.db, rubric, &p.name).await?;
    topics(State(s), ApiQuery(q)).await
}
#[utoipa::path(put,path="/v1/admin/editorial/topics/{id}",operation_id="admin_editorial_topic",tag="admin",params(("id"=i64,Path),Selection),security(("service_token"=[])),request_body=EditorialTopicVerdict,responses((status=200,body=EditorialTopics),(status=403,body=Problem)))]
pub async fn topic(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(q): ApiQuery<Selection>,
    ApiJson(body): ApiJson<EditorialTopicVerdict>,
) -> Result<Json<EditorialTopics>, ApiError> {
    editorial::decide_topic(&s.db, &p.name, id, body.approve).await?;
    topics(State(s), ApiQuery(q)).await
}

/// Обмен рубрики доступен только announcer и только для настроенных каналов.
pub(super) fn announcer(s: &AppState, p: &Principal, channel: i64) -> Result<(), ApiError> {
    if p.name != "announcer" || !editorial::channels(&s.config).owns(channel) {
        return Err(ApiError::Forbidden("announcer channel mismatch".into()));
    }
    Ok(())
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialTopicRequest {
    pub channel: i64,
    pub id: i64,
    pub approve: bool,
    /// Telegram id администратора чата модерации.
    pub actor: i64,
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialVotes {
    pub channel: i64,
    /// Пост «Мыслей вслух».
    pub id: i64,
    /// Голоса по вариантам в порядке опроса.
    pub votes: Vec<i32>,
}
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct EditorialAccepted {
    pub accepted: bool,
}
#[utoipa::path(post,path="/v1/channel/editorial/topic",operation_id="editorial_topic",tag="bots",security(("service_token"=[])),request_body=EditorialTopicRequest,responses((status=200,body=EditorialAccepted),(status=403,body=Problem)))]
pub async fn channel_topic(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(b): ApiJson<EditorialTopicRequest>,
) -> Result<Json<EditorialAccepted>, ApiError> {
    announcer(&s, &p, b.channel)?;
    let accepted = b.actor > 0
        && editorial::decide_topic(&s.db, &b.actor.to_string(), b.id, b.approve).await?;
    Ok(Json(EditorialAccepted { accepted }))
}
#[utoipa::path(post,path="/v1/channel/editorial/votes",operation_id="editorial_votes",tag="bots",security(("service_token"=[])),request_body=EditorialVotes,responses((status=200,body=EditorialAccepted),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn channel_votes(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(b): ApiJson<EditorialVotes>,
) -> Result<Json<EditorialAccepted>, ApiError> {
    announcer(&s, &p, b.channel)?;
    let accepted = editorial::save_votes(&s.db, b.channel, b.id, &b.votes).await?;
    Ok(Json(EditorialAccepted { accepted }))
}
#[utoipa::path(post,path="/v1/channel/editorial",operation_id="editorial_exchange",tag="bots",security(("service_token"=[])),request_body=EditorialRequest,responses((status=200,body=EditorialReply),(status=400,body=Problem),(status=403,body=Problem)))]
pub async fn exchange(
    State(s): State<AppState>,
    Extension(p): Extension<Principal>,
    ApiJson(body): ApiJson<EditorialRequest>,
) -> Result<Json<EditorialReply>, ApiError> {
    announcer(&s, &p, body.channel)?;
    Ok(Json(editorial::exchange(&s.db, body).await?))
}
