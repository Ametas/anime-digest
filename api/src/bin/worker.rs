//! Фоновый воркер: публикация outbox в Redis Streams, истечение подписок, очистка, каркас удаления аккаунтов.
//!
//! Живость подтверждается файлом-heartbeat: `worker healthcheck` проверяет, что он свежий.

use std::{path::Path, time::Duration};

use anime_api::jobs::{self, HEARTBEAT, WorkerConfig};
use anyhow::{Context, Result};
use sqlx::postgres::PgPoolOptions;
use tokio::sync::watch;

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        return jobs::heartbeat_is_fresh(Path::new(HEARTBEAT), Duration::from_secs(30));
    }

    anime_api::init_tracing();
    let config = WorkerConfig::from_env()?;
    let db = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&config.database_url)
        .await
        .context("connect to postgres")?;
    let redis_client = redis::Client::open(config.redis_url.as_str()).context("parse REDIS_URL")?;
    let redis = redis::aio::ConnectionManager::new(redis_client)
        .await
        .context("connect to redis")?;
    tracing::info!(
        stream_prefix = %config.stream_prefix,
        deletion_enabled = config.account_deletion_enabled,
        "worker started"
    );

    let (stop_tx, stop_rx) = watch::channel(false);
    tokio::spawn(async move {
        anime_api::shutdown_signal().await;
        let _ = stop_tx.send(true);
    });
    jobs::run(config, db, redis, stop_rx).await?;
    tracing::info!("worker stopped");
    Ok(())
}
