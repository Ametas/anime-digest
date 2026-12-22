//! Один сигнал на пятиминутный интервал для всех реплик. Вне окна публикации
//! будим API только для обновлений текущего закрепа или восстановления очереди.
use chrono::Utc;
use sqlx::PgPool;
use std::time::Duration;
use tokio::sync::watch;

pub async fn tick(db: &PgPool) -> anyhow::Result<bool> {
    let mut tx = db.begin().await?;
    let due=sqlx::query(
        "with clock as (
            select date_bin('5 minutes',now(),timestamptz '2000-01-01 00:00Z') slot,
                   now() at time zone 'Europe/Moscow' msk,
                   extract(epoch from (now() at time zone 'Europe/Moscow')::time)/60 as minute
         )
         update hub.digest_settings s set last_tick=c.slot from clock c
         where (s.last_tick is null or s.last_tick<c.slot)
           and (exists(select 1 from hub.channel_digest where state in ('queued','preparing','ready') and channel is null)
                or (s.enabled and c.minute>=s.publish_minute-20
                    and (c.minute<s.publish_minute+60
                         or exists(select 1 from hub.channel_digest d
                                   where d.day=c.msk::date and d.state in ('published','edit_ready','pin','unpin')))))"
    ).execute(&mut *tx).await?.rows_affected()>0;
    if due {
        sqlx::query("select pg_notify('channel_digest','')")
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(due)
}

pub(super) async fn run(db: &PgPool, mut shutdown: watch::Receiver<bool>) {
    while !*shutdown.borrow() {
        if let Err(err) = tick(db).await {
            tracing::error!(job="digest",error=%err,"digest tick failed")
        }
        // Выравнивание по часам, независимо от времени старта и длительности запроса.
        let delay = 300_000 - Utc::now().timestamp_millis().rem_euclid(300_000);
        tokio::select! {
            _=tokio::time::sleep(Duration::from_millis(delay as u64))=>{},
            _=shutdown.changed()=>return,
        }
    }
}
