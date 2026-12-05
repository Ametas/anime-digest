//! Админка: сводка для «Обзора» и состояние системы («База и система»). Только чтение, ничего не пишет.

use std::sync::OnceLock;

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::error::ApiError;

/// Момент старта процесса: первое обращение (роутер строится при запуске), дальше значение не меняется.
static STARTED: OnceLock<DateTime<Utc>> = OnceLock::new();

pub fn mark_started() {
    STARTED.get_or_init(Utc::now);
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DayCount {
    pub day: NaiveDate,
    pub count: i64,
    /// Сумма Stars за день (для платежей); у регистраций ноль.
    pub stars: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OverviewUsers {
    pub total: i64,
    pub new_7d: i64,
    /// Были активны за 7 дней (`last_active_at`).
    pub active_7d: i64,
    pub blocked: i64,
    /// С платным тарифом сейчас (подарок тоже).
    pub pro: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OverviewMoney {
    /// Оплачено за сутки, 7 и 30 дней, Stars (`XTR`), за вычетом возвращённых.
    pub stars_1d: i64,
    pub stars_7d: i64,
    pub stars_30d: i64,
    pub stars_total: i64,
    pub payments_30d: i64,
    pub refunded_30d: i64,
    /// Платежей с аномалией за всё время (сохранены без выдачи доступа).
    pub anomalies: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Overview {
    pub users: OverviewUsers,
    pub money: OverviewMoney,
    pub titles: i64,
    pub open_quarantine: i64,
    /// События outbox, ещё не доставленные воркером.
    pub outbox_pending: i64,
    /// Регистрации за последние 14 дней (дни без регистраций тоже есть, с нулём).
    pub signups_14d: Vec<DayCount>,
    /// Оплаты Stars за последние 14 дней (без возвращённых).
    pub payments_14d: Vec<DayCount>,
}

pub async fn overview(db: &PgPool) -> Result<Overview, ApiError> {
    // План через view строго с `where user_id` (правило db/README): боковое соединение по одной строке.
    let (total, new_7d, active_7d, blocked, pro): (i64, i64, i64, i64, i64) = sqlx::query_as(
        "select count(*),
                count(*) filter (where u.created_at > now() - interval '7 days'),
                count(*) filter (where u.last_active_at > now() - interval '7 days'),
                count(*) filter (where u.status = 'blocked'),
                count(*) filter (where pl.plan_code <> 'free')
         from hub.users u
         cross join lateral (select plan_code from billing.v_user_plan where user_id = u.id) pl",
    )
    .fetch_one(db)
    .await?;
    let (s1, s7, s30, total_stars, pay30, ref30, anomalies): (i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "select coalesce(sum(amount) filter (where status = 'paid' and currency = 'XTR' and created_at > now() - interval '1 day'), 0)::bigint,
                coalesce(sum(amount) filter (where status = 'paid' and currency = 'XTR' and created_at > now() - interval '7 days'), 0)::bigint,
                coalesce(sum(amount) filter (where status = 'paid' and currency = 'XTR' and created_at > now() - interval '30 days'), 0)::bigint,
                coalesce(sum(amount) filter (where status = 'paid' and currency = 'XTR'), 0)::bigint,
                count(*) filter (where created_at > now() - interval '30 days'),
                count(*) filter (where status = 'refunded' and created_at > now() - interval '30 days'),
                count(*) filter (where payload->>'anomaly' is not null)
         from billing.payments",
    )
    .fetch_one(db)
    .await?;
    let titles: i64 = sqlx::query_scalar("select count(*) from catalog.titles")
        .fetch_one(db)
        .await?;
    let open_quarantine: i64 =
        sqlx::query_scalar("select count(*) from catalog.quarantine where status = 'open'")
            .fetch_one(db)
            .await?;
    let outbox_pending: i64 =
        sqlx::query_scalar("select count(*) from hub.outbox where published_at is null")
            .fetch_one(db)
            .await?;
    let signups: Vec<(NaiveDate, i64)> = sqlx::query_as(
        "select d::date, count(u.id) from generate_series(current_date - 13, current_date, interval '1 day') d
         left join hub.users u on u.created_at::date = d::date group by 1 order by 1",
    )
    .fetch_all(db)
    .await?;
    let payments: Vec<(NaiveDate, i64, i64)> = sqlx::query_as(
        "select d::date, count(p.id), coalesce(sum(p.amount), 0)::bigint
         from generate_series(current_date - 13, current_date, interval '1 day') d
         left join billing.payments p on p.created_at::date = d::date and p.status = 'paid' and p.currency = 'XTR'
         group by 1 order by 1",
    )
    .fetch_all(db)
    .await?;
    Ok(Overview {
        users: OverviewUsers {
            total,
            new_7d,
            active_7d,
            blocked,
            pro,
        },
        money: OverviewMoney {
            stars_1d: s1,
            stars_7d: s7,
            stars_30d: s30,
            stars_total: total_stars,
            payments_30d: pay30,
            refunded_30d: ref30,
            anomalies,
        },
        titles,
        open_quarantine,
        outbox_pending,
        signups_14d: signups
            .into_iter()
            .map(|(day, count)| DayCount {
                day,
                count,
                stars: 0,
            })
            .collect(),
        payments_14d: payments
            .into_iter()
            .map(|(day, count, stars)| DayCount { day, count, stars })
            .collect(),
    })
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TableInfo {
    /// `схема.таблица`.
    pub name: String,
    /// Оценка числа строк (статистика Postgres, не точный счёт).
    pub rows: i64,
    pub size_bytes: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SystemInfo {
    pub version: String,
    pub started_at: DateTime<Utc>,
    pub uptime_secs: i64,
    pub db_size_bytes: i64,
    /// Крупнейшие таблицы (до 15).
    pub tables: Vec<TableInfo>,
    pub migrations_applied: i64,
    pub last_migration: Option<String>,
    pub outbox_pending: i64,
    /// Возраст самого старого недоставленного события, секунды; нет очереди — пусто.
    pub outbox_oldest_secs: Option<i64>,
    pub redis_ok: bool,
}

pub async fn system(
    db: &PgPool,
    redis: &redis::aio::ConnectionManager,
) -> Result<SystemInfo, ApiError> {
    let started_at = *STARTED.get_or_init(Utc::now);
    let db_size: i64 = sqlx::query_scalar("select pg_database_size(current_database())")
        .fetch_one(db)
        .await?;
    let tables: Vec<(String, i64, i64)> = sqlx::query_as(
        "select schemaname || '.' || relname, n_live_tup, pg_total_relation_size(relid)
         from pg_stat_user_tables order by 3 desc limit 15",
    )
    .fetch_all(db)
    .await?;
    let migrations: i64 = sqlx::query_scalar("select count(*) from _sqlx_migrations where success")
        .fetch_one(db)
        .await?;
    let last: Option<(i64, String)> = sqlx::query_as(
        "select version, description from _sqlx_migrations where success order by version desc limit 1",
    )
    .fetch_optional(db)
    .await?;
    let (pending, oldest): (i64, Option<i64>) = sqlx::query_as(
        "select count(*), extract(epoch from now() - min(created_at))::bigint from hub.outbox where published_at is null",
    )
    .fetch_one(db)
    .await?;
    let mut conn = redis.clone();
    let redis_ok = redis::cmd("PING")
        .query_async::<String>(&mut conn)
        .await
        .is_ok();
    Ok(SystemInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        started_at,
        uptime_secs: (Utc::now() - started_at).num_seconds().max(0),
        db_size_bytes: db_size,
        tables: tables
            .into_iter()
            .map(|(name, rows, size_bytes)| TableInfo {
                name,
                rows,
                size_bytes,
            })
            .collect(),
        migrations_applied: migrations,
        last_migration: last.map(|(v, d)| format!("{v:04} {d}")),
        outbox_pending: pending,
        outbox_oldest_secs: oldest,
        redis_ok,
    })
}
