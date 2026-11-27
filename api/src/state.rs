use std::sync::Arc;

use redis::aio::ConnectionManager;
use sqlx::PgPool;

use crate::{config::Config, http::rate_limit::RateLimiter, services::shikimori::Shikimori};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub config: Arc<Config>,
    pub limiter: RateLimiter,
    /// Клиент Shikimori с общим лимитером (используется запасным поиском).
    pub shiki: Arc<Shikimori>,
}
