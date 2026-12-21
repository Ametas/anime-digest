//! Редакция. Формат рубрики определяет факты, транспорт забирает только готовую версию.
mod binge;
mod delivery;
mod preparation;

use crate::{
    error::ApiError,
    services::{
        events,
        llm::{Llm, registry},
    },
};
use anime_mascots::Mascot;
use chrono::{DateTime, NaiveDate, Utc};
pub use delivery::{EditorialReply, EditorialRequest, EditorialTask, exchange};
pub use preparation::{prepare_one, refresh, run};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;

#[derive(Serialize, Deserialize, FromRow, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialSettings {
    pub mode: String,
    pub author: Option<String>,
    pub model: Option<String>,
    pub prompt: String,
}
#[derive(Serialize, ToSchema, FromRow)]
pub struct EditorialPost {
    pub id: i64,
    pub revision: i32,
    pub day: NaiveDate,
    pub test: bool,
    pub author: String,
    pub caption: String,
    pub state: String,
    pub created_at: DateTime<Utc>,
    pub generated: bool,
    pub message_id: Option<i32>,
}
#[derive(Serialize, ToSchema)]
pub struct EditorialStatus {
    pub settings: EditorialSettings,
    pub authors: Vec<String>,
    pub models: Vec<String>,
    pub posts: Vec<EditorialPost>,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialGenerate {
    pub day: Option<NaiveDate>,
    pub test: bool,
}

pub async fn status(db: &PgPool, llm: &Llm) -> Result<EditorialStatus, ApiError> {
    let settings = sqlx::query_as(
        "select mode,author,model,prompt from hub.editorial_rubrics where code='binge'",
    )
    .fetch_one(db)
    .await?;
    let posts = sqlx::query_as(
        "select v.id,v.revision,p.day,p.channel is null as test,v.author,
        v.caption,v.state,v.created_at,v.generated,v.message_id
        from hub.editorial_versions v join hub.editorial_posts p using(id)
        where p.rubric='binge' order by v.created_at desc,v.id desc,v.revision desc limit 100",
    )
    .fetch_all(db)
    .await?;
    let models = registry::load(db, llm)
        .await?
        .config()
        .models
        .iter()
        .map(|m| m.id.clone())
        .collect();
    Ok(EditorialStatus {
        settings,
        posts,
        models,
        authors: Mascot::ALL.map(|m| m.name().to_owned()).to_vec(),
    })
}

pub async fn save(
    db: &PgPool,
    llm: &Llm,
    actor: &str,
    s: EditorialSettings,
) -> Result<(), ApiError> {
    if !matches!(s.mode.as_str(), "manual" | "moderated")
        || s.prompt.chars().count() > 1200
        || s.prompt.contains('\0')
        || s.author
            .as_deref()
            .is_some_and(|a| Mascot::from_name(a).is_none())
    {
        return Err(ApiError::invalid("invalid editorial settings"));
    }
    if let Some(model) = &s.model
        && registry::load(db, llm)
            .await?
            .config()
            .model(model)
            .is_none()
    {
        return Err(ApiError::invalid("unknown model"));
    }
    let mut tx = db.begin().await?;
    sqlx::query("update hub.editorial_rubrics set mode=$1,author=$2,model=$3,prompt=$4,checked_at=null where code='binge'")
        .bind(&s.mode).bind(&s.author).bind(&s.model).bind(&s.prompt).execute(&mut *tx).await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.settings",
        "rubric",
        "binge",
        None,
        Some(serde_json::json!(s)),
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn wake(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("notify editorial_queue").execute(conn).await?;
    Ok(())
}

pub async fn generate(
    db: &PgPool,
    actor: &str,
    body: EditorialGenerate,
    channel: Option<i64>,
) -> Result<(), ApiError> {
    let today = (Utc::now() + chrono::Duration::hours(3)).date_naive();
    let day = body.day.unwrap_or(today);
    if day > today || (!body.test && (day != today || channel.is_none())) {
        return Err(ApiError::invalid(
            "live editions require today's date and channel",
        ));
    }
    let mut tx = db.begin().await?;
    let settings = lock_settings(&mut tx).await?;
    let channel = if body.test { None } else { channel };
    let Some(id) = enqueue(&mut tx, day, channel, &settings).await? else {
        return Err(ApiError::Conflict(
            "no eligible titles or edition already exists".into(),
        ));
    };
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.generate",
        "post",
        &id.to_string(),
        None,
        Some(serde_json::json!({"test":body.test,"day":day})),
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn lock_settings(conn: &mut PgConnection) -> Result<EditorialSettings, sqlx::Error> {
    sqlx::query_as(
        "select mode,author,model,prompt from hub.editorial_rubrics where code='binge' for update",
    )
    .fetch_one(conn)
    .await
}

// Все пути создания держат блокировку рубрики до резервирования тайтлов.
async fn enqueue(
    conn: &mut PgConnection,
    day: NaiveDate,
    channel: Option<i64>,
    s: &EditorialSettings,
) -> Result<Option<i64>, sqlx::Error> {
    let facts = binge::candidates(conn, day, channel.is_none()).await?;
    if facts.is_empty() {
        return Ok(None);
    }
    let author = s
        .author
        .as_deref()
        .unwrap_or_else(|| Mascot::of_day(day).name());
    let Some(id) = sqlx::query_scalar::<_, i64>(
        "insert into hub.editorial_posts(rubric,day,channel,facts)
        values('binge',$1,$2,$3) on conflict do nothing returning id",
    )
    .bind(day)
    .bind(channel)
    .bind(sqlx::types::Json(&facts))
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(None);
    };
    if channel.is_some() {
        for fact in &facts {
            sqlx::query(
                "insert into hub.editorial_items(rubric,post_id,title_id) values('binge',$1,$2)",
            )
            .bind(id)
            .bind(fact.id)
            .execute(&mut *conn)
            .await?;
        }
    }
    sqlx::query(
        "insert into hub.editorial_versions(id,revision,author,model,prompt) values($1,1,$2,$3,$4)",
    )
    .bind(id)
    .bind(author)
    .bind(&s.model)
    .bind(&s.prompt)
    .execute(conn)
    .await?;
    Ok(Some(id))
}

pub fn channel(config: &crate::config::Config) -> Option<i64> {
    let chat = config.web.moderation_chat_id.filter(|id| *id < 0)?;
    config.digest_channel_id.filter(|v| *v != chat)
}
