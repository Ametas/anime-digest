//! Редакция. Формат рубрики определяет факты, транспорт забирает только готовую версию.
mod background;
mod binge;
mod blurbs;
mod card;
mod channels;
mod chapters;
mod facts;
mod focus;
mod history;
mod lines;
mod listing;
mod manga_tasks;
mod note;
mod picks;
mod pitch;
mod posters;
mod prose;
mod read_on;
mod recovery;
mod research;
mod rubric;
mod schedule;
mod search;
mod slides;
mod stories;
mod thoughts;
mod titles;
mod topics;
mod wikipedia;
pub use super::editorial_flow::EditorialState;
pub use crate::services::channel::{
    Channels, EditorialChannel, EditorialRubric, channel, channels,
};
pub(crate) use channels::ChannelRules;
pub(crate) use rubric::RubricRules;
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
pub use delivery::{EditorialReply, EditorialRequest, EditorialTask, exchange, publish};
pub use facts::EditorialFact;
pub use history::{EditorialPost, whole_history};
pub use note::{EditorialNote, NoteSection, submit};
pub use preparation::{prepare_one, refresh, run};
use recovery::Loss;
pub use recovery::withdraw;
pub(in crate::services) use recovery::{clock, release_forced};
pub use research::Research;
pub use schedule::{
    ChannelSchedule, DigestPlan, RubricOutlook, RubricPlan, SchedulePlan, save_schedule, schedule,
};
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
    /// Дни автосбора по ISO: 1 — понедельник, 7 — воскресенье; пусто — по расписанию не выходит.
    pub weekdays: Vec<i16>,
    /// Время выхода, минуты от полуночи по Москве.
    pub publish_minute: i16,
}
#[derive(Serialize, ToSchema)]
pub struct EditorialStatus {
    pub rubric: EditorialRubric,
    /// С какой минуты дня по Москве автосбор ищет материал.
    pub collect_minute: i16,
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
    /// Вне расписания: готовый выпуск уходит в канал сразу, без превью в чате модерации.
    #[serde(default)]
    pub now: bool,
}

pub async fn status(
    db: &PgPool,
    llm: &Llm,
    rubric: EditorialRubric,
) -> Result<EditorialStatus, ApiError> {
    let settings: EditorialSettings = sqlx::query_as(
        "select mode,author,model,reader,prompt,weekdays,publish_minute from hub.editorial_rubrics where code=$1",
    )
    .bind(rubric)
    .fetch_one(db)
    .await?;
    let posts = history::of_rubric(db, rubric).await?;
    Ok(EditorialStatus {
        rubric,
        collect_minute: rubric.collect_minute(settings.publish_minute),
        settings,
        posts,
        models: models(db, llm).await?,
        authors: authors(),
    })
}

fn authors() -> Vec<String> {
    Mascot::ALL.map(|m| m.name().to_owned()).to_vec()
}

async fn models(db: &PgPool, llm: &Llm) -> Result<Vec<String>, ApiError> {
    let active = registry::load(db, llm).await?;
    Ok(active
        .config()
        .models
        .iter()
        .map(|m| m.id.clone())
        .collect())
}

fn known_author(author: Option<&str>) -> Result<(), ApiError> {
    if author.is_some_and(|a| Mascot::from_name(a).is_none()) {
        return Err(ApiError::invalid("unknown author"));
    }
    Ok(())
}

/// Все выбранные модели подключены. Пустые — «без модели».
async fn known_models(
    db: &PgPool,
    llm: &Llm,
    chosen: impl Iterator<Item = Option<&str>>,
) -> Result<(), ApiError> {
    let chosen: Vec<_> = chosen.flatten().collect();
    if chosen.is_empty() {
        return Ok(());
    }
    let active = registry::load(db, llm).await?;
    if chosen.iter().any(|id| active.config().model(id).is_none()) {
        return Err(ApiError::invalid("unknown model"));
    }
    Ok(())
}

pub async fn save(
    db: &PgPool,
    llm: &Llm,
    rubric: EditorialRubric,
    actor: &str,
    mut s: EditorialSettings,
) -> Result<(), ApiError> {
    let days = schedule::valid_days(std::mem::take(&mut s.weekdays));
    if s.prompt.chars().count() > 1200
        || s.prompt.contains('\0')
        || !schedule::valid_time(s.publish_minute)
    {
        return Err(ApiError::invalid("invalid editorial settings"));
    }
    s.weekdays = days.ok_or_else(|| ApiError::invalid("invalid weekdays"))?;
    known_author(s.author.as_deref())?;
    known_models(
        db,
        llm,
        [s.model.as_deref(), s.reader.as_deref()].into_iter(),
    )
    .await?;
    let mut tx = db.begin().await?;
    sqlx::query(
        "update hub.editorial_rubrics
        set mode=$1,author=$2,model=$3,prompt=$4,weekdays=$6,reader=$7,publish_minute=$8,checked_at=null
        where code=$5",
    )
    .bind(s.mode)
    .bind(&s.author)
    .bind(&s.model)
    .bind(&s.prompt)
    .bind(rubric)
    .bind(&s.weekdays)
    .bind(&s.reader)
    .bind(s.publish_minute)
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
pub(crate) enum Target {
    Live(i64),
    /// В канал сразу, вне расписания.
    Now(i64),
    DatedTest,
    Preview,
}

impl Target {
    fn channel(self) -> Option<i64> {
        match self {
            Target::Live(ch) | Target::Now(ch) => Some(ch),
            Target::DatedTest | Target::Preview => None,
        }
    }
    /// Идёт в канал: занимает тайтлы, тему и новость.
    fn live(self) -> bool {
        self.channel().is_some()
    }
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
    if day > today || (!body.test && (day != today || channel.is_none())) || (body.test && body.now)
    {
        return Err(ApiError::invalid(
            "live editions require today's date and channel",
        ));
    }
    let mut tx = db.begin().await?;
    let settings = lock_settings(&mut tx, rubric).await?;
    let target = match (body.test, body.day, channel) {
        (true, None, _) => Target::Preview,
        (true, Some(_), _) => Target::DatedTest,
        (false, _, Some(ch)) if body.now => Target::Now(ch),
        (false, _, Some(ch)) => Target::Live(ch),
        _ => return Err(ApiError::invalid("missing channel")),
    };
    let Some(id) = enqueue(&mut tx, rubric, day, target, &settings).await? else {
        if !body.test && !body.now && sqlx::query_scalar::<_, bool>(
            "select exists(select from hub.editorial_posts where rubric=$1 and day=$2 and channel is not null and closed_at is null and not forced)"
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
        Some(serde_json::json!({"rubric":rubric,"test":body.test,"now":body.now,"day":day})),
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
        "select mode,author,model,reader,prompt,weekdays,publish_minute from hub.editorial_rubrics where code=$1 for update",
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
    let Some(snapshot) = rubric.collect(conn, day, target).await? else {
        return Ok(None);
    };
    insert(conn, rubric, day, target, snapshot, s).await
}

/// Первая версия выпуска. `None` — за этот день уже есть открытый выпуск рубрики.
async fn insert(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    day: NaiveDate,
    target: Target,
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
        "insert into hub.editorial_posts(rubric,day,channel,facts,forced)
        values($4,$1,$2,$3,$5) on conflict do nothing returning id",
    )
    .bind(day)
    .bind(target.channel())
    .bind(snapshot.facts)
    .bind(rubric)
    .bind(matches!(target, Target::Now(_)))
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(None);
    };
    if target.live() {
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
