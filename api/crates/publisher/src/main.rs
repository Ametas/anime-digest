use anime_api::{boot, config::Config, routes::service_router};
use anime_publisher::{routes::routes, services};
use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        return boot::healthcheck();
    }

    anime_api::init_tracing();
    let config = Config::from_env_without_payments()?;
    let db = anime_api::db::connect(&config.database_url, 10).await?;
    boot::require_migrations(&db).await?;
    let state = boot::state(config, db).await?;
    boot::refresh_switches(&state);
    spawn_channel(&state)?;

    let port = state.config.port;
    tracing::info!(port, "publisher listening");
    boot::serve(port, service_router(state, routes())).await?;
    tracing::info!("publisher stopped");
    Ok(())
}

/// Фоновые очереди канала: рубрики редакции и утренний дайджест.
fn spawn_channel(state: &anime_api::state::AppState) -> Result<()> {
    let site = state.config.web.site_url.clone();
    let wiki = services::editorial::Wikipedia::new(site.as_deref(), None)?;
    tokio::spawn(services::editorial::run(
        state.db.clone(),
        state.llm.clone(),
        services::editorial::channels(&state.config),
        site.clone(),
        services::editorial::Research::new(wiki, state.providers.clone()),
    ));
    tokio::spawn(services::channel_digest::run(
        state.db.clone(),
        state.llm.clone(),
        state.config.digest_channel_id,
        site,
    ));
    Ok(())
}
