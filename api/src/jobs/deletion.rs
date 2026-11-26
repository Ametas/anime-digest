//! Каркас удаления аккаунтов (двухшаговый сценарий из `db/README.md`): сначала `users.status = 'deleted'` и `deleted_at`,
//! затем фоновая задача после периода ожидания делает `DELETE FROM hub.users`, а каскады убирают персональные данные.
//!
//! **Здесь ничего не удаляется.** Задача выключена флагом `ACCOUNT_DELETION_ENABLED` (по умолчанию `false`); даже включённая
//! только считает кандидатов и пишет это в лог. Само удаление, период ожидания и уведомления нужно решить и реализовать отдельно.

use anyhow::Result;
use sqlx::PgPool;

pub async fn run_once(db: &PgPool, enabled: bool, grace_days: i32) -> Result<usize> {
    if !enabled {
        return Ok(0);
    }
    let candidates: i64 = sqlx::query_scalar(
        "select count(*) from hub.users where status = 'deleted' and deleted_at < now() - make_interval(days => $1)",
    )
    .bind(grace_days)
    .fetch_one(db)
    .await?;
    tracing::warn!(
        job = "account_deletion",
        candidates,
        grace_days,
        "account deletion is a stub: nothing was deleted"
    );
    Ok(0)
}
