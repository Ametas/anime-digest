//! Фоновые задачи воркера. Каждая идемпотентна и безопасна при нескольких воркерах (SKIP LOCKED / атомарные операторы),
//! повторяется с паузой при ошибках и пишет структурный лог по каждому прогону.
//!
//! * [`outbox`] — публикатор `hub.outbox` → Redis Streams (at-least-once);
//! * [`expire`] — перевод просроченных подписок в `expired` с запасом на продление;
//! * [`cleanup`] — очистка старых опубликованных записей outbox;
//! * [`deletion`] — каркас двухшагового удаления аккаунтов (по умолчанию выключен, ничего не удаляет).

pub mod catalog;
pub mod cleanup;
pub mod deletion;
pub mod dub;
pub mod expire;
pub mod friends;
pub mod import;
pub mod notify;
pub mod outbox;

use std::{
    future::Future,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use tokio::sync::watch;

use crate::services::providers::{ProvidersConfig, Registry};

/// Файл-heartbeat для `worker healthcheck`: обновляется публикатором при успешном обращении к БД и Redis.
pub const HEARTBEAT: &str = "/tmp/worker.alive";
const MAX_BACKOFF: Duration = Duration::from_secs(30);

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
    pub catalog_ongoing_interval: Duration,
    pub catalog_popular_interval: Duration,
    pub catalog_details_interval: Duration,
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
            catalog: catalog::CatalogConfig {
                ongoing_max_pages: num("CATALOG_ONGOING_MAX_PAGES", 15)? as u32,
                popular_max_pages: num("CATALOG_POPULAR_MAX_PAGES", 200)? as u32,
                details_per_run: num("CATALOG_DETAILS_PER_RUN", 50)? as usize,
                quarantine_per_run: num("CATALOG_QUARANTINE_PER_RUN", 100)? as i64,
            },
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

/// Счётчики по задачам; раз в минуту выводятся одной строкой лога.
#[derive(Default)]
pub struct Stats {
    pub published: AtomicU64,
    pub expired: AtomicU64,
    pub cleaned: AtomicU64,
    pub catalog: AtomicU64,
    pub errors: AtomicU64,
}

fn touch_heartbeat(last: &mut Instant) {
    if last.elapsed() >= Duration::from_secs(5) {
        if let Err(err) = std::fs::write(HEARTBEAT, b"ok") {
            tracing::warn!(error = %err, "cannot write heartbeat");
        }
        *last = Instant::now();
    }
}

/// Задача по расписанию: прогон, пауза; при ошибках пауза растёт (до 30 с), успех сбрасывает её.
async fn periodic<F, Fut>(
    name: &'static str,
    interval: Duration,
    mut shutdown: watch::Receiver<bool>,
    stats: &Stats,
    counter: &AtomicU64,
    mut run: F,
) where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<usize>>,
{
    let mut failures = 0u32;
    loop {
        let started = Instant::now();
        match run().await {
            Ok(n) => {
                failures = 0;
                if n > 0 {
                    counter.fetch_add(n as u64, Ordering::Relaxed);
                    tracing::info!(
                        job = name,
                        processed = n,
                        duration_ms = started.elapsed().as_millis() as u64,
                        "job run"
                    );
                }
            }
            Err(err) => {
                failures += 1;
                stats.errors.fetch_add(1, Ordering::Relaxed);
                tracing::error!(job = name, error = %err, failures, "job failed, will retry");
            }
        }
        let delay = if failures == 0 {
            interval
        } else {
            (interval * 2u32.saturating_pow(failures.min(8))).min(MAX_BACKOFF)
        };
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = shutdown.changed() => return,
        }
    }
}

/// Запускает все задачи и ждёт сигнала остановки (graceful shutdown).
pub async fn run(
    cfg: WorkerConfig,
    db: PgPool,
    redis: ConnectionManager,
    shutdown: watch::Receiver<bool>,
) -> Result<()> {
    let registry = Registry::build(cfg.providers.clone(), redis.clone(), &cfg.rate_prefix)?;
    let registry = &registry;
    tracing::info!(enabled = ?cfg.providers.enabled_codes(), "catalog providers");
    let stats = Stats::default();
    let stats = &stats;
    let cfg = &cfg;

    let publisher = {
        let (db, mut redis, mut shutdown) = (db.clone(), redis.clone(), shutdown.clone());
        async move {
            let mut failures = 0u32;
            let mut beat = Instant::now() - Duration::from_secs(60);
            loop {
                let started = Instant::now();
                let mut drained = false;
                match outbox::publish_batch(
                    &db,
                    &mut redis,
                    &cfg.stream_prefix,
                    cfg.outbox_batch,
                    cfg.stream_maxlen,
                )
                .await
                {
                    Ok(n) => {
                        failures = 0;
                        touch_heartbeat(&mut beat);
                        if n > 0 {
                            stats.published.fetch_add(n as u64, Ordering::Relaxed);
                            tracing::info!(
                                job = "outbox_publisher",
                                processed = n,
                                duration_ms = started.elapsed().as_millis() as u64,
                                "job run"
                            );
                        }
                        // полный пакет — вероятно, есть ещё: не спим
                        drained = n as i64 >= cfg.outbox_batch;
                    }
                    Err(err) => {
                        failures += 1;
                        stats.errors.fetch_add(1, Ordering::Relaxed);
                        tracing::error!(job = "outbox_publisher", error = %err, failures, "job failed, will retry");
                    }
                }
                if drained {
                    continue;
                }
                let delay = if failures == 0 {
                    cfg.outbox_poll
                } else {
                    (cfg.outbox_poll * 2u32.saturating_pow(failures.min(8))).min(MAX_BACKOFF)
                };
                tokio::select! {
                    _ = tokio::time::sleep(delay) => {}
                    _ = shutdown.changed() => return,
                }
            }
        }
    };

    let expirer = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "subscription_expirer",
                cfg.expire_interval,
                shutdown,
                stats,
                &stats.expired,
                || expire::expire_due(&db),
            )
            .await
        }
    };
    let cleaner = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "outbox_cleanup",
                cfg.cleanup_interval,
                shutdown,
                stats,
                &stats.cleaned,
                || cleanup::cleanup_published(&db, cfg.outbox_retention_days),
            )
            .await
        }
    };
    let deleter = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "account_deletion",
                cfg.account_deletion_interval,
                shutdown,
                stats,
                &AtomicU64::new(0),
                || {
                    deletion::run_once(
                        &db,
                        cfg.account_deletion_enabled,
                        cfg.account_deletion_grace_days,
                    )
                },
            )
            .await
        }
    };
    let catalog_ongoing = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "catalog_ongoing",
                cfg.catalog_ongoing_interval,
                shutdown,
                stats,
                &stats.catalog,
                || async {
                    if cfg.catalog_sync_enabled {
                        catalog::sync_ongoing(&db, registry, &cfg.catalog).await
                    } else {
                        Ok(0)
                    }
                },
            )
            .await
        }
    };
    let catalog_popular = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "catalog_popular",
                cfg.catalog_popular_interval,
                shutdown,
                stats,
                &stats.catalog,
                || async {
                    if cfg.catalog_sync_enabled {
                        catalog::sync_popular_page(&db, registry, &cfg.catalog).await
                    } else {
                        Ok(0)
                    }
                },
            )
            .await
        }
    };
    let catalog_details = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "catalog_details",
                cfg.catalog_details_interval,
                shutdown,
                stats,
                &stats.catalog,
                || async {
                    if cfg.catalog_sync_enabled {
                        catalog::sync_pending_details(&db, registry, &cfg.catalog).await
                    } else {
                        Ok(0)
                    }
                },
            )
            .await
        }
    };
    let catalog_schedule = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "catalog_schedule",
                cfg.catalog_schedule_interval,
                shutdown,
                stats,
                &stats.catalog,
                || async {
                    if cfg.catalog_sync_enabled {
                        catalog::sync_schedule(&db, registry).await
                    } else {
                        Ok(0)
                    }
                },
            )
            .await
        }
    };
    let catalog_quarantine = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "catalog_quarantine",
                cfg.catalog_quarantine_interval,
                shutdown,
                stats,
                &stats.catalog,
                || async { catalog::resolve_quarantine(&db, registry, &cfg.catalog).await },
            )
            .await
        }
    };
    let release_notifier = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "notify_release",
                cfg.notify_interval,
                shutdown,
                stats,
                &AtomicU64::new(0),
                || {
                    notify::run(
                        &db,
                        registry,
                        cfg.catalog_sync_enabled,
                        cfg.notify_batch,
                        cfg.notify_sync_period,
                    )
                },
            )
            .await
        }
    };
    let friends_worker = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "friends",
                cfg.friends_interval,
                shutdown,
                stats,
                &AtomicU64::new(0),
                || friends::run(&db, cfg.friends_batch),
            )
            .await
        }
    };
    let dub_notifier = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "dub_notifications",
                cfg.dub_interval,
                shutdown,
                stats,
                &AtomicU64::new(0),
                || dub::run(&db, &cfg.providers, cfg.dub_batch),
            )
            .await
        }
    };
    let importer = {
        let (db, shutdown) = (db.clone(), shutdown.clone());
        async move {
            periodic(
                "diary_import",
                cfg.import_interval,
                shutdown,
                stats,
                &stats.catalog,
                || async {
                    if cfg.catalog_sync_enabled {
                        import::run_pending(&db, registry, &cfg.import).await
                    } else {
                        Ok(0)
                    }
                },
            )
            .await
        }
    };
    let reporter = {
        let mut shutdown = shutdown.clone();
        async move {
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(60)) => {}
                    _ = shutdown.changed() => return,
                }
                tracing::info!(
                    published = stats.published.load(Ordering::Relaxed),
                    expired = stats.expired.load(Ordering::Relaxed),
                    cleaned = stats.cleaned.load(Ordering::Relaxed),
                    catalog = stats.catalog.load(Ordering::Relaxed),
                    errors = stats.errors.load(Ordering::Relaxed),
                    "worker stats"
                );
            }
        }
    };

    tokio::join!(
        publisher,
        expirer,
        cleaner,
        deleter,
        catalog_ongoing,
        catalog_popular,
        catalog_details,
        catalog_schedule,
        catalog_quarantine,
        dub_notifier,
        release_notifier,
        friends_worker,
        importer,
        reporter
    );
    Ok(())
}

/// Для `worker healthcheck`: heartbeat должен быть свежим.
pub fn heartbeat_is_fresh(path: &Path, max_age: Duration) -> Result<()> {
    let age = std::fs::metadata(path)?
        .modified()?
        .elapsed()
        .unwrap_or_default();
    anyhow::ensure!(age < max_age, "heartbeat is stale: {age:?}");
    Ok(())
}
