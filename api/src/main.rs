use anime_api::{MIGRATOR, boot, config::Config, routes};
use anyhow::{Context, Result};

#[tokio::main]
async fn main() -> Result<()> {
    // `api healthcheck` — для HEALTHCHECK в Docker: в образе нет curl. Проверяет готовность (БД и Redis).
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        return boot::healthcheck();
    }

    anime_api::init_tracing();
    let config = Config::from_env()?;

    let db = anime_api::db::connect(&config.database_url, 10).await?;
    MIGRATOR.run(&db).await.context("run migrations")?;
    tracing::info!("migrations applied");

    let state = boot::state(config, db).await?;
    let (db, providers, llm) = (state.db.clone(), state.providers.clone(), state.llm.clone());
    // Переключатели из админки сильнее `.env`: при первом запуске переносим их из переменных.
    if anime_api::services::providers::switches::seed_from_env(&db, providers.config()).await? {
        tracing::info!(
            "provider and feature switches were seeded from .env; the variables can be removed now"
        );
        anime_api::services::providers::switches::apply(&db, providers.config()).await?;
    }
    // прогоны разметки, оборванные прошлым перезапуском, остались бы «идущими» навсегда
    anime_api::services::tags::runs::fail_stale(&db).await?;
    if let Err(err) = anime_api::services::opinions::runs::fail_stale(&db).await {
        tracing::error!(error = %err, "cannot close interrupted opinion runs");
    }
    match anime_api::services::recommend::ai_jobs::fail_interrupted(
        &db,
        &state.redis,
        &state.config.rate.prefix,
    )
    .await
    {
        Ok(0) => {}
        Ok(questions) => {
            tracing::info!(questions, "returned turns of interrupted mascot questions")
        }
        Err(err) => tracing::error!(error = %err, "cannot return turns of interrupted questions"),
    }
    // пакетные прогоны разметки живут у поставщика: продолжаем ждать их результатов
    let resumed = match anime_api::services::llm::registry::load(&db, &llm).await {
        Ok(active) => anime_api::services::tags::batch::resume(&db, &active).await?,
        Err(err) => {
            tracing::error!(error=%err,"LLM connections unavailable, batch resume skipped");
            0
        }
    };
    if resumed > 0 {
        tracing::info!(runs = resumed, "resumed tag batch runs");
    }
    boot::refresh_switches(&state);
    {
        let db = state.db.clone();
        tokio::spawn(async move {
            match anime_api::services::diary::achievements::portraits::install(&db).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(portraits = n, "mascot portraits installed"),
                Err(err) => tracing::warn!(error = %err, "cannot install mascot portraits"),
            }
        });
    }
    tracing::info!(port = state.config.port, billing_mode = ?state.config.billing.mode, "api listening");

    boot::serve(state.config.port, routes::router(state)).await?;
    tracing::info!("api stopped");
    Ok(())
}
