//! Посты канала: реестр того, что в нём сейчас есть. Telegram не сообщает ботам об удалении, поэтому последние посты бот сверяет сам
//! (`bots/announcer/channel.go`): берёт здесь порцию номеров и возвращает, какие пропали.
use crate::{
    error::ApiError,
    services::{catalog::excerpt, editorial, events},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

/// Сколько последних постов сверяем и сколько за один обход: раз в две минуты по десять — каждый проверяется примерно раз в десять минут.
const WATCHED: i64 = 50;
const PORTION: i64 = 10;
/// Знаков чужого поста в базе.
const TEXT: usize = 4000;

/// SQL-условие «пост канала на месте»: не удалён и удалять его не просили. Аргументы — выражения канала и номера сообщения.
macro_rules! still_posted {
    ($channel:literal, $message:literal) => {
        concat!(
            "not exists(select from hub.channel_posts gone where gone.channel=",
            $channel,
            " and gone.message_id=",
            $message,
            " and (gone.deleted_at is not null or gone.removal is not null))"
        )
    };
}
pub(super) use still_posted;

/// Чей это пост.
#[derive(Clone, Copy)]
pub(super) enum Origin {
    Edition(i64),
    Digest(i64),
}

/// Запоминает вышедший пост бота.
pub(super) async fn record(
    conn: &mut PgConnection,
    channel: i64,
    message_id: i32,
    origin: Origin,
) -> Result<(), sqlx::Error> {
    let (post, digest) = match origin {
        Origin::Edition(id) => (Some(id), None),
        Origin::Digest(id) => (None, Some(id)),
    };
    sqlx::query(
        "insert into hub.channel_posts(channel,message_id,post_id,digest_id) values($1,$2,$3,$4)
        on conflict (channel,message_id) do update set post_id=excluded.post_id,digest_id=excluded.digest_id,text=''",
    )
    .bind(channel)
    .bind(message_id)
    .bind(post)
    .bind(digest)
    .execute(conn)
    .await?;
    Ok(())
}

/// Пост, который человек написал или поправил в канале.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChannelSeen {
    pub message_id: i32,
    pub text: String,
    pub posted_at: DateTime<Utc>,
    /// У поста есть кнопки: проверять его нельзя, проверка бы их стёрла.
    pub buttons: bool,
}

/// Обмен с ботом: что он узнал о канале и что ему сделать дальше.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChannelSync {
    pub channel: i64,
    /// Имя публичного канала без `@`; пустая строка — канал закрытый.
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub seen: Vec<ChannelSeen>,
    /// Этих постов в канале больше нет.
    #[serde(default)]
    pub gone: Vec<i32>,
    /// Эти посты Telegram удалить не разрешил.
    #[serde(default)]
    pub refused: Vec<i32>,
    /// Выдать следующую порцию.
    #[serde(default)]
    pub claim: bool,
}

#[derive(Serialize, ToSchema)]
pub struct ChannelWork {
    /// Проверить, на месте ли посты.
    pub check: Vec<i32>,
    /// Удалить из канала.
    pub remove: Vec<ChannelRemoval>,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct ChannelRemoval {
    pub message_id: i32,
    /// Опрос, отправленный вслед за постом.
    pub poll_id: Option<i32>,
}

pub async fn sync(db: &PgPool, r: ChannelSync) -> Result<ChannelWork, ApiError> {
    let mut tx = db.begin().await?;
    if let Some(name) = r
        .username
        .as_deref()
        .filter(|n| n.is_empty() || valid_username(n))
    {
        sqlx::query(
            "insert into hub.channels(id,username) values($1,nullif($2,''))
            on conflict (id) do update set username=excluded.username,updated_at=now()",
        )
        .bind(r.channel)
        .bind(name)
        .execute(&mut *tx)
        .await?;
    }
    for post in &r.seen {
        remember(&mut tx, r.channel, post).await?;
    }
    for id in &r.gone {
        vanished(&mut tx, r.channel, *id).await?;
    }
    sqlx::query(
        "update hub.channel_posts set removal='refused'
        where channel=$1 and message_id=any($2) and removal='asked' and deleted_at is null",
    )
    .bind(r.channel)
    .bind(&r.refused)
    .execute(&mut *tx)
    .await?;
    let mut work = ChannelWork {
        check: vec![],
        remove: vec![],
    };
    if r.claim {
        work.remove = sqlx::query_as(
            "select c.message_id,p.poll_id from hub.channel_posts c left join hub.editorial_posts p on p.id=c.post_id
            where c.channel=$1 and c.removal='asked' and c.deleted_at is null order by c.message_id limit $2",
        )
        .bind(r.channel)
        .bind(PORTION)
        .fetch_all(&mut *tx)
        .await?;
        work.check = sqlx::query_scalar(
            "update hub.channel_posts c set checked_at=now() where c.channel=$1 and c.message_id in (
                select message_id from (select message_id,checked_at,checkable,removal from hub.channel_posts
                    where channel=$1 and deleted_at is null order by message_id desc limit $2) latest
                where checkable and removal is distinct from 'asked'
                and (checked_at is null or checked_at<now()-interval '8 minutes')
                order by checked_at nulls first,message_id desc limit $3)
            returning message_id",
        )
        .bind(r.channel)
        .bind(WATCHED)
        .bind(PORTION)
        .fetch_all(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(work)
}

fn valid_username(name: &str) -> bool {
    (4..=32).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

async fn remember(
    conn: &mut PgConnection,
    channel: i64,
    post: &ChannelSeen,
) -> Result<(), sqlx::Error> {
    if post.message_id <= 0 {
        return Ok(());
    }
    let text = excerpt::cut(post.text.replace('\0', "").trim(), TEXT);
    // правка дописывает только посты людей: у выпусков свой текст
    sqlx::query(
        "insert into hub.channel_posts(channel,message_id,text,posted_at,checkable) select $1,$2,$3,$4,not $5 where $3<>''
        on conflict (channel,message_id) do update set text=excluded.text,checkable=excluded.checkable
        where channel_posts.post_id is null and channel_posts.digest_id is null",
    )
    .bind(channel)
    .bind(post.message_id)
    .bind(text)
    .bind(post.posted_at)
    .bind(post.buttons)
    .execute(conn)
    .await?;
    Ok(())
}

/// Пост пропал из канала. Выпуск вне расписания освобождает свои тайтлы и тему: его обычно делают ради проверки. Плановый оставляет их за
/// собой, как отклонённый: раз его убрали, повторять тот же материал не нужно. Дайджест больше не обновляется, и его можно выпустить заново.
async fn vanished(conn: &mut PgConnection, channel: i64, message_id: i32) -> Result<(), ApiError> {
    let row: Option<(Option<i64>, Option<i64>)> = sqlx::query_as(
        "update hub.channel_posts set deleted_at=now(),removal=null
        where channel=$1 and message_id=$2 and deleted_at is null returning post_id,digest_id",
    )
    .bind(channel)
    .bind(message_id)
    .fetch_optional(&mut *conn)
    .await?;
    match row {
        Some((Some(post), _)) => editorial::release_forced(conn, post).await?,
        Some((_, Some(digest))) => {
            sqlx::query(
                "update hub.channel_digest set state='rejected' where id=$1 and message_id=$2",
            )
            .bind(digest)
            .bind(message_id)
            .execute(conn)
            .await?;
        }
        _ => {}
    }
    Ok(())
}

/// Просит бота удалить пост из канала. Маскоты и сайт перестают его видеть сразу.
pub async fn remove(
    db: &PgPool,
    actor: &str,
    channel: Option<i64>,
    message_id: i32,
) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let asked = sqlx::query(
        "update hub.channel_posts set removal='asked'
        where channel=$1 and message_id=$2 and deleted_at is null and removal is distinct from 'asked'",
    )
    .bind(channel)
    .bind(message_id)
    .execute(&mut *tx)
    .await?;
    if asked.rows_affected() == 0 {
        return Err(ApiError::NotFound("post is not in the channel".into()));
    }
    let data = serde_json::json!({"message_id":message_id});
    events::audit(
        &mut tx,
        "admin",
        actor,
        "channel.remove",
        "message",
        &message_id.to_string(),
        None,
        None,
    )
    .await?;
    events::emit(&mut tx, "editorial.remove", None, data).await?;
    tx.commit().await?;
    Ok(())
}
