//! Очистка опубликованных записей outbox старше срока хранения (по индексу `outbox_published_at_idx`).

use anyhow::Result;
use sqlx::PgPool;

const BATCH: i64 = 1000;
const MAX_BATCHES: usize = 20;

pub async fn cleanup_published(db: &PgPool, retention_days: i32) -> Result<usize> {
    let mut total = 0usize;
    for _ in 0..MAX_BATCHES {
        let deleted = sqlx::query(
            "delete from hub.outbox where id in (
                 select id from hub.outbox
                 where published_at is not null and published_at < now() - make_interval(days => $1)
                 order by published_at limit $2 for update skip locked)",
        )
        .bind(retention_days)
        .bind(BATCH)
        .execute(db)
        .await?
        .rows_affected() as usize;
        total += deleted;
        if (deleted as i64) < BATCH {
            break;
        }
    }
    Ok(total)
}
