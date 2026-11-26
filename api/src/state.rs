use redis::aio::ConnectionManager;
use sqlx::PgPool;

use crate::auth::ServiceTokens;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub service_tokens: ServiceTokens,
    pub events_stream: String,
}
