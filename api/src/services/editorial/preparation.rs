use super::*;
use chrono::Timelike;
pub async fn run(db: PgPool, llm: Llm, channel: Option<i64>) {
    crate::services::channel_runtime::run(db, llm, channel, "editorial_queue", refresh, prepare_one)
        .await
}

pub async fn refresh(db: &PgPool, channel: Option<i64>, now: DateTime<Utc>) -> anyhow::Result<()> {
    let local = now + chrono::Duration::hours(3);
    let day = local.date_naive();
    let mut tx = db.begin().await?;
    sqlx::query(
        "update hub.editorial_versions set state='uncertain',cover=null
        where state in ('reviewing','publishing','testing') and started_at<$1::timestamptz-interval '5 minutes'",
    )
    .bind(now)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "update hub.editorial_versions v set state='expired',cover=null from hub.editorial_posts p
        where v.id=p.id and p.channel is not null and p.day<$1
        and v.state in ('queued','preparing','ready','waiting','approved','publish_ready')",
    )
    .bind(day)
    .execute(&mut *tx)
    .await?;
    if let Some(ch) = channel {
        for &rubric in EditorialRubric::ALL {
            let (start, end) = rubric.hours();
            if local.hour() >= end {
                let due = sqlx::query_as::<_, (i64, i32)>(
                    "update hub.editorial_versions v set state='publish_ready'
                    from hub.editorial_posts p where p.id=v.id and p.day=$1 and p.channel=$2 and p.rubric=$3 and v.state='approved'
                    returning v.id,v.revision",
                )
                .bind(day)
                .bind(ch)
                .bind(rubric)
                .fetch_all(&mut *tx)
                .await?;
                for (id, rev) in due {
                    delivery::ready(&mut tx, id, rev).await?;
                }
            }
            if (start..end).contains(&local.hour()) {
                let settings = sqlx::query_as::<_, EditorialSettings>(
                    "update hub.editorial_rubrics set checked_at=$1
                    where code=$3 and mode='moderated'
                    and (checked_at is null or checked_at<=$1::timestamptz-interval '15 minutes')
                    and not exists(select from hub.editorial_posts where rubric=$3 and day=$2 and channel is not null)
                    returning mode,model,author,prompt",
                )
                .bind(now)
                .bind(day)
                .bind(rubric)
                .fetch_optional(&mut *tx)
                .await?;
                if let Some(s) = settings {
                    enqueue(&mut tx, rubric, day, Target::Live(ch), &s).await?;
                }
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

#[derive(FromRow)]
pub(super) struct Job {
    id: i64,
    pub revision: i32,
    rubric: EditorialRubric,
    started_at: DateTime<Utc>,
    pub author: String,
    pub facts: serde_json::Value,
    pub note: String,
    pub previous: Option<String>,
    pub model: Option<String>,
    pub prompt: String,
}

#[derive(Default)]
pub(super) struct Edition {
    pub cover: Option<Vec<u8>>,
    pub plain: String,
    pub rich: String,
    pub generated: bool,
}

pub async fn prepare_one(db: &PgPool, llm: &Llm, bin: &str) -> anyhow::Result<bool> {
    let codes = EditorialRubric::codes();
    let selected = sqlx::query_as::<_, Job>(
        "update hub.editorial_versions v set state='preparing',started_at=now()
        from hub.editorial_posts p where v.id=p.id and (v.id,v.revision)=
        (select q.id,q.revision from hub.editorial_versions q join hub.editorial_posts post using(id) where post.rubric=any($1)
        and (state='queued'
        or (state='preparing' and started_at<now()-interval '2 minutes'))
        order by created_at,q.id limit 1 for update of q skip locked)
        returning v.id,v.revision,v.started_at,v.author,p.rubric,p.facts,v.note,v.model,v.prompt,
        (select old.caption from hub.editorial_versions old where old.id=v.id and old.revision=v.revision-1) as previous",
    )
    .bind(codes)
    .fetch_optional(db)
    .await?;
    let Some(job) = selected else {
        return Ok(false);
    };
    let edition = job
        .rubric
        .prepare(db, llm, bin, &job)
        .await
        .unwrap_or_else(|err| {
            tracing::error!(id=job.id,error=%err,"editorial preparation failed");
            Edition::default()
        });
    let mut tx = db.begin().await?;
    let updated = sqlx::query(
        "update hub.editorial_versions set state=case when $4::bytea is null then 'failed' else 'ready' end,
        cover=$4,caption=$5,markdown=$6,generated=$7
        where id=$1 and revision=$2 and started_at=$3 and state='preparing'",
    )
    .bind(job.id)
    .bind(job.revision)
    .bind(job.started_at)
    .bind(&edition.cover)
    .bind(edition.plain)
    .bind(edition.rich)
    .bind(edition.generated)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 1 && edition.cover.is_some() {
        delivery::ready(&mut tx, job.id, job.revision).await?;
    }
    tx.commit().await?;
    Ok(true)
}
