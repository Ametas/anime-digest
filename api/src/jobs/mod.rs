//! Фоновые задачи воркера. Каждая идемпотентна и безопасна при нескольких воркерах (SKIP LOCKED / атомарные операторы),
//! повторяется с паузой при ошибках и пишет структурный лог по каждому прогону.
//!
//! * [`outbox`] — публикатор `hub.outbox` → Redis Streams (at-least-once);
//! * [`expire`] — перевод просроченных подписок в `expired` с запасом на продление;
//! * [`cleanup`] — очистка старых опубликованных записей outbox;
//! * [`deletion`] — каркас двухшагового удаления аккаунтов (по умолчанию выключен, ничего не удаляет).

pub mod catalog;
pub mod chapters;
pub mod cleanup;
pub mod config;
pub mod deletion;
pub mod dub;
pub mod expire;
pub mod franchise_flags;
pub mod friends;
pub mod import;
pub mod index_now;
pub mod notify;
pub mod outbox;
pub mod vibix;

use std::{
    future::Future,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use anyhow::Result;
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use tokio::sync::watch;

use crate::services::{providers::Registry, recommend::co_watch_sync};

/// Файл-heartbeat для `worker healthcheck`: обновляется публикатором при успешном обращении к БД и Redis.
pub const HEARTBEAT: &str = "/tmp/worker.alive";
const MAX_BACKOFF: Duration = Duration::from_secs(30);

/// Пауза перед следующим прогоном. Без ошибок — обычный интервал. После ошибки пауза растёт вдвое с каждой неудачей, но не быстрее обычного
/// интервала и не дольше `max(интервал, 30 с)`: у коротких задач (3 с) потолок 30 с, а задача с интервалом 15 минут не повторяется чаще,
/// чем раз в 15 минут. Раньше общий потолок 30 с делал из ошибки в получасовой задаче запрос к источнику каждые 30 секунд.
pub(crate) fn retry_delay(interval: Duration, failures: u32) -> Duration {
    if failures == 0 {
        return interval;
    }
    let ceiling = interval.max(MAX_BACKOFF);
    interval
        .saturating_mul(2u32.saturating_pow(failures.min(8)))
        .min(ceiling)
}

pub use config::WorkerConfig;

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
        let delay = retry_delay(interval, failures);
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = shutdown.changed() => return,
        }
    }
}

/// Всё, что нужно задачам воркера: настройки, соединения, счётчики и сигнал остановки. Задача — это одна строка `every(...)` ниже.
struct Jobs<'a> {
    cfg: &'a WorkerConfig,
    db: &'a PgPool,
    stats: &'a Stats,
    /// Счётчик для задач, чей результат в сводку не входит.
    uncounted: &'a AtomicU64,
    shutdown: watch::Receiver<bool>,
}

impl<'a> Jobs<'a> {
    /// Задача по расписанию с общим сигналом остановки и счётчиками.
    fn every<F, Fut>(
        &self,
        name: &'static str,
        interval: Duration,
        counter: &'a AtomicU64,
        run: F,
    ) -> impl Future<Output = ()> + 'a
    where
        F: FnMut() -> Fut + 'a,
        Fut: Future<Output = Result<usize>> + 'a,
    {
        periodic(
            name,
            interval,
            self.shutdown.clone(),
            self.stats,
            counter,
            run,
        )
    }

    /// Работа с источниками каталога: при `CATALOG_SYNC_ENABLED=false` воркер не обращается ни к одному источнику.
    async fn with_sources(&self, work: impl Future<Output = Result<usize>>) -> Result<usize> {
        if self.cfg.catalog_sync_enabled {
            work.await
        } else {
            Ok(0)
        }
    }

    /// Публикатор outbox: пока пакеты полные, не спит; при ошибках пауза растёт.
    async fn publish_outbox(&self, mut redis: ConnectionManager) {
        let (cfg, db, stats) = (self.cfg, self.db, self.stats);
        let mut shutdown = self.shutdown.clone();
        let mut failures = 0u32;
        let mut beat = Instant::now() - Duration::from_secs(60);
        loop {
            let started = Instant::now();
            let mut drained = false;
            match outbox::publish_batch(
                db,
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
            let delay = retry_delay(cfg.outbox_poll, failures);
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = shutdown.changed() => return,
            }
        }
    }

    /// Раз в минуту выводит счётчики одной строкой.
    async fn report(&self) {
        let stats = self.stats;
        let mut shutdown = self.shutdown.clone();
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
}

/// Расписания задач: строка `every(...)` на задачу, по группам.
impl Jobs<'_> {
    /// Каталог из внешних источников: выходы, популярное, детали, озвучка, манга, франшизы, расписание, карантин.
    async fn catalog_jobs(&self, registry: &Registry, vibix: &vibix::Sync) {
        let (cfg, db, stats) = (self.cfg, self.db, self.stats);
        tokio::join!(
            self.every("vibix", Duration::from_secs(5), &stats.catalog, || vibix
                .tick(db)),
            self.every(
                "catalog_ongoing",
                cfg.catalog_ongoing_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_ongoing(db, registry, &cfg.catalog))
            ),
            self.every(
                "catalog_popular",
                cfg.catalog_popular_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_popular_page(db, registry, &cfg.catalog))
            ),
            self.every(
                "catalog_details",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_pending_details(db, registry, &cfg.catalog))
            ),
            self.every(
                "catalog_dub_history",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_dub_history(db, registry))
            ),
            self.every(
                "title_texts",
                cfg.title_texts_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_title_texts(db, registry))
            ),
            self.every(
                "catalog_characters",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_characters(db, registry))
            ),
            self.every(
                "catalog_cast",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_cast(db, registry))
            ),
            self.every(
                "editorial_news",
                Duration::from_secs(1800),
                self.uncounted,
                || self.with_sources(catalog::sync_news(db, registry))
            ),
            self.every(
                "catalog_refresh",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_unbulked_titles(db, registry, &cfg.catalog))
            ),
            self.every(
                "catalog_manga",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(async {
                    let titles = catalog::sync_manga_titles(db, registry, &cfg.catalog).await?;
                    Ok(titles + catalog::sync_linked_manga(db, registry, &cfg.catalog).await?)
                })
            ),
            self.every(
                "chapter_feed",
                Duration::from_secs(1800),
                &stats.catalog,
                || self.with_sources(chapters::sync_feed(db, registry))
            ),
            self.every(
                "chapter_series",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(async {
                    let linked = chapters::link_series(db, registry).await?;
                    let saved = chapters::load_history(db, registry).await?;
                    Ok(linked + saved + chapters::load_coverage(db, registry).await?)
                })
            ),
            self.every(
                "catalog_franchise_flags",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(franchise_flags::run(
                    db,
                    registry,
                    cfg.franchise_flags_per_run
                ))
            ),
            self.every(
                "catalog_co_watch",
                cfg.catalog_details_interval,
                &stats.catalog,
                || self.with_sources(async {
                    let anime = co_watch_sync::refresh(db, registry, cfg.co_watch_per_run).await?;
                    let manga =
                        co_watch_sync::refresh_manga(db, registry, cfg.co_watch_per_run).await?;
                    Ok(anime + manga)
                })
            ),
            self.every(
                "catalog_schedule",
                cfg.catalog_schedule_interval,
                &stats.catalog,
                || self.with_sources(catalog::sync_schedule(db, registry))
            ),
            self.every(
                "catalog_remerge_adult",
                cfg.catalog_quarantine_interval,
                &stats.catalog,
                || catalog::remerge_liberty_adult(db, registry, 100)
            ),
            self.every(
                "catalog_quarantine",
                cfg.catalog_quarantine_interval,
                &stats.catalog,
                || catalog::resolve_quarantine(db, registry, &cfg.catalog)
            ),
        );
    }

    /// То, что приходит людям: уведомления, друзья, импорт списков.
    async fn people_jobs(&self, registry: &Registry) {
        let (cfg, db, stats) = (self.cfg, self.db, self.stats);
        tokio::join!(
            self.every(
                "dub_notifications",
                cfg.dub_interval,
                self.uncounted,
                || { dub::run(db, &cfg.providers, cfg.dub_batch) }
            ),
            self.every(
                "notify_release",
                cfg.notify_interval,
                self.uncounted,
                || {
                    notify::run(
                        db,
                        registry,
                        cfg.catalog_sync_enabled,
                        cfg.notify_batch,
                        cfg.notify_sync_period,
                    )
                }
            ),
            self.every("friends", cfg.friends_interval, self.uncounted, || {
                friends::run(db, cfg.friends_batch)
            }),
            self.every("diary_import", cfg.import_interval, &stats.catalog, || self
                .with_sources(import::run_pending(db, registry, &cfg.import))),
        );
    }

    /// Обслуживание: подписки, очистка, посещения, удаление аккаунтов, переключатели источников.
    async fn upkeep_jobs(&self, registry: &Registry) {
        let (cfg, db, stats) = (self.cfg, self.db, self.stats);
        tokio::join!(
            self.every(
                "subscription_expirer",
                cfg.expire_interval,
                &stats.expired,
                || expire::expire_due(db)
            ),
            self.every(
                "outbox_cleanup",
                cfg.cleanup_interval,
                &stats.cleaned,
                || cleanup::cleanup_published(db, cfg.outbox_retention_days)
            ),
            self.every(
                "site_visits",
                Duration::from_secs(1800),
                self.uncounted,
                || async { Ok(crate::services::visits::roll_up(db).await?) }
            ),
            self.every("index_now", index_now::INTERVAL, self.uncounted, || async {
                match &cfg.index_now {
                    Some(job) => job.run(db, registry.config().manga.get()).await,
                    None => Ok(0),
                }
            }),
            self.every(
                "account_deletion",
                cfg.account_deletion_interval,
                self.uncounted,
                || deletion::run_once(
                    db,
                    cfg.account_deletion_enabled,
                    cfg.account_deletion_grace_days
                )
            ),
            self.every(
                "provider_switches",
                Duration::from_secs(crate::services::providers::switches::REFRESH_SECS),
                self.uncounted,
                || async {
                    crate::services::providers::switches::apply(db, registry.config()).await?;
                    Ok(0)
                }
            ),
        );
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
    // Переключатели из админки сильнее `.env`: применяем до первой задачи, дальше их обновляет задача `provider_switches`.
    crate::services::providers::switches::apply(&db, registry.config()).await?;
    tracing::info!(enabled = ?registry.config().enabled_codes(), "catalog providers");
    let vibix = vibix::Sync::from_env(cfg.catalog_sync_enabled)?;
    let stats = Stats::default();
    let uncounted = AtomicU64::new(0);
    let cfg = &cfg;
    let registry = &registry;
    let j = Jobs {
        cfg,
        db: &db,
        stats: &stats,
        uncounted: &uncounted,
        shutdown,
    };

    tokio::join!(
        j.publish_outbox(redis),
        j.catalog_jobs(registry, &vibix),
        j.people_jobs(registry),
        j.upkeep_jobs(registry),
        j.report(),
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

#[cfg(test)]
mod tests {
    use super::*;

    const fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn without_failures_the_job_waits_its_own_interval() {
        assert_eq!(retry_delay(secs(900), 0), secs(900));
        assert_eq!(retry_delay(secs(3), 0), secs(3));
    }

    #[test]
    fn a_failing_long_job_is_never_retried_faster_than_its_interval() {
        // регрессия: задача с интервалом 15 минут после ошибки шла каждые 30 с и била запросами в источник
        for failures in 1..=20 {
            assert_eq!(retry_delay(secs(900), failures), secs(900), "{failures}");
            assert!(retry_delay(secs(1800), failures) >= secs(1800));
        }
    }

    #[test]
    fn short_jobs_back_off_up_to_thirty_seconds() {
        assert_eq!(retry_delay(secs(3), 1), secs(6));
        assert_eq!(retry_delay(secs(3), 2), secs(12));
        assert_eq!(retry_delay(secs(3), 3), secs(24));
        assert_eq!(retry_delay(secs(3), 4), secs(30));
        assert_eq!(retry_delay(secs(3), 99), secs(30));
    }

    #[test]
    fn a_sixty_second_job_keeps_its_interval_on_failure() {
        assert_eq!(retry_delay(secs(60), 1), secs(60));
        assert_eq!(retry_delay(secs(60), 5), secs(60));
    }
}
