//! Поддержка через бота хаба (`docs/support.md`): обращения людей и их связь с постами канала поддержки. Текст переписки не хранится:
//! бот копирует сообщения средствами Telegram, здесь только номера обращений и сообщений.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::{config::Config, error::ApiError};

/// Столько сообщений человек может прислать за час.
pub const PER_HOUR: i64 = 30;
/// Через столько дней тишины открытое обращение считается законченным, и новое сообщение заводит следующее.
pub const QUIET_DAYS: i32 = 7;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SupportTopic {
    #[default]
    General,
    /// Вопрос об оплате или возврате (`/paysupport`).
    Payment,
}

impl SupportTopic {
    fn as_str(self) -> &'static str {
        match self {
            SupportTopic::General => "general",
            SupportTopic::Payment => "payment",
        }
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenSupportTicket {
    /// Тема нового обращения; у уже открытого не меняется.
    #[serde(default)]
    pub topic: SupportTopic,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct SupportTicket {
    pub id: i64,
    /// Шапка обращения в канале поддержки; пусто — её ещё нет, бот публикует её первой.
    pub head_message_id: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SupportPost {
    /// Пост в канале поддержки.
    pub message_id: i64,
    /// Сообщение человека, которое в нём скопировано; пусто — это шапка обращения.
    #[serde(default)]
    pub user_message_id: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SupportReplyTo {
    /// Пост канала поддержки, на который ответила команда.
    pub message_id: i64,
}

/// Кому передать ответ команды.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct SupportRecipient {
    pub ticket_id: i64,
    pub telegram_id: i64,
    /// Сообщение человека, на которое отвечают (у ответа на шапку — первое в обращении).
    pub user_message_id: Option<i64>,
    pub language: String,
}

fn channel(config: &Config) -> Result<i64, ApiError> {
    config
        .support_chat_id
        .ok_or_else(|| ApiError::NotFound("support is not configured".into()))
}

/// Открытое обращение человека: прежнее или новое.
pub async fn open(
    db: &PgPool,
    config: &Config,
    user_id: i64,
    topic: SupportTopic,
) -> Result<SupportTicket, ApiError> {
    let chat_id = channel(config)?;
    let sent: i64 = sqlx::query_scalar(
        "select count(*) from hub.support_posts p join hub.support_tickets t on t.id = p.ticket_id
         where t.user_id = $1 and p.user_message_id is not null and p.created_at > now() - interval '1 hour'",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    if sent >= PER_HOUR {
        return Err(ApiError::RateLimited {
            retry_after_secs: 3600,
        });
    }
    let mut tx = db.begin().await?;
    sqlx::query(
        "update hub.support_tickets set status = 'closed', closed_at = now()
         where user_id = $1 and status = 'open' and last_message_at < now() - make_interval(days => $2)",
    )
    .bind(user_id)
    .bind(QUIET_DAYS)
    .execute(&mut *tx)
    .await?;
    let id: i64 = sqlx::query_scalar(
        "insert into hub.support_tickets (user_id, topic) values ($1, $2)
         on conflict (user_id) where status = 'open' do update set last_message_at = now()
         returning id",
    )
    .bind(user_id)
    .bind(topic.as_str())
    .fetch_one(&mut *tx)
    .await?;
    let head_message_id = sqlx::query_scalar(
        "select message_id from hub.support_posts
         where ticket_id = $1 and chat_id = $2 and user_message_id is null order by created_at limit 1",
    )
    .bind(id)
    .bind(chat_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(SupportTicket {
        id,
        head_message_id,
    })
}

/// Запомнить пост канала. Повтор безопасен.
pub async fn add_post(
    db: &PgPool,
    config: &Config,
    ticket_id: i64,
    post: SupportPost,
) -> Result<(), ApiError> {
    let chat_id = channel(config)?;
    exists(db, ticket_id).await?;
    sqlx::query(
        "insert into hub.support_posts (chat_id, message_id, ticket_id, user_message_id) values ($1, $2, $3, $4)
         on conflict (chat_id, message_id) do nothing",
    )
    .bind(chat_id)
    .bind(post.message_id)
    .bind(ticket_id)
    .bind(post.user_message_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Команда ответила на пост: чей он. Ответ продлевает открытое обращение, чтобы человек мог продолжить тот же разговор.
pub async fn recipient(
    db: &PgPool,
    config: &Config,
    message_id: i64,
) -> Result<SupportRecipient, ApiError> {
    let found: Option<SupportRecipient> = sqlx::query_as(
        "with post as (
             select ticket_id, user_message_id from hub.support_posts where chat_id = $1 and message_id = $2
         ), touched as (
             update hub.support_tickets set last_message_at = now()
             where id = (select ticket_id from post) and status = 'open'
         )
         select t.id as ticket_id, i.external_id::bigint as telegram_id, u.language,
                coalesce(p.user_message_id,
                         (select f.user_message_id from hub.support_posts f
                          where f.ticket_id = t.id and f.user_message_id is not null
                          order by f.created_at, f.message_id limit 1)) as user_message_id
         from post p
         join hub.support_tickets t on t.id = p.ticket_id
         join hub.users u on u.id = t.user_id
         join hub.identities i on i.user_id = t.user_id and i.provider = 'telegram'
         limit 1",
    )
    .bind(channel(config)?)
    .bind(message_id)
    .fetch_optional(db)
    .await?;
    found.ok_or_else(|| ApiError::NotFound("the post does not belong to a ticket".into()))
}

/// Закрыть обращение: следующее сообщение человека заведёт новое. Повтор безопасен.
pub async fn close(db: &PgPool, ticket_id: i64) -> Result<(), ApiError> {
    exists(db, ticket_id).await?;
    sqlx::query(
        "update hub.support_tickets set status = 'closed', closed_at = now() where id = $1 and status = 'open'",
    )
    .bind(ticket_id)
    .execute(db)
    .await?;
    Ok(())
}

async fn exists(db: &PgPool, ticket_id: i64) -> Result<(), ApiError> {
    let found: bool =
        sqlx::query_scalar("select exists (select 1 from hub.support_tickets where id = $1)")
            .bind(ticket_id)
            .fetch_one(db)
            .await?;
    found
        .then_some(())
        .ok_or_else(|| ApiError::NotFound(format!("support ticket {ticket_id} does not exist")))
}

/// Ссылка «написать в поддержку» для сайта: хаб открывается сразу на вводе вопроса. `None` — поддержка не настроена или хаб ещё не запускался.
pub async fn link(db: &PgPool, config: &Config) -> Result<Option<String>, sqlx::Error> {
    if config.support_chat_id.is_none() {
        return Ok(None);
    }
    let url = super::bots::hub_url(db).await?;
    Ok(url.map(|u| format!("{u}?start=support")))
}
