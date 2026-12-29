//! Кеш готовых открытых ответов в памяти процесса: потолок в байтах и срок жизни. Почему не Redis — в `public`.

use std::{future::Future, sync::Arc, time::Duration};

use moka::future::Cache;

use crate::error::ApiError;

/// Потолок кеша публичных ответов в памяти процесса.
const CACHE_BYTES: u64 = 32 * 1024 * 1024;
/// Сколько живёт готовый ответ: правки каталога видны гостям не позже чем через столько.
const TTL: Duration = Duration::from_secs(600);

/// Почему ответа нет: тайтла нет (скрыт, 18+, не существует) или сбой.
#[derive(Debug, Clone)]
pub(super) enum Miss {
    NotFound,
    Failed(String),
}

impl From<ApiError> for Miss {
    fn from(e: ApiError) -> Self {
        match e {
            ApiError::NotFound(_) => Miss::NotFound,
            other => Miss::Failed(format!("{other:?}")),
        }
    }
}

/// Кеш готовых публичных ответов (JSON или HTML-фрагмент) с потолком по размеру.
#[derive(Clone)]
pub struct PublicCache(Cache<String, Arc<str>>);

impl Default for PublicCache {
    fn default() -> Self {
        Self(
            Cache::builder()
                .weigher(|k: &String, v: &Arc<str>| {
                    u32::try_from(k.len() + v.len()).unwrap_or(u32::MAX)
                })
                .max_capacity(CACHE_BYTES)
                .time_to_live(TTL)
                .build(),
        )
    }
}

impl PublicCache {
    pub(super) async fn get_or<F>(&self, key: String, make: F) -> Result<Arc<str>, ApiError>
    where
        F: Future<Output = Result<String, Miss>>,
    {
        match self
            .0
            .try_get_with(key, async { make.await.map(Arc::from) })
            .await
        {
            Ok(v) => Ok(v),
            Err(e) => match e.as_ref() {
                Miss::NotFound => Err(ApiError::NotFound("title not found".into())),
                Miss::Failed(msg) => Err(ApiError::Internal(anyhow::anyhow!("{msg}"))),
            },
        }
    }
}
