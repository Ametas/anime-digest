//! NOTIFY ускоряет запуск. Источник истины — очередь в Postgres, в том числе после рестарта.
use super::{editorial, events, render, schedule};
use crate::services::llm::Llm;
use anime_mascots::Mascot;
use chrono::{DateTime, NaiveDate, Timelike, Utc};
use sqlx::{PgConnection, PgPool, postgres::PgListener};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::{sleep, timeout};

pub async fn run(db: PgPool, llm: Llm, channel: Option<i64>) {
    let signal = Notify::new();
    let producer = async {
        loop {
            if let Err(err) = listen(&db, &signal, channel).await {
                tracing::error!(error=%err,"digest listener interrupted");
                sleep(Duration::from_secs(5)).await;
            }
        }
    };
    // Долгая генерация не должна задерживать одобрения и обновления закрепа.
    let consumer = async {
        loop {
            signal.notified().await;
            loop {
                match prepare_one(&db, &llm, "digest-cover").await {
                    Ok(false) => break,
                    Ok(true) => {}
                    Err(err) => {
                        tracing::error!(error=%err,"digest preparation interrupted");
                        sleep(Duration::from_secs(5)).await;
                    }
                }
            }
        }
    };
    tokio::join!(producer, consumer);
}

async fn listen(db: &PgPool, signal: &Notify, channel: Option<i64>) -> anyhow::Result<()> {
    let mut listener = PgListener::connect_with(db).await?;
    listener.listen("channel_digest").await?;
    loop {
        refresh(db, channel, Utc::now()).await?;
        signal.notify_one();
        // При потере соединения повторно проверяем очередь после подписки.
        if timeout(Duration::from_secs(300), listener.try_recv())
            .await
            .is_ok_and(|r| !matches!(r, Ok(Some(_))))
        {
            anyhow::bail!("digest listener disconnected");
        }
    }
}

async fn ready(db: &mut PgConnection, id: i64, revision: i64) -> anyhow::Result<()> {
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
    let enabled: bool = sqlx::query_scalar("select enabled from hub.digest_settings for update")
        .fetch_one(&mut *tx)
        .await?;
    // Если бот пропустил событие, повторяем сигнал без повторной сборки.
    for (id,revision) in sqlx::query_as::<_,(i64,i64)>("update hub.channel_digest set checked_at=now()
        where channel is null and state='ready' and checked_at<=now()-interval '5 minutes' returning id,revision")
        .fetch_all(&mut *tx).await? {
        ready(&mut tx,id,revision).await?;
    }
    if let Some(channel) = channel.filter(|_| enabled && minute >= 520) {
        #[derive(sqlx::FromRow)]
        struct Daily {
            id: i64,
            state: String,
            revision: i64,
            author: String,
            markdown: Option<String>,
            remark: Option<String>,
        }
        let row=sqlx::query_as::<_,Daily>("select id,state,revision,author,markdown,remark from hub.channel_digest where day=$1 and channel=$2 for update")
            .bind(day).bind(channel).fetch_optional(&mut *tx).await?;
        if let Some(d) = row {
            match d.state.as_str() {
                "published" if d.markdown.is_some() => {
                    let rows = schedule(&mut tx, day).await?;
                    let edition = render(day, &d.author, &rows, d.remark.as_deref());
                    if !rows.is_empty() && Some(&edition.markdown) != d.markdown.as_ref() {
                        sqlx::query("update hub.channel_digest set state='edit_ready',caption=$2,markdown=$3,revision=revision+1 where id=$1")
                            .bind(d.id).bind(edition.plain).bind(edition.markdown).execute(&mut *tx).await?;
                        ready(&mut tx, d.id, d.revision + 1).await?;
                    }
                }
                "pin" | "unpin" | "edit_ready" => ready(&mut tx, d.id, d.revision).await?,
                "approved" if (540..600).contains(&minute) => {
                    ready(&mut tx, d.id, d.revision).await?
                }
                "ready" if minute < 600 => ready(&mut tx, d.id, d.revision).await?,
                _ => {}
            }
        } else if minute < 600 {
            let rows = schedule(&mut tx, day).await?;
            if !rows.is_empty() {
                sqlx::query("insert into hub.channel_digest(day,channel,state,author,caption,draft_rows,previous_id)
                     values($1,$2,'queued',$3,'',$4,
                        (select message_id from hub.channel_digest where channel=$2 and day<$1
                         and message_id is not null order by day desc limit 1))
                     on conflict do nothing")
                    .bind(day).bind(channel).bind(Mascot::of_day(day).name()).bind(sqlx::types::Json(rows)).execute(&mut *tx).await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

async fn cover(bin: &str, by: &str, day: NaiveDate) -> anyhow::Result<Vec<u8>> {
    let result = timeout(
        Duration::from_secs(10),
        tokio::process::Command::new(bin)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .arg(by)
            .arg(day.format("%d.%m.%Y").to_string())
            .kill_on_drop(true)
            .output(),
    )
    .await??;
    anyhow::ensure!(
        result.status.success() && result.stdout.starts_with(&[0xff, 0xd8]),
        "invalid digest cover"
    );
    Ok(result.stdout)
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
         where id=(select id from hub.channel_digest where state='queued'
            or (state='preparing' and started_at<now()-interval '2 minutes')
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
    let (jpeg, remark) = tokio::join!(
        cover(bin, &by, day),
        editorial::personalize(db, llm, id, day, &by, &rows)
    );
    let jpeg = match jpeg {
        Ok(bytes) => bytes,
        Err(err) => {
            tracing::error!(id,error=%err,"digest cover failed");
            sqlx::query("update hub.channel_digest set state='failed',finished_at=now(),draft_rows=null where id=$1 and revision=$2")
                .bind(id).bind(revision).execute(db).await?;
            return Ok(true);
        }
    };
    let remark = remark?;
    let edition = render(day, &by, &rows, remark.as_deref());
    let mut tx = db.begin().await?;
    if sqlx::query(
        "update hub.channel_digest set state='ready',finished_at=now(),checked_at=now(),
        caption=$3,markdown=$4,remark=$5,cover=$6,draft_rows=null
        where id=$1 and revision=$2 and state='preparing'",
    )
    .bind(id)
    .bind(revision)
    .bind(edition.plain)
    .bind(edition.markdown)
    .bind(remark)
    .bind(jpeg)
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
