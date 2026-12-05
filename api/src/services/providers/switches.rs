//! Переключатели источников из админки: таблица `catalog.provider_switches` поверх значений из `.env`.
//!
//! `.env` (`CATALOG_PROVIDERS`) задаёт, с чем процесс стартует; переключатель из админки сильнее него. Но он не сильнее политики и учётных данных:
//! источник с `unavailable` включить нельзя ни из админки, ни записью в таблицу. Процессов два (API и воркер), общая память у них одна — БД,
//! поэтому каждый периодически читает таблицу и переставляет свои [`Switch`](super::config::Switch) ([`apply`]).

use std::collections::HashMap;

use sqlx::PgPool;

use super::config::ProvidersConfig;
use crate::error::ApiError;

/// Как часто процессы перечитывают переключатели, секунд.
pub const REFRESH_SECS: u64 = 15;

/// Читает переключатели из БД и переставляет флаги: переключатель или значение из `.env`, если его нет. Недоступному источнику флаг не включается.
pub async fn apply(db: &PgPool, cfg: &ProvidersConfig) -> Result<(), sqlx::Error> {
    let rows: Vec<(String, bool)> =
        sqlx::query_as("select code, enabled from catalog.provider_switches")
            .fetch_all(db)
            .await?;
    let overrides: HashMap<String, bool> = rows.into_iter().collect();
    for s in &cfg.providers {
        let want = overrides.get(s.code).copied().unwrap_or(s.default_enabled);
        let on = want && s.unavailable.is_none();
        if s.enabled.get() != on {
            tracing::info!(provider = s.code, enabled = on, "provider switch applied");
            s.enabled.set(on);
        }
    }
    Ok(())
}

/// Переключает источник из админки: проверяет, что его можно включить, пишет переключатель и аудит, сразу применяет у этого процесса.
/// `enabled = None` снимает переключатель: источник возвращается к значению из `.env`.
pub async fn set(
    db: &PgPool,
    cfg: &ProvidersConfig,
    actor: &str,
    code: &str,
    enabled: Option<bool>,
) -> Result<(), ApiError> {
    let settings = cfg
        .settings(code)
        .ok_or_else(|| ApiError::invalid(format!("unknown provider {code}")))?;
    if enabled == Some(true)
        && let Some(why) = settings.unavailable
    {
        let msg = match why {
            super::config::Unavailable::Policy => {
                "the source is not allowed by the sources policy (see <P>_STATUS)"
            }
            super::config::Unavailable::Credentials => {
                "the source needs its credentials (MAL_CLIENT_ID, ANNICT_TOKEN)"
            }
        };
        return Err(ApiError::Conflict(msg.into()));
    }
    let mut tx = db.begin().await?;
    let before: Option<bool> = sqlx::query_scalar(
        "select enabled from catalog.provider_switches where code = $1 for update",
    )
    .bind(code)
    .fetch_optional(&mut *tx)
    .await?;
    match enabled {
        Some(on) => {
            sqlx::query(
                "insert into catalog.provider_switches (code, enabled, updated_by) values ($1, $2, $3)
                 on conflict (code) do update set enabled = excluded.enabled, updated_at = now(), updated_by = excluded.updated_by",
            )
            .bind(code)
            .bind(on)
            .bind(actor)
            .execute(&mut *tx)
            .await?;
        }
        None => {
            sqlx::query("delete from catalog.provider_switches where code = $1")
                .bind(code)
                .execute(&mut *tx)
                .await?;
        }
    }
    crate::services::events::audit(
        &mut tx,
        "admin",
        actor,
        "catalog.provider_switch",
        "provider",
        code,
        Some(serde_json::json!({ "switch": before, "enabled": settings.enabled.get() })),
        Some(serde_json::json!({ "switch": enabled })),
    )
    .await?;
    tx.commit().await?;
    apply(db, cfg).await?;
    Ok(())
}
