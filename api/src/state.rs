use std::sync::Arc;

use redis::aio::ConnectionManager;
use sqlx::PgPool;

use crate::{config::Config, http::rate_limit::RateLimiter, services::providers::Registry};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub config: Arc<Config>,
    pub limiter: RateLimiter,
    /// Включённые источники метаданных с общим лимитером и выключателями (запасной поиск, импорт, админка).
    pub providers: Registry,
}
