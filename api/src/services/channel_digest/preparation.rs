//! NOTIFY ускоряет запуск. Источник истины — очередь в Postgres, в том числе после рестарта.
use super::{editorial, events, recovery, render, schedule};
use crate::services::{
    channel_memory,
    channel_runtime::{self, Kit},
    llm::Llm,
};
use anime_mascots::Mascot;
use chrono::{DateTime, NaiveDate, Timelike, Utc};
use sqlx::{PgConnection, PgPool};
pub async fn run(db: PgPool, llm: Llm, channel: Option<i64>) {
    let kit = Kit::new(None);
    channel_runtime::run(db, llm, kit, channel, "channel_digest", refresh, prepare).await
}

async fn prepare(db: &PgPool, llm: &Llm, kit: &Kit) -> anyhow::Result<bool> {
    prepare_one(db, llm, kit.bin).await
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

/// Проверяем расписание до обращения бота. Для правок сохраняем подпись и JPEG.
pub async fn refresh(db: &PgPool, channel: Option<i64>, now: DateTime<Utc>) -> anyhow::Result<()> {
    let local = now + chrono::Duration::hours(3);
    let day = local.date_naive();
    let minute = local.hour() * 60 + local.minute();
    let mut tx = db.begin().await?;
    recovery::overdue(&mut tx).await?;
    recovery::expire(&mut tx, now).await?;
    let enabled: bool = sqlx::query_scalar("select enabled from hub.digest_settings for update")
        .fetch_one(&mut *tx)
        .await?;
    // Если бот пропустил событие, повторяем сигнал без повторной сборки.
    for (id,revision) in sqlx::query_as::<_,(i64,i64)>("update hub.channel_digest set checked_at=now()
        where channel is null and state='ready' and coalesce(retry_at,checked_at+interval '5 minutes')<=now() returning id,revision")
        .fetch_all(&mut *tx).await? {
        ready(&mut tx,id,revision).await?;
    }
    let open = enabled && minute >= 520;
    if let Some(channel) = channel {
        #[derive(sqlx::FromRow)]
        struct Daily {
            id: i64,
            state: String,
            revision: i64,
            forced: bool,
            author: String,
            markdown: Option<String>,
            remark: Option<String>,
        }
        let row=sqlx::query_as::<_,Daily>("select id,state,revision,forced,author,markdown,remark from hub.channel_digest where day=$1 and channel=$2 for update")
            .bind(day).bind(channel).fetch_optional(&mut *tx).await?;
        if let Some(d) = row {
            match d.state.as_str() {
                _ if !open && !d.forced => {}
                "published" if open && d.markdown.is_some() => {
                    let rows = schedule(&mut tx, day).await?;
                    let edition = render(day, &d.author, &rows, d.remark.as_deref());
                    if !rows.is_empty() && Some(&edition.markdown) != d.markdown.as_ref() {
                        sqlx::query("update hub.channel_digest set state='edit_ready',caption=$2,markdown=$3,revision=revision+1 where id=$1")
                            .bind(d.id).bind(edition.plain).bind(edition.markdown).execute(&mut *tx).await?;
                        ready(&mut tx, d.id, d.revision + 1).await?;
                    }
                }
                "pin" | "unpin" | "edit_ready" => ready(&mut tx, d.id, d.revision).await?,
                "approved" if d.forced || (540..600).contains(&minute) => {
                    ready(&mut tx, d.id, d.revision).await?
                }
                "ready" if minute < 600 => ready(&mut tx, d.id, d.revision).await?,
                _ => {}
            }
        } else if open && minute < 600 {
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
    tx.commit().await?;
    Ok(())
}

async fn cover(bin: &str, by: &str, day: NaiveDate) -> anyhow::Result<Vec<u8>> {
    channel_runtime::cover(bin, &[by, &day.format("%d.%m.%Y").to_string()], &[]).await
}

/// Версия захвата защищает результат от опоздавшего исполнителя. Во время генерации
/// нет ни открытой транзакции, ни занятого соединения с БД.
pub async fn prepare_one(db: &PgPool, llm: &Llm, bin: &str) -> anyhow::Result<bool> {
    #[derive(sqlx::FromRow)]
    struct Job {
        id: i64,
        revision: i64,
        day: NaiveDate,
        author: String,
        draft_rows: Option<sqlx::types::Json<Vec<super::Episode>>>,
    }
    let Some(Job {
        id,
        revision,
        day,
        author: by,
        draft_rows,
    }) = sqlx::query_as::<_, Job>(
        "update hub.channel_digest set state='preparing',started_at=now(),revision=revision+1
         where id=(select id from hub.channel_digest where (state='queued' and (retry_at is null or retry_at<=now()))
            or (state='preparing' and started_at<now()-interval '6 minutes')
            order by channel nulls last,id limit 1 for update skip locked)
         returning id,revision,day,author,draft_rows",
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
    let echo = channel_memory::echo(db, author, day).await?;
    let (jpeg, remark) = tokio::join!(
        cover(bin, &by, day),
        editorial::personalize(db, llm, id, day, &by, &rows, echo.as_ref())
    );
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
    let remark = remark?;
    // ответом коллеге выпуск считаем, только если автор его назвал
    let echo = echo.filter(|e| remark.as_deref().is_some_and(|t| e.author.mentioned(t)));
    let edition = render(day, &by, &rows, remark.as_deref());
    let mut tx = db.begin().await?;
    if sqlx::query(
        "update hub.channel_digest set state=case when forced then 'approved' else 'ready' end,finished_at=now(),checked_at=now(),
        caption=$3,markdown=$4,remark=$5,cover=$6,echo=$7,draft_rows=null,attempts=0,retry_at=null
        where id=$1 and revision=$2 and state='preparing'",
    )
    .bind(id)
    .bind(revision)
    .bind(edition.plain)
    .bind(edition.markdown)
    .bind(remark)
    .bind(jpeg)
    .bind(echo.map(sqlx::types::Json))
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
