use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::Arc,
    time::Duration,
};

use anime_api::{
    MIGRATOR, config::Config, http::rate_limit::RateLimiter, routes, services::providers::Registry,
    state::AppState,
};
use anyhow::{Context, Result};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<()> {
    // `api healthcheck` — для HEALTHCHECK в Docker: в образе нет curl. Проверяет готовность (БД и Redis).
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        return healthcheck();
    }

    anime_api::init_tracing();
    let config = Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&config.database_url)
        .await
        .context("connect to postgres")?;
    MIGRATOR.run(&db).await.context("run migrations")?;
    tracing::info!("migrations applied");

    let redis_client = redis::Client::open(config.redis_url.as_str()).context("parse REDIS_URL")?;
    let redis = redis::aio::ConnectionManager::new(redis_client)
        .await
        .context("connect to redis")?;

    let limiter = RateLimiter::new(redis.clone(), config.rate.prefix.clone());
    let providers = Registry::build(config.providers.clone(), redis.clone(), &config.rate.prefix)?;
    // Переключатели из админки сильнее `.env`; дальше API перечитывает их каждые несколько секунд (воркер делает то же).
    if anime_api::services::providers::switches::seed_from_env(&db, providers.config()).await? {
        tracing::info!(
            "provider and feature switches were seeded from .env; the variables can be removed now"
        );
    }
    anime_api::services::providers::switches::apply(&db, providers.config()).await?;
    tracing::info!(enabled = ?providers.config().enabled_codes(), "catalog providers");
    // прогоны разметки, оборванные прошлым перезапуском, остались бы «идущими» навсегда
    anime_api::services::tags::runs::fail_stale(&db).await?;
    let port = config.port;
    let llm = anime_api::services::llm::Llm::new(config.llm.clone())
        .with_meter(anime_api::services::llm::usage::meter(db.clone()));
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
    let site = config.web.site_url.clone();
    let wiki = anime_api::services::editorial::Wikipedia::new(site.as_deref(), None)?;
    tokio::spawn(anime_api::services::editorial::run(
        db.clone(),
        llm.clone(),
        anime_api::services::editorial::channels(&config),
        site.clone(),
        anime_api::services::editorial::Research::new(wiki, providers.clone()),
    ));
    tokio::spawn(anime_api::services::channel_digest::run(
        db.clone(),
        llm.clone(),
        config.digest_channel_id,
        site,
    ));
    let state = AppState {
        db,
        redis,
        config: Arc::new(config),
        limiter,
        providers,
        llm,
        public_cache: Default::default(),
        recommend_cache: Default::default(),
    };
    {
        let (db, providers) = (state.db.clone(), state.providers.clone());
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(
                anime_api::services::providers::switches::REFRESH_SECS,
            ));
            loop {
                tick.tick().await;
                if let Err(err) =
                    anime_api::services::providers::switches::apply(&db, providers.config()).await
                {
                    tracing::warn!(error = %err, "cannot refresh provider switches");
                }
            }
        });
    }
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
    let listener = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))).await?;
    tracing::info!(port, billing_mode = ?state.config.billing.mode, "api listening");

    axum::serve(listener, routes::router(state))
        .with_graceful_shutdown(anime_api::shutdown_signal())
        .await?;
    tracing::info!("api stopped");
    Ok(())
}

fn healthcheck() -> Result<()> {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(b"GET /ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    anyhow::ensure!(
        response.starts_with("HTTP/1.1 200"),
        "not ready: {}",
        response.lines().next().unwrap_or("")
    );
    Ok(())
}
