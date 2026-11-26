use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

use anime_api::{MIGRATOR, config::Config, routes, state::AppState};
use anyhow::{Context, Result};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<()> {
    // `api healthcheck` — для HEALTHCHECK в Docker: в образе нет curl.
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

    let state = AppState {
        db,
        redis,
        service_tokens: config.service_tokens.clone(),
        events_stream: config.events_stream.clone(),
    };
    let listener = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], config.port))).await?;
    tracing::info!(port = config.port, shikimori = %config.shikimori_base_url, "api listening");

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
    stream.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    anyhow::ensure!(
        response.starts_with("HTTP/1.1 200"),
        "unhealthy: {}",
        response.lines().next().unwrap_or("")
    );
    Ok(())
}
