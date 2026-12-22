//! Редакция. Формат рубрики определяет факты, транспорт забирает только готовую версию.
mod binge;
mod blurbs;
mod card;
mod facts;
mod focus;
mod lines;
mod listing;
mod note;
mod picks;
mod pitch;
mod posters;
mod recovery;
mod research;
mod rubric;
mod search;
mod stories;
mod thoughts;
mod titles;
mod topics;
mod wikipedia;
pub use super::editorial_flow::EditorialState;
pub use rubric::EditorialRubric;
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum EditorialMode {
    Manual,
    /// Собирается сам, выходит после одобрения.
    Moderated,
    /// Собирается и выходит сам, если модератор не вмешался.
    Auto,
}

mod delivery;
mod preparation;

use crate::{
    error::ApiError,
    services::{
        events,
        llm::{Llm, ModelSpec, registry},
    },
};
use anime_mascots::Mascot;
use chrono::{DateTime, NaiveDate, Utc};
pub use delivery::{EditorialReply, EditorialRequest, EditorialTask, exchange};
pub use facts::EditorialFact;
pub use note::{EditorialNote, NoteSection, submit};
pub use preparation::{prepare_one, refresh, run};
use recovery::Loss;
pub use recovery::withdraw;
pub use research::Research;
pub use search::{
    EditorialSearch, EditorialSearchItem, EditorialSearchState, EditorialSearchStep,
    EditorialSearchTrouble, EditorialSearchVerdict, last_search,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
pub use thoughts::{EditorialPoll, save_votes};
pub use topics::{EditorialTopic, decide_topic, replenish, topics, want_topics};
use utoipa::ToSchema;
pub use wikipedia::Wikipedia;

#[derive(Serialize, Deserialize, FromRow, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialSettings {
    pub mode: EditorialMode,
    pub author: Option<String>,
    pub model: Option<String>,
    /// Модель, которая читает источники и выписывает факты; пусто — та же, что пишет пост.
    #[serde(default)]
    pub reader: Option<String>,
    pub prompt: String,
    /// Дни автосбора по ISO: 1 — понедельник, 7 — воскресенье.
    pub weekdays: Vec<i16>,
}
#[derive(Serialize, ToSchema, FromRow)]
pub struct EditorialPost {
    pub id: i64,
    pub revision: i32,
    pub day: NaiveDate,
    pub test: bool,
    pub author: String,
    pub caption: String,
    pub state: EditorialState,
    pub created_at: DateTime<Utc>,
    /// Текст написала модель, а не шаблон.
    pub generated: bool,
    /// Модель, которой поручен текст; пусто — без модели.
    pub model: Option<String>,
    /// Сколько секунд идёт подготовка; пусто — не готовится.
    pub elapsed: Option<i32>,
    /// Версию ещё можно убрать из очереди.
    #[sqlx(skip)]
    pub removable: bool,
    pub message_id: Option<i32>,
    /// Почему версия не вышла: `preparation`, `delivery`, `facts`, `unconfirmed`, `expired`, `voice`, `withdrawn`.
    pub reason: Option<String>,
}
#[derive(Serialize, ToSchema)]
pub struct EditorialStatus {
    pub rubric: EditorialRubric,
    pub collect_hour: u32,
    pub publish_hour: u32,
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

pub async fn status(
    db: &PgPool,
    llm: &Llm,
    rubric: EditorialRubric,
) -> Result<EditorialStatus, ApiError> {
    let settings = sqlx::query_as(
        "select mode,author,model,reader,prompt,weekdays from hub.editorial_rubrics where code=$1",
    )
    .bind(rubric)
    .fetch_one(db)
    .await?;
    let mut posts: Vec<EditorialPost> = sqlx::query_as(
        "select v.id,v.revision,p.day,p.channel is null as test,v.author,
        v.caption,v.state,v.created_at,v.generated,v.message_id,v.reason,
        -- свой пост без пересказа модели не отдаётся
        case when p.facts->>'voice'='false' then null else v.model end as model,
        case when v.state='preparing' then greatest(0,extract(epoch from now()-v.started_at))::int end as elapsed
        from hub.editorial_versions v join hub.editorial_posts p using(id)
        where p.rubric=$1 order by v.created_at desc,v.id desc,v.revision desc limit 100",
    )
    .bind(rubric)
    .fetch_all(db)
    .await?;
    for p in &mut posts {
        p.removable = super::editorial_flow::withdrawable(p.state);
    }
    let models = registry::load(db, llm)
        .await?
        .config()
        .models
        .iter()
        .map(|m| m.id.clone())
        .collect();
    let (collect_hour, publish_hour) = rubric.hours();
    Ok(EditorialStatus {
        rubric,
        collect_hour,
        publish_hour,
        settings,
        posts,
        models,
        authors: Mascot::ALL.map(|m| m.name().to_owned()).to_vec(),
    })
}

pub async fn save(
    db: &PgPool,
    llm: &Llm,
    rubric: EditorialRubric,
    actor: &str,
    mut s: EditorialSettings,
) -> Result<(), ApiError> {
    s.weekdays.sort_unstable();
    s.weekdays.dedup();
    if s.prompt.chars().count() > 1200
        || s.prompt.contains('\0')
        || s.author
            .as_deref()
            .is_some_and(|a| Mascot::from_name(a).is_none())
        || s.weekdays.is_empty()
        || s.weekdays.iter().any(|d| !(1..=7).contains(d))
    {
        return Err(ApiError::invalid("invalid editorial settings"));
    }
    if s.model.is_some() || s.reader.is_some() {
        let active = registry::load(db, llm).await?;
        let known = |id: &Option<String>| {
            id.as_deref()
                .is_none_or(|id| active.config().model(id).is_some())
        };
        if !known(&s.model) || !known(&s.reader) {
            return Err(ApiError::invalid("unknown model"));
        }
    }
    let mut tx = db.begin().await?;
    sqlx::query(
        "update hub.editorial_rubrics
        set mode=$1,author=$2,model=$3,prompt=$4,weekdays=$6,reader=$7,checked_at=null
        where code=$5",
    )
    .bind(s.mode)
    .bind(&s.author)
    .bind(&s.model)
    .bind(&s.prompt)
    .bind(rubric)
    .bind(&s.weekdays)
    .bind(&s.reader)
    .execute(&mut *tx)
    .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.settings",
        "rubric",
        rubric.code(),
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

#[derive(Clone, Copy)]
enum Target {
    Live(i64),
    DatedTest,
    Preview,
}

pub async fn generate(
    db: &PgPool,
    rubric: EditorialRubric,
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
    let settings = lock_settings(&mut tx, rubric).await?;
    let target = match (body.test, body.day, channel) {
        (true, None, _) => Target::Preview,
        (true, Some(_), _) => Target::DatedTest,
        (false, _, Some(ch)) => Target::Live(ch),
        _ => return Err(ApiError::invalid("missing channel")),
    };
    let Some(id) = enqueue(&mut tx, rubric, day, target, &settings).await? else {
        if !body.test && sqlx::query_scalar::<_, bool>(
            "select exists(select from hub.editorial_posts where rubric=$1 and day=$2 and channel is not null and closed_at is null)"
        ).bind(rubric).bind(day).fetch_one(&mut *tx).await? {
            return Err(ApiError::EditorialAlreadyExists);
        }
        // сбор «Итогов» мог попросить бота закрыть опрос: эту просьбу сохраняем
        tx.commit().await?;
        return Err(ApiError::Conflict("no eligible titles".into()));
    };
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.generate",
        "post",
        &id.to_string(),
        None,
        Some(serde_json::json!({"rubric":rubric,"test":body.test,"day":day})),
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn lock_settings(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
) -> Result<EditorialSettings, sqlx::Error> {
    sqlx::query_as(
        "select mode,author,model,reader,prompt,weekdays from hub.editorial_rubrics where code=$1 for update",
    )
    .bind(rubric)
    .fetch_one(conn)
    .await
}

// Все пути создания держат блокировку рубрики до резервирования тайтлов.
async fn enqueue(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    day: NaiveDate,
    target: Target,
    s: &EditorialSettings,
) -> Result<Option<i64>, sqlx::Error> {
    let channel = match target {
        Target::Live(ch) => Some(ch),
        Target::DatedTest | Target::Preview => None,
    };
    let Some(snapshot) = rubric.collect(conn, day, target).await? else {
        return Ok(None);
    };
    insert(conn, rubric, day, channel, snapshot, s).await
}

/// Первая версия выпуска. `None` — за этот день уже есть открытый выпуск рубрики.
async fn insert(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    day: NaiveDate,
    channel: Option<i64>,
    snapshot: rubric::Snapshot,
    s: &EditorialSettings,
) -> Result<Option<i64>, sqlx::Error> {
    let author = s.author.as_deref().unwrap_or_else(|| {
        snapshot
            .author
            .unwrap_or_else(|| Mascot::of_day(day))
            .name()
    });
    let Some(id) = sqlx::query_scalar::<_, i64>(
        "insert into hub.editorial_posts(rubric,day,channel,facts)
        values($4,$1,$2,$3) on conflict do nothing returning id",
    )
    .bind(day)
    .bind(channel)
    .bind(snapshot.facts)
    .bind(rubric)
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(None);
    };
    if channel.is_some() {
        reserve(conn, rubric, id, &snapshot.ids).await?;
        sqlx::query("update hub.editorial_topics set post_id=$1 where id=$2")
            .bind(id)
            .bind(snapshot.topic)
            .execute(&mut *conn)
            .await?;
        if let Some((provider, news)) = snapshot.news {
            sqlx::query("update hub.editorial_news set post_id=$1 where provider=$2 and id=$3")
                .bind(id)
                .bind(provider)
                .bind(news)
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

/// Занимает тайтлы за боевым выпуском.
async fn reserve(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    post: i64,
    titles: &[i64],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into hub.editorial_items(rubric,post_id,title_id) select $1,$2,unnest($3::bigint[])",
    )
    .bind(rubric)
    .bind(post)
    .bind(titles)
    .execute(conn)
    .await?;
    Ok(())
}

pub fn channel(config: &crate::config::Config) -> Option<i64> {
    let chat = config.web.moderation_chat_id.filter(|id| *id < 0)?;
    config.digest_channel_id.filter(|v| *v != chat)
}
