//! Фоновый воркер. Пока пустой цикл с логом.
//!
//! Живость подтверждается файлом-heartbeat: `worker healthcheck` проверяет, что он свежий.

use std::{path::Path, time::Duration};

use anyhow::{Result, ensure};

const HEARTBEAT: &str = "/tmp/worker.alive";
const TICK: Duration = Duration::from_secs(10);

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        return healthcheck(Path::new(HEARTBEAT));
    }

    anime_api::init_tracing();
    tracing::info!("worker started");

    let shutdown = anime_api::shutdown_signal();
    tokio::pin!(shutdown);
    let mut ticker = tokio::time::interval(TICK);
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                tracing::info!("worker tick");
                std::fs::write(HEARTBEAT, b"ok")?;
            }
            _ = &mut shutdown => break,
        }
    }
    tracing::info!("worker stopped");
    Ok(())
}

fn healthcheck(path: &Path) -> Result<()> {
    let age = std::fs::metadata(path)?
        .modified()?
        .elapsed()
        .unwrap_or_default();
    ensure!(age < TICK * 3, "heartbeat is stale: {age:?}");
    Ok(())
}
