//! Поддержка через бота хаба (`docs/support.md`): у человека один топик в группе команды. Текст переписки не хранится:
//! бот копирует сообщения средствами Telegram, здесь только номера топиков и сообщений, состояние разговора и лимит.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::{config::Config, error::ApiError};

/// Столько сообщений человек может прислать за час.
pub const PER_HOUR: i64 = 30;
/// Через столько дней тишины следующее сообщение начинает разговор заново.
pub const QUIET_DAYS: i32 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SupportState {
    /// Разговор начался: первое сообщение, первое после закрытия или после недели тишины.
    Started,
    Continued,
    /// Человек отмечен как спам: сообщение команде не передаём.
    Spam,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupportThread {
    pub state: SupportState,
    /// Топик человека; пусто — его ещё нет, бот создаёт его и сообщает номер.
    pub topic_id: Option<i64>,
    pub person: SupportPerson,
}

/// Что показать команде в карточке нового топика.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct SupportPerson {
    pub since: DateTime<Utc>,
    pub plan_name: String,
    /// Сколько записей в дневнике: аниме и манга.
    pub anime: i64,
    pub manga: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutSupportTopic {
    pub topic_id: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SupportPost {
    /// Копия в топике.
    pub message_id: i64,
    /// Сообщение человека в личке с ботом.
    pub user_message_id: i64,
}

/// Сообщение команды: в каком топике оно написано и на что отвечает.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SupportAnswer {
    #[serde(default)]
    pub topic_id: Option<i64>,
    #[serde(default)]
    pub reply_to: Option<i64>,
}

/// Кому передать ответ команды.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct SupportRecipient {
    pub telegram_id: i64,
    /// Сообщение человека, на которое отвечают; пусто — ответ не на конкретное сообщение.
    pub user_message_id: Option<i64>,
    pub language: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SupportStatus {
    Open,
    Closed,
    Spam,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutSupportStatus {
    pub status: SupportStatus,
}

fn chat(config: &Config) -> Result<i64, ApiError> {
    config
        .support_chat_id
        .ok_or_else(|| ApiError::NotFound("support is not configured".into()))
}

/// Человек пишет в поддержку: начат ли разговор, где его топик и можно ли передать сообщение.
pub async fn incoming(
    db: &PgPool,
    config: &Config,
    user_id: i64,
) -> Result<SupportThread, ApiError> {
    let chat_id = chat(config)?;
    let mut tx = db.begin().await?;
    let created = sqlx::query(
        "insert into hub.support_threads (user_id) values ($1) on conflict (user_id) do nothing",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    let (status, topic_id, quiet): (String, Option<i64>, bool) = sqlx::query_as(
        "select status, case when chat_id = $2 then topic_id end, last_message_at < now() - make_interval(days => $3)
         from hub.support_threads where user_id = $1 for update",
    )
    .bind(user_id)
    .bind(chat_id)
    .bind(QUIET_DAYS)
    .fetch_one(&mut *tx)
    .await?;
    let state = match status.as_str() {
        "spam" => SupportState::Spam,
        "closed" => SupportState::Started,
        _ if created || quiet => SupportState::Started,
        _ => SupportState::Continued,
    };
    if state != SupportState::Spam {
        within_limit(&mut tx, user_id).await?;
        sqlx::query(
            "update hub.support_threads set status = 'open', last_message_at = now() where user_id = $1",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(SupportThread {
        state,
        topic_id,
        person: person(db, user_id).await?,
    })
}

async fn within_limit(tx: &mut sqlx::PgConnection, user_id: i64) -> Result<(), ApiError> {
    let sent: i64 = sqlx::query_scalar(
        "select count(*) from hub.support_posts where user_id = $1 and created_at > now() - interval '1 hour'",
    )
    .bind(user_id)
    .fetch_one(tx)
    .await?;
    if sent >= PER_HOUR {
        return Err(ApiError::RateLimited {
            retry_after_secs: 3600,
        });
    }
    Ok(())
}

async fn person(db: &PgPool, user_id: i64) -> Result<SupportPerson, sqlx::Error> {
    sqlx::query_as(
        "select u.created_at as since, p.name as plan_name, d.anime, d.manga
         from hub.users u
         cross join lateral (select plan_code from billing.v_user_plan where user_id = u.id) up
         join billing.plans p on p.code = up.plan_code
         cross join lateral (
             select count(*) filter (where t.media_type = 'anime') as anime, count(*) filter (where t.media_type = 'manga') as manga
             from diary.entries e join catalog.titles t on t.id = e.title_id where e.user_id = u.id
         ) d
         where u.id = $1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
}

/// Запомнить созданный топик человека (или новый вместо удалённого).
pub async fn put_topic(
    db: &PgPool,
    config: &Config,
    user_id: i64,
    topic_id: i64,
) -> Result<(), ApiError> {
    let updated = sqlx::query(
        "update hub.support_threads set chat_id = $2, topic_id = $3 where user_id = $1",
    )
    .bind(user_id)
    .bind(chat(config)?)
    .bind(topic_id)
    .execute(db)
    .await?
    .rows_affected();
    found(updated)
}

/// Запомнить копию сообщения человека в топике. Повтор безопасен.
pub async fn add_post(
    db: &PgPool,
    config: &Config,
    user_id: i64,
    post: SupportPost,
) -> Result<(), ApiError> {
    sqlx::query(
        "insert into hub.support_posts (chat_id, message_id, user_id, user_message_id)
         select $1, $2, user_id, $4 from hub.support_threads where user_id = $3
         on conflict (chat_id, message_id) do nothing",
    )
    .bind(chat(config)?)
    .bind(post.message_id)
    .bind(user_id)
    .bind(post.user_message_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Чей это топик или чьё сообщение, на которое ответила команда. Ответ продлевает разговор.
pub async fn recipient(
    db: &PgPool,
    config: &Config,
    answer: SupportAnswer,
) -> Result<SupportRecipient, ApiError> {
    let found: Option<SupportRecipient> = sqlx::query_as(
        "with post as (
             select user_id, user_message_id from hub.support_posts where chat_id = $1 and message_id = $3
         ), who as (
             select user_id from hub.support_threads where chat_id = $1 and topic_id = $2
             union all
             select user_id from post where $2::bigint is null
         ), touched as (
             update hub.support_threads set last_message_at = now() where user_id in (select user_id from who)
         )
         select i.external_id::bigint as telegram_id, u.language,
                (select p.user_message_id from post p where p.user_id = u.id) as user_message_id
         from who
         join hub.users u on u.id = who.user_id
         join hub.identities i on i.user_id = u.id and i.provider = 'telegram'
         limit 1",
    )
    .bind(chat(config)?)
    .bind(answer.topic_id)
    .bind(answer.reply_to)
    .fetch_optional(db)
    .await?;
    found.ok_or_else(|| ApiError::NotFound("nobody is talking to support here".into()))
}

/// Решение команды о разговоре. Закрытие не снимает отметку «спам»: топик спамера тоже закрыт, а вернуть человека можно только явно.
pub async fn put_status(
    db: &PgPool,
    config: &Config,
    topic_id: i64,
    status: SupportStatus,
) -> Result<(), ApiError> {
    let status = match status {
        SupportStatus::Open => "open",
        SupportStatus::Closed => "closed",
        SupportStatus::Spam => "spam",
    };
    let updated = sqlx::query(
        "update hub.support_threads set status = case when $3 = 'closed' and status = 'spam' then status else $3 end
         where chat_id = $1 and topic_id = $2",
    )
    .bind(chat(config)?)
    .bind(topic_id)
    .bind(status)
    .execute(db)
    .await?
    .rows_affected();
    found(updated)
}

fn found(rows: u64) -> Result<(), ApiError> {
    (rows > 0)
        .then_some(())
        .ok_or_else(|| ApiError::NotFound("there is no such support topic".into()))
}

/// Ссылка «написать в поддержку» для сайта: хаб открывается сразу на вводе вопроса. `None` — поддержка не настроена или хаб ещё не запускался.
pub async fn link(db: &PgPool, config: &Config) -> Result<Option<String>, sqlx::Error> {
    if config.support_chat_id.is_none() {
        return Ok(None);
    }
    let url = super::bots::hub_url(db).await?;
    Ok(url.map(|u| format!("{u}?start=support")))
}
