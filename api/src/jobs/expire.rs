//! Истечение подписок: `active` → `expired` по окончании срока и событие `subscription.expired`.
//!
//! У автопродляемых подписок запас `billing.renewal_grace()` (1 час): платёж продления может прийти позже `ends_at`,
//! и подписку нельзя обрубить за секунды до него. Та же функция используется в `v_user_plan`, поэтому доступ и статус согласованы.
//! Один SQL-оператор с `SKIP LOCKED`: изменение статуса и запись события атомарны, параллельные воркеры не пересекаются,
//! платёж, который прямо сейчас продлевает подписку (держит её строку), пропускается.

use anyhow::Result;
use sqlx::PgPool;

const BATCH: i64 = 500;

pub async fn expire_due(db: &PgPool) -> Result<usize> {
    let mut total = 0;
    loop {
        let events: Vec<uuid::Uuid> = sqlx::query_scalar(
            "with due as (
                 select id from billing.subscriptions
                 where status = 'active' and ends_at is not null
                   and ends_at + (case when auto_renew then billing.renewal_grace() else interval '0' end) <= now()
                 order by ends_at limit $1
                 for update skip locked
             ), expired as (
                 update billing.subscriptions s set status = 'expired'
                 from due where s.id = due.id
                 returning s.id, s.user_id, s.plan_code, s.source, s.ends_at, s.auto_renew
             )
             select hub.emit_event('subscription.expired', user_id,
                    jsonb_build_object('subscription_id', id, 'plan', plan_code, 'source', source,
                                       'ended_at', ends_at, 'auto_renew', auto_renew))
             from expired",
        )
        .bind(BATCH)
        .fetch_all(db)
        .await?;
        total += events.len();
        if (events.len() as i64) < BATCH {
            return Ok(total);
        }
    }
}
