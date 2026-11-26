use std::time::{SystemTime, UNIX_EPOCH};

use redis::aio::ConnectionManager;

use crate::error::ApiError;

const WINDOW_SECS: u64 = 60;

/// Лимит запросов: фиксированное окно в минуту в Redis (общее для нескольких экземпляров API).
/// Если Redis недоступен, запрос пропускаем (доступность важнее лимита) и пишем предупреждение.
#[derive(Clone)]
pub struct RateLimiter {
    redis: ConnectionManager,
    prefix: String,
}

impl RateLimiter {
    pub fn new(redis: ConnectionManager, prefix: String) -> Self {
        Self { redis, prefix }
    }

    /// `kind` — `token` или `user`, `id` — имя токена или Telegram id.
    pub async fn check(&self, kind: &str, id: &str, limit: u32) -> Result<(), ApiError> {
        if limit == 0 {
            return Ok(());
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let window = now / WINDOW_SECS;
        let key = format!("{}rl:{kind}:{id}:{window}", self.prefix);
        let mut conn = self.redis.clone();
        let result: redis::RedisResult<(i64,)> = redis::pipe()
            .atomic()
            .cmd("INCR")
            .arg(&key)
            .cmd("EXPIRE")
            .arg(&key)
            .arg(WINDOW_SECS * 2)
            .ignore()
            .query_async(&mut conn)
            .await;
        match result {
            Ok((count,)) if count > i64::from(limit) => Err(ApiError::RateLimited {
                retry_after_secs: WINDOW_SECS - now % WINDOW_SECS,
            }),
            Ok(_) => Ok(()),
            Err(err) => {
                tracing::warn!(error = %err, kind, "rate limiter unavailable, letting the request through");
                Ok(())
            }
        }
    }
}
