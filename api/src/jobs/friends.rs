//! Друзья (воркер): истечение неотвеченных рекомендаций и рассылка уведомлений; правила рассылки — `services::friends::notices`.

use anyhow::Result;
use sqlx::PgPool;

use crate::services::friends::{notices, shares};

/// Один прогон: истечение рекомендаций, затем рассылка уведомлений. Возвращает число обработанных строк.
pub async fn run(db: &PgPool, batch: i64) -> Result<usize> {
    let expired = shares::expire_due(db).await? as usize;
    let sent = notices::emit_due(db, batch).await?;
    Ok(expired + sent)
}
