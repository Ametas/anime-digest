use super::*;
use chrono::Timelike;
use sqlx::{postgres::PgListener, types::Json};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::AsyncWriteExt,
    time::{sleep, timeout},
};

pub async fn run(db: PgPool, llm: Llm, channel: Option<i64>) {
    loop {
        if let Err(e) = listen(&db, &llm, channel).await {
            tracing::error!(error=%e,"editorial preparation interrupted");
            sleep(Duration::from_secs(10)).await;
        }
    }
}

async fn listen(db: &PgPool, llm: &Llm, channel: Option<i64>) -> anyhow::Result<()> {
    let mut listener = PgListener::connect_with(db).await?;
    listener.listen("editorial_queue").await?;
    loop {
        refresh(db, channel, Utc::now()).await?;
        while prepare_one(db, llm, "digest-cover").await? {}
        if let Ok(result) = timeout(Duration::from_secs(300), listener.try_recv()).await {
            anyhow::ensure!(result?.is_some(), "editorial listener disconnected");
        }
    }
}

pub async fn refresh(db: &PgPool, channel: Option<i64>, now: DateTime<Utc>) -> anyhow::Result<()> {
    let local = now + chrono::Duration::hours(3);
    let day = local.date_naive();
    let mut tx = db.begin().await?;
    sqlx::query("update hub.editorial_versions set state='uncertain',cover=null
        where state in ('reviewing','publishing','testing') and started_at<$1::timestamptz-interval '5 minutes'")
        .bind(now).execute(&mut *tx).await?;
    sqlx::query(
        "update hub.editorial_versions v set state='expired',cover=null from hub.editorial_posts p
        where v.id=p.id and p.channel is not null and p.day<$1
        and v.state in ('queued','preparing','ready','waiting','approved','publish_ready')",
    )
    .bind(day)
    .execute(&mut *tx)
    .await?;
    if let Some(ch) = channel {
        if local.hour() >= 16 {
            let due=sqlx::query_as::<_,(i64,i32)>("update hub.editorial_versions v set state='publish_ready'
                from hub.editorial_posts p where p.id=v.id and p.day=$1 and p.channel=$2 and v.state='approved'
                returning v.id,v.revision").bind(day).bind(ch).fetch_all(&mut *tx).await?;
            for (id, rev) in due {
                delivery::ready(&mut tx, id, rev).await?;
            }
        }
        if (13..16).contains(&local.hour()) {
            let settings=sqlx::query_as::<_,EditorialSettings>("update hub.editorial_rubrics set checked_at=$1
                where code='binge' and mode='moderated' and (checked_at is null or checked_at<=$1::timestamptz-interval '15 minutes')
                and not exists(select from hub.editorial_posts where rubric='binge' and day=$2 and channel is not null)
                returning mode,model,author,prompt").bind(now).bind(day).fetch_optional(&mut *tx).await?;
            if let Some(s) = settings {
                enqueue(&mut tx, day, Some(ch), &s).await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

#[derive(FromRow)]
pub(super) struct Job {
    id: i64,
    revision: i32,
    started_at: DateTime<Utc>,
    author: String,
    pub facts: Json<Vec<binge::Title>>,
    pub note: String,
    pub previous: Option<String>,
    pub model: Option<String>,
    pub prompt: String,
}

pub async fn prepare_one(db: &PgPool, llm: &Llm, bin: &str) -> anyhow::Result<bool> {
    let Some(job)=sqlx::query_as::<_,Job>("update hub.editorial_versions v set state='preparing',started_at=now()
        from hub.editorial_posts p where v.id=p.id and (v.id,v.revision)=
        (select id,revision from hub.editorial_versions where state='queued'
        or (state='preparing' and started_at<now()-interval '2 minutes')
        order by created_at,id limit 1 for update skip locked)
        returning v.id,v.revision,v.started_at,v.author,p.facts,v.note,v.model,v.prompt,
        (select old.caption from hub.editorial_versions old where old.id=v.id and old.revision=v.revision-1) as previous")
        .fetch_optional(db).await? else{return Ok(false)};
    let author = Mascot::from_name(&job.author).ok_or_else(|| anyhow::anyhow!("unknown author"))?;
    let (cover, remark) = tokio::join!(cover(bin, &job), binge::remark(db, llm, &job, author));
    let (plain, rich) = binge::render(author, &job.facts, remark.as_deref(), job.revision);
    let bytes = cover
        .map_err(|err| tracing::error!(id=job.id,error=%err,"editorial cover failed"))
        .ok();
    let mut tx = db.begin().await?;
    let updated=sqlx::query("update hub.editorial_versions set state=case when $4::bytea is null then 'failed' else 'ready' end,
        cover=$4,caption=$5,markdown=$6,generated=$7 where id=$1 and revision=$2 and started_at=$3 and state='preparing'")
        .bind(job.id).bind(job.revision).bind(job.started_at).bind(&bytes).bind(plain).bind(rich).bind(remark.is_some()).execute(&mut *tx).await?;
    if updated.rows_affected() == 1 && bytes.is_some() {
        delivery::ready(&mut tx, job.id, job.revision).await?;
    }
    tx.commit().await?;
    Ok(true)
}

// Только известные CDN постеров, без переходов на другие адреса и без ключей API.
async fn poster(src: Option<&str>) -> Option<Vec<u8>> {
    let url = reqwest::Url::parse(src?).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !matches!(
            url.host_str()?,
            "shikimori.one"
                | "shikimori.io"
                | "desu.shikimori.one"
                | "desu.shikimori.io"
                | "s4.anilist.co"
                | "anilibria.top"
        )
    {
        return None;
    }
    let mut response = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(6))
        .build()
        .ok()?
        .get(url)
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if data.len() + chunk.len() > 5 * 1024 * 1024 {
            return None;
        }
        data.extend_from_slice(&chunk);
    }
    Some(data)
}

async fn cover(bin: &str, job: &Job) -> anyhow::Result<Vec<u8>> {
    let first = &job.facts[0];
    let title = if job.facts.len() > 1 {
        format!("Сезонов — {}", job.facts.len())
    } else {
        first.name.clone()
    };
    let data = poster(first.poster.as_deref()).await.unwrap_or_default();
    timeout(Duration::from_secs(10), async {
        let mut child = tokio::process::Command::new(bin)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .args(["--binge", &job.author, &title])
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(&data).await?;
        }
        let result = child.wait_with_output().await?;
        anyhow::ensure!(
            result.status.success() && result.stdout.starts_with(&[0xff, 0xd8]),
            "invalid editorial JPEG"
        );
        Ok(result.stdout)
    })
    .await?
}
