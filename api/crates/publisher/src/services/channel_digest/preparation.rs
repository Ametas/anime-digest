//! NOTIFY ускоряет запуск. Источник истины — очередь в Postgres, в том числе после рестарта.
use super::{Published, RUBRIC, Window, alarm, editorial, events, recovery, render, schedule};
use crate::services::{
    bots, channel_memory,
    channel_pose::{self, Issue},
    channel_reaction::{self, Reaction},
    channel_runtime::{self, Kit},
    channel_site::Site,
    llm::Llm,
};
use anime_mascots::Mascot;
use chrono::{DateTime, NaiveDate, Timelike, Utc};
use sqlx::{PgConnection, PgPool};
/// `site` — публичный адрес сайта для ссылок на тайтлы; без него дайджест выходит без ссылок.
pub async fn run(db: PgPool, llm: Llm, channel: Option<i64>, site: Option<String>) {
    let kit = Kit::new(site.clone());
    let place = (channel, site.as_deref());
    channel_runtime::run(db, llm, kit, place, "channel_digest", check, prepare).await
}

async fn check(
    db: &PgPool,
    (channel, site): (Option<i64>, Option<&str>),
    now: DateTime<Utc>,
) -> anyhow::Result<DateTime<Utc>> {
    refresh(db, channel, now, site).await
}

async fn prepare(db: &PgPool, llm: &Llm, kit: &Kit) -> anyhow::Result<bool> {
    prepare_one(db, llm, kit.bin, kit.site.as_deref()).await
}

pub(super) async fn ready(
    db: &mut PgConnection,
    id: i64,
    revision: i64,
) -> Result<(), sqlx::Error> {
    events::emit(
        db,
        "digest.ready",
        None,
        serde_json::json!({"id":id,"revision":revision}),
    )
    .await?;
    Ok(())
}

/// Проверяем расписание до обращения бота. Для правок сохраняем подпись и JPEG. Возвращает, когда проверить снова.
pub async fn refresh(
    db: &PgPool,
    channel: Option<i64>,
    now: DateTime<Utc>,
    site: Option<&str>,
) -> anyhow::Result<DateTime<Utc>> {
    let app = bots::hub_app(db).await?;
    let site = Site::new(site, app.as_deref(), RUBRIC);
    let local = now + chrono::Duration::hours(3);
    let day = local.date_naive();
    let minute = local.hour() * 60 + local.minute();
    let mut tx = db.begin().await?;
    recovery::overdue(&mut tx).await?;
    recovery::expire(&mut tx, now).await?;
    let (enabled, publish_minute, paused): (bool, i16, bool) = sqlx::query_as(
        "select enabled,publish_minute,coalesce(paused_until>=$1,false) from hub.digest_settings for update",
    )
    .bind(day)
        .fetch_one(&mut *tx)
        .await?;
    // Если бот пропустил событие, повторяем сигнал без повторной сборки.
    for (id,revision) in sqlx::query_as::<_,(i64,i64)>("update hub.channel_digest set checked_at=now()
        where channel is null and state='ready' and coalesce(retry_at,checked_at+interval '5 minutes')<=now() returning id,revision")
        .fetch_all(&mut *tx).await? {
        ready(&mut tx,id,revision).await?;
    }
    let window = Window::at(publish_minute);
    let minute = i32::try_from(minute)?;
    let open = enabled && minute >= window.preview;
    if let Some(channel) = channel {
        #[derive(sqlx::FromRow)]
        struct Daily {
            state: String,
            forced: bool,
            #[sqlx(flatten)]
            post: Published,
        }
        let row=sqlx::query_as::<_,Daily>("select id,day,state,revision,forced,author,markdown,remark,reaction from hub.channel_digest where day=$1 and channel=$2 for update")
            .bind(day).bind(channel).fetch_optional(&mut *tx).await?;
        if let Some(d) = row {
            let (id, revision) = (d.post.id, d.post.revision);
            match d.state.as_str() {
                _ if !open && !d.forced => {}
                "published" if open => {
                    d.post.reschedule(&mut tx, site).await?;
                }
                "pin" | "unpin" | "edit_ready" => ready(&mut tx, id, revision).await?,
                "approved" if d.forced || window.publishing(minute) => {
                    ready(&mut tx, id, revision).await?
                }
                "ready" if minute < window.close => ready(&mut tx, id, revision).await?,
                _ => {}
            }
        } else if open && !paused && minute < window.close {
            let rows = schedule(&mut tx, day).await?;
            if !rows.is_empty() {
                sqlx::query("insert into hub.channel_digest(day,channel,state,author,caption,draft_rows,previous_id)
                     values($1,$2,'queued',$3,'',$4,
                        (select message_id from hub.channel_digest where channel=$2 and day<$1
                         and message_id is not null and state<>'rejected' order by day desc limit 1))
                     on conflict do nothing")
                    .bind(day).bind(channel).bind(Mascot::of_day(day).name()).bind(sqlx::types::Json(rows)).execute(&mut *tx).await?;
            }
        }
    }
    let next = alarm::next(&mut tx, channel, now, enabled.then_some(&window)).await?;
    tx.commit().await?;
    Ok(next)
}

async fn cover(bin: &str, by: &str, day: NaiveDate, pose: &str) -> anyhow::Result<Vec<u8>> {
    let date = day.format("%d.%m.%Y").to_string();
    channel_runtime::cover(bin, &[by, &date, pose], &[]).await
}

/// Версия захвата защищает результат от опоздавшего исполнителя. Во время генерации
/// нет ни открытой транзакции, ни занятого соединения с БД.
pub async fn prepare_one(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<&str>,
) -> anyhow::Result<bool> {
    #[derive(sqlx::FromRow)]
    struct Job {
        id: i64,
        revision: i64,
        day: NaiveDate,
        author: String,
        draft_rows: Option<sqlx::types::Json<Vec<super::Episode>>>,
        /// Реплика поста, который уже стоит в канале.
        published: Option<String>,
        /// Реакция под ним.
        kept: Option<sqlx::types::Json<Reaction>>,
    }
    let Some(Job {
        id,
        revision,
        day,
        author: by,
        draft_rows,
        published,
        kept,
    }) = sqlx::query_as::<_, Job>(
        "update hub.channel_digest set state='preparing',started_at=now(),revision=revision+1
         where id=(select id from hub.channel_digest where (state='queued' and (retry_at is null or retry_at<=now()))
            or (state='preparing' and started_at<now()-interval '6 minutes')
            order by channel nulls last,id limit 1 for update skip locked)
         returning id,revision,day,author,draft_rows,case when message_id is not null then remark end as published,
            case when message_id is not null then reaction end as kept",
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(false);
    };
    let rows = match draft_rows {
        Some(rows) => rows.0,
        None => schedule(&mut *db.acquire().await?, day).await?,
    };
    let author = Mascot::from_name(&by).ok_or_else(|| anyhow::anyhow!("unknown author"))?;
    let pose = channel_pose::pick(db, author, Issue::Digest(id)).await?;
    sqlx::query("update hub.channel_digest set pose=$2 where id=$1")
        .bind(id)
        .bind(pose)
        .execute(db)
        .await?;
    let echo = channel_memory::echo(
        db,
        author,
        day,
        crate::services::editorial::EditorialChannel::Anime,
    )
    .await?;
    let model = editorial::model(db, llm).await?;
    let speak = async {
        match &model {
            Some(model) => editorial::personalize(db, model, day, &by, &rows, echo.as_ref()).await,
            None => Ok(None),
        }
    };
    let (jpeg, remark) = tokio::join!(cover(bin, &by, day, pose), speak);
    let jpeg = match jpeg {
        Ok(bytes) => bytes,
        Err(err) => {
            tracing::error!(id,error=%err,"digest cover failed");
            let mut tx = db.begin().await?;
            recovery::unprepared(&mut tx, id, revision).await?;
            tx.commit().await?;
            return Ok(true);
        }
    };
    // модель не ответила — у вышедшего поста остаётся прежняя реплика
    let fresh = remark?;
    let written = fresh.is_some();
    let remark = fresh.or(published);
    // ответом коллеге выпуск считаем, только если автор его назвал
    let echo = echo.filter(|e| remark.as_deref().is_some_and(|t| e.author.mentioned(t)));
    // реакция идёт к новой реплике; без неё у вышедшего поста остаётся прежняя
    let mut reaction = kept.map(|r| r.0);
    let mut verdict = None;
    if let Some((llm, model)) = model.as_ref().filter(|_| written) {
        let text = render(day, &by, &rows, remark.as_deref(), None, None).plain;
        let post = channel_reaction::Post {
            author,
            topic: "Утренний дайджест",
            text: &text,
            echo: echo.as_ref(),
            about: None,
            turn: id,
        };
        let response = channel_reaction::react(db, llm, model, post).await?;
        // под новой репликой прежняя реакция смотрелась бы чужой
        reaction = response.reaction;
        verdict = response.verdict;
    }
    let app = bots::hub_app(db).await?;
    let edition = render(
        day,
        &by,
        &rows,
        remark.as_deref(),
        reaction.as_ref(),
        Site::new(site, app.as_deref(), RUBRIC),
    );
    let mut tx = db.begin().await?;
    if sqlx::query(
        "update hub.channel_digest set state=case when message_id is not null then 'edit_ready' when forced then 'approved' else 'ready' end,finished_at=now(),checked_at=now(),
        caption=$3,markdown=$4,remark=$5,cover=$6,echo=case when message_id is null then $7 else coalesce($7,echo) end,reaction=$8,reaction_verdict=$9,draft_rows=null,attempts=0,retry_at=null
        where id=$1 and revision=$2 and state='preparing'",
    )
    .bind(id)
    .bind(revision)
    .bind(edition.plain)
    .bind(edition.markdown)
    .bind(remark)
    .bind(jpeg)
    .bind(echo.map(sqlx::types::Json))
    .bind(reaction.map(sqlx::types::Json))
    .bind(verdict.map(sqlx::types::Json))
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1
    {
        ready(&mut tx, id, revision).await?;
    }
    tx.commit().await?;
    Ok(true)
}
