//! Настройки воркера: интервалы, пакеты и флаги задач (читаются из окружения, значения по умолчанию в скобках в `.env.example`).

use std::time::Duration;

use anyhow::{Context, Result};

use super::{catalog, import, index_now::IndexNow};
use crate::services::providers::ProvidersConfig;

#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub database_url: String,
    pub redis_url: String,
    /// Префикс доменных стримов: `<prefix>.hub`, `<prefix>.billing`.
    pub stream_prefix: String,
    pub outbox_poll: Duration,
    pub outbox_batch: i64,
    /// Приблизительный потолок длины каждого стрима (XADD MAXLEN ~).
    pub stream_maxlen: usize,
    pub outbox_retention_days: i32,
    pub cleanup_interval: Duration,
    pub expire_interval: Duration,
    /// Заготовка удаления аккаунтов. По умолчанию ВЫКЛЮЧЕНО; даже включённая ничего не удаляет (см. `deletion`).
    pub account_deletion_enabled: bool,
    pub account_deletion_grace_days: i32,
    pub account_deletion_interval: Duration,
    /// Источники метаданных: включение, адреса, лимиты (общие с API, состояние лимитера и выключателей в Redis), приоритеты слияния.
    pub providers: ProvidersConfig,
    /// Префикс ключей Redis лимитера: тот же `RATE_LIMIT_PREFIX`, что у API.
    pub rate_prefix: String,
    pub catalog: catalog::CatalogConfig,
    /// `CATALOG_SYNC_ENABLED=false` выключает обращения воркера к Shikimori (оффлайн-стенд, тесты).
    pub catalog_sync_enabled: bool,
    /// Сколько франшиз за прогон задача добора признака «побочная история» проверяет у Shikimori (по два запроса на франшизу).
    pub franchise_flags_per_run: usize,
    /// Сколько списков «с этим смотрят» за прогон воркер грузит у Shikimori: тайтлы дневников, затем остальной каталог (по запросу на тайтл, раз в 30 дней).
    pub co_watch_per_run: i64,
    pub catalog_ongoing_interval: Duration,
    pub catalog_popular_interval: Duration,
    pub catalog_details_interval: Duration,
    /// Пауза между запросами английских описаний у Kitsu.
    pub title_texts_interval: Duration,
    pub catalog_schedule_interval: Duration,
    pub catalog_quarantine_interval: Duration,
    /// Рассылка уведомлений о выходе озвучки (за флагом `DUB_SUBSCRIPTIONS_ENABLED`): как часто и сколько уведомлений за прогон.
    pub dub_interval: Duration,
    pub dub_batch: i64,
    pub friends_interval: Duration,
    pub friends_batch: i64,
    /// Уведомления о выходе серий: как часто прогон (очередь, отправка, жизненный цикл), размер пакета, как часто суточный сбор у источников.
    pub notify_interval: Duration,
    pub notify_batch: i64,
    pub notify_sync_period: Duration,
    pub import: import::ImportConfig,
    /// Уведомления поисковиков; `None` — индексация выключена или адрес сайта неизвестен.
    pub index_now: Option<IndexNow>,
    pub import_interval: Duration,
}

impl WorkerConfig {
    pub fn from_env() -> Result<Self> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let num = |k: &str, default: u64| -> Result<u64> {
            get(k)
                .map(|v| v.parse())
                .transpose()
                .with_context(|| format!("{k} must be a number"))
                .map(|v| v.unwrap_or(default))
        };
        Ok(Self {
            database_url: get("DATABASE_URL").context("env DATABASE_URL is required")?,
            redis_url: get("REDIS_URL").context("env REDIS_URL is required")?,
            stream_prefix: get("EVENTS_STREAM_PREFIX").unwrap_or_else(|| "events".to_string()),
            outbox_poll: Duration::from_millis(num("OUTBOX_POLL_MS", 1000)?),
            outbox_batch: num("OUTBOX_BATCH", 100)? as i64,
            stream_maxlen: num("STREAM_MAXLEN", 100_000)? as usize,
            outbox_retention_days: num("OUTBOX_RETENTION_DAYS", 7)? as i32,
            cleanup_interval: Duration::from_secs(num("OUTBOX_CLEANUP_INTERVAL_SECS", 3600)?),
            expire_interval: Duration::from_secs(num("SUBSCRIPTION_EXPIRE_INTERVAL_SECS", 60)?),
            account_deletion_enabled: matches!(
                get("ACCOUNT_DELETION_ENABLED").as_deref(),
                Some("true" | "1")
            ),
            account_deletion_grace_days: num("ACCOUNT_DELETION_GRACE_DAYS", 30)? as i32,
            account_deletion_interval: Duration::from_secs(num(
                "ACCOUNT_DELETION_INTERVAL_SECS",
                3600,
            )?),
            providers: ProvidersConfig::from_lookup(&|k| std::env::var(k).ok())?,
            rate_prefix: get("RATE_LIMIT_PREFIX").unwrap_or_default(),
            index_now: crate::config::site_url(get("SITE_PUBLIC_URL"), get("SITE_ADDRESS"))
                .filter(|_| get("SITE_INDEXING").as_deref() == Some("true"))
                .map(IndexNow::new),
            catalog: catalog::CatalogConfig {
                ongoing_max_pages: num("CATALOG_ONGOING_MAX_PAGES", 15)? as u32,
                popular_max_pages: num("CATALOG_POPULAR_MAX_PAGES", 200)? as u32,
                popular_manga_max_pages: num("CATALOG_POPULAR_MANGA_MAX_PAGES", 60)? as u32,
                details_per_run: num("CATALOG_DETAILS_PER_RUN", 50)? as usize,
                quarantine_per_run: num("CATALOG_QUARANTINE_PER_RUN", 100)? as i64,
                popular_refresh_secs: num("CATALOG_POPULAR_REFRESH_SECS", 3600)? as f64,
                refresh_after_secs: num("CATALOG_REFRESH_AFTER_SECS", 6 * 3600)? as f64,
            },
            franchise_flags_per_run: num(
                "CATALOG_FRANCHISE_FLAGS_PER_RUN",
                super::franchise_flags::DEFAULT_PER_RUN as u64,
            )? as usize,
            co_watch_per_run: num("CATALOG_CO_WATCH_PER_RUN", 10)? as i64,
            catalog_sync_enabled: !matches!(
                get("CATALOG_SYNC_ENABLED").as_deref(),
                Some("false" | "0")
            ),
            catalog_ongoing_interval: Duration::from_secs(num(
                "CATALOG_ONGOING_INTERVAL_SECS",
                1800,
            )?),
            catalog_popular_interval: Duration::from_secs(num(
                "CATALOG_POPULAR_INTERVAL_SECS",
                600,
            )?),
            title_texts_interval: Duration::from_secs(
                num("TITLE_TEXTS_INTERVAL_SECS", 30)?.max(10),
            ),
            catalog_details_interval: Duration::from_secs(num(
                "CATALOG_DETAILS_INTERVAL_SECS",
                60,
            )?),
            catalog_schedule_interval: Duration::from_secs(num(
                "CATALOG_SCHEDULE_INTERVAL_SECS",
                900,
            )?),
            catalog_quarantine_interval: Duration::from_secs(num(
                "CATALOG_QUARANTINE_INTERVAL_SECS",
                600,
            )?),
            dub_interval: Duration::from_secs(num("DUB_NOTIFY_INTERVAL_SECS", 60)?.max(5)),
            dub_batch: num("DUB_NOTIFY_BATCH", 100)?.clamp(1, 1000) as i64,
            friends_interval: Duration::from_secs(num("FRIENDS_INTERVAL_SECS", 30)?.max(5)),
            friends_batch: num("FRIENDS_BATCH", 100)?.clamp(1, 1000) as i64,
            notify_interval: Duration::from_secs(num("NOTIFY_INTERVAL_SECS", 30)?.max(5)),
            notify_batch: num("NOTIFY_BATCH", 200)?.clamp(1, 2000) as i64,
            notify_sync_period: Duration::from_secs(
                num("NOTIFY_SYNC_PERIOD_HOURS", 24)?.max(1) * 3600,
            ),
            import: import::ImportConfig {
                batch: num("IMPORT_BATCH", 50)? as usize,
                ..import::ImportConfig::default()
            },
            import_interval: Duration::from_secs(num("IMPORT_INTERVAL_SECS", 3)?),
        })
    }
}
