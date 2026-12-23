use std::sync::Arc;

use redis::aio::ConnectionManager;
use sqlx::PgPool;

use crate::{
    auth::session::SessionStore,
    config::Config,
    http::rate_limit::RateLimiter,
    services::{
        catalog::public::PublicCache, llm::Llm, providers::Registry,
        recommend::cache::RecommendCache,
    },
};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub config: Arc<Config>,
    pub limiter: RateLimiter,
    /// Включённые источники метаданных с общим лимитером и выключателями (запасной поиск, импорт, админка).
    pub providers: Registry,
    /// Клиент языковых моделей.
    pub llm: Llm,
    /// Готовые ответы публичных страниц тайтлов: в памяти процесса, с потолком по размеру (не Redis).
    pub public_cache: PublicCache,
    /// Готовые страницы подбора по отпечатку дневника.
    pub recommend_cache: RecommendCache,
}

impl AppState {
    pub async fn models(&self) -> Result<Llm, crate::error::ApiError> {
        crate::services::llm::registry::load(&self.db, &self.llm).await
    }
    /// Хранилище сессий сайта на общем Redis и том же префиксе ключей, что и лимитер.
    pub fn sessions(&self) -> SessionStore {
        SessionStore::new(self.redis.clone(), self.config.rate.prefix.clone())
    }

    /// Хранилище админских сессий: свои ключи и короткие сроки.
    pub fn admin_sessions(&self) -> SessionStore {
        SessionStore::admin(self.redis.clone(), self.config.rate.prefix.clone())
    }
}
