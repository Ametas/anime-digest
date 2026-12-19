//! Параметры синхронизации, общие для админки и всех воркеров.
use crate::{error::ApiError, services::events};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

#[derive(Debug, Deserialize, Serialize, FromRow, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct VibixSettings {
    pub enabled: bool,
    #[schema(minimum = 1, maximum = 100)]
    pub page_size: i32,
    #[schema(minimum = 30, maximum = 86400)]
    pub interval_secs: i32,
}

pub async fn settings(db: &PgPool) -> Result<VibixSettings, sqlx::Error> {
    sqlx::query_as("select enabled, page_size, interval_secs from catalog.vibix_settings")
        .fetch_one(db)
        .await
}

pub async fn save(
    db: &PgPool,
    actor: &str,
    body: VibixSettings,
) -> Result<VibixSettings, ApiError> {
    if !(1..=100).contains(&body.page_size) || !(30..=86400).contains(&body.interval_secs) {
        return Err(ApiError::invalid(
            "expected page_size 1..100 and interval_secs 30..86400",
        ));
    }
    let mut tx = db.begin().await?;
    let before: VibixSettings = sqlx::query_as(
        "select enabled, page_size, interval_secs from catalog.vibix_settings for update",
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("update catalog.vibix_settings set enabled=$1, page_size=$2, interval_secs=$3 where singleton")
        .bind(body.enabled).bind(body.page_size).bind(body.interval_secs).execute(&mut *tx).await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "catalog.vibix_settings",
        "provider",
        "vibix",
        Some(serde_json::json!(before)),
        Some(serde_json::json!(body)),
    )
    .await?;
    tx.commit().await?;
    Ok(body)
}
