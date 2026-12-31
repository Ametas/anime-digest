//! Запуск сервиса на этой библиотеке: общее у `api` и `publisher`, чтобы поведение старта правилось в одном месте.
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result};
use axum::Router;
use sqlx::PgPool;
use tokio::net::TcpListener;

use crate::{
    config::Config,
    http::rate_limit::RateLimiter,
    services::{self, providers::Registry},
    state::AppState,
};

/// Redis, лимитер, источники с переключателями из админки и клиент моделей поверх готового пула Postgres.
pub async fn state(config: Config, db: PgPool) -> Result<AppState> {
    let redis_client = redis::Client::open(config.redis_url.as_str()).context("parse REDIS_URL")?;
    let redis = redis::aio::ConnectionManager::new(redis_client)
        .await
        .context("connect to redis")?;
    let limiter = RateLimiter::new(redis.clone(), config.rate.prefix.clone());
    let providers = Registry::build(config.providers.clone(), redis.clone(), &config.rate.prefix)?;
    services::providers::switches::apply(&db, providers.config()).await?;
    tracing::info!(enabled = ?providers.config().enabled_codes(), "catalog providers");
    let llm = services::llm::Llm::new(config.llm.clone())
        .with_meter(services::llm::usage::meter(db.clone()));
    Ok(AppState {
        db,
        redis,
        config: Arc::new(config),
        limiter,
        providers,
        llm,
        public_cache: Default::default(),
        recommend_cache: Default::default(),
    })
}

/// Переключатели источников из админки перечитываются на ходу.
pub fn refresh_switches(state: &AppState) {
    let (db, providers) = (state.db.clone(), state.providers.clone());
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(
            services::providers::switches::REFRESH_SECS,
        ));
        loop {
            tick.tick().await;
            if let Err(err) = services::providers::switches::apply(&db, providers.config()).await {
                tracing::warn!(error = %err, "cannot refresh provider switches");
            }
        }
    });
}

/// Слушает порт до сигнала остановки.
pub async fn serve(port: u16, router: Router) -> Result<()> {
    let listener = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))).await?;
    axum::serve(listener, router)
        .with_graceful_shutdown(crate::shutdown_signal())
        .await?;
    Ok(())
}

/// `<бинарник> healthcheck` — для HEALTHCHECK в Docker: в образе нет curl. Проверяет готовность (БД и Redis).
pub fn healthcheck() -> Result<()> {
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

/// Миграции накатывает только API. Остальные сервисы не стартуют на схеме старее своей: лучше понятный отказ, чем ошибки запросов.
pub async fn require_migrations(db: &PgPool) -> Result<()> {
    let applied: Vec<i64> =
        sqlx::query_scalar("select version from _sqlx_migrations where success")
            .fetch_all(db)
            .await
            .context("read applied migrations: has api ever started?")?;
    let missing: Vec<i64> = crate::MIGRATOR
        .iter()
        .map(|m| m.version)
        .filter(|v| !applied.contains(v))
        .collect();
    anyhow::ensure!(
        missing.is_empty(),
        "database lacks migrations {missing:?}: update api first"
    );
    Ok(())
}
