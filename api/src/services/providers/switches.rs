//! Переключатели источников из админки: таблица `catalog.provider_switches` поверх значений из `.env`.
//!
//! `.env` (`CATALOG_PROVIDERS`) задаёт, с чем процесс стартует; переключатель из админки сильнее него. Но он не сильнее политики и учётных данных:
//! источник с `unavailable` включить нельзя ни из админки, ни записью в таблицу. Процессов два (API и воркер), общая память у них одна — БД,
//! поэтому каждый периодически читает таблицу и переставляет свои [`Switch`](super::config::Switch) ([`apply`]).

use std::collections::HashMap;

use sqlx::PgPool;

use super::config::{ProvidersConfig, Switch};
use crate::error::ApiError;

/// Как часто процессы перечитывают переключатели, секунд.
pub const REFRESH_SECS: u64 = 15;

/// Функции, которые переключаются из админки (`hub.feature_flags`). Новый ключ: сюда, в [`feature_switch`] и в `docs/`.
pub const FEATURES: [&str; 9] = [
    "dub_subscriptions",
    "recommendations",
    "identify",
    "manga",
    "speech_server",
    "speech_device",
    "diary_commands_preview",
    "diary_commands",
    "diary_commands_voice",
];

/// Переключатель и значение из `.env` для функции.
fn feature_switch<'a>(cfg: &'a ProvidersConfig, key: &str) -> Option<(&'a Switch, bool)> {
    match key {
        "dub_subscriptions" => Some((&cfg.dub_subscriptions, cfg.dub_default)),
        "recommendations" => Some((&cfg.recommendations, cfg.recommendations_default)),
        "identify" => Some((&cfg.identify, cfg.identify_default)),
        "speech_server" => Some((&cfg.speech_server, false)),
        "speech_device" => Some((&cfg.speech_device, false)),
        "diary_commands_preview" => Some((&cfg.diary_commands_preview, false)),
        "diary_commands" => Some((&cfg.diary_commands, false)),
        "diary_commands_voice" => Some((&cfg.diary_commands_voice, false)),
        "manga" => Some((&cfg.manga, cfg.manga_default)),
        _ => None,
    }
}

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
    let flags: Vec<(String, bool)> = sqlx::query_as("select key, enabled from hub.feature_flags")
        .fetch_all(db)
        .await?;
    let flags: HashMap<String, bool> = flags.into_iter().collect();
    for key in FEATURES {
        if let Some((switch, default)) = feature_switch(cfg, key) {
            let on = flags.get(key).copied().unwrap_or(default);
            if switch.get() != on {
                tracing::info!(feature = key, enabled = on, "feature switch applied");
                switch.set(on);
            }
        }
    }
    Ok(())
}

/// Один раз при первом запуске после появления переключателей переносит в БД то, что включено в `.env` (источники из `CATALOG_PROVIDERS`,
/// `DUB_SUBSCRIPTIONS_ENABLED`): дальше эти переменные можно удалить, значения останутся в админке. Повторно не выполняется (метка в
/// `catalog.sync_state`), поэтому правка `.env` позже на уже перенесённое не влияет: меняйте в админке. Существующие переключатели не затираются.
pub async fn seed_from_env(db: &PgPool, cfg: &ProvidersConfig) -> Result<bool, sqlx::Error> {
    let mut tx = db.begin().await?;
    let first: bool = sqlx::query_scalar(
        "insert into catalog.sync_state (key, value) values ('switches_seeded', '{}'::jsonb) on conflict (key) do nothing returning true",
    )
    .fetch_optional(&mut *tx)
    .await?
    .unwrap_or(false);
    if !first {
        return Ok(false);
    }
    for s in cfg
        .providers
        .iter()
        .filter(|s| s.default_enabled && s.unavailable.is_none())
    {
        sqlx::query("insert into catalog.provider_switches (code, enabled, updated_by) values ($1, true, 'env') on conflict (code) do nothing")
            .bind(s.code)
            .execute(&mut *tx)
            .await?;
    }
    if cfg.dub_default {
        sqlx::query("insert into hub.feature_flags (key, enabled, updated_by) values ('dub_subscriptions', true, 'env') on conflict (key) do nothing")
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// Состояние функции для админки.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct FeatureStatus {
    pub key: String,
    /// Включена сейчас.
    pub enabled: bool,
    /// Значение из `.env`: отличается от `enabled`, если функцию переключили в админке.
    pub default_enabled: bool,
}

/// Состояние всех переключаемых функций.
pub fn features(cfg: &ProvidersConfig) -> Vec<FeatureStatus> {
    FEATURES
        .iter()
        .filter_map(|k| {
            feature_switch(cfg, k).map(|(sw, default)| FeatureStatus {
                key: (*k).to_string(),
                enabled: sw.get(),
                default_enabled: default,
            })
        })
        .collect()
}

/// Переключает функцию из админки; `None` снимает переключатель (значение из `.env`). Пишет аудит и сразу применяет у этого процесса.
pub async fn set_feature(
    db: &PgPool,
    cfg: &ProvidersConfig,
    actor: &str,
    key: &str,
    enabled: Option<bool>,
) -> Result<(), ApiError> {
    let (switch, _) = feature_switch(cfg, key)
        .ok_or_else(|| ApiError::invalid(format!("unknown feature {key}")))?;
    let mut tx = db.begin().await?;
    let before: Option<bool> =
        sqlx::query_scalar("select enabled from hub.feature_flags where key = $1 for update")
            .bind(key)
            .fetch_optional(&mut *tx)
            .await?;
    match enabled {
        Some(on) => {
            sqlx::query(
                "insert into hub.feature_flags (key, enabled, updated_by) values ($1, $2, $3)
                 on conflict (key) do update set enabled = excluded.enabled, updated_at = now(), updated_by = excluded.updated_by",
            )
            .bind(key)
            .bind(on)
            .bind(actor)
            .execute(&mut *tx)
            .await?;
        }
        None => {
            sqlx::query("delete from hub.feature_flags where key = $1")
                .bind(key)
                .execute(&mut *tx)
                .await?;
        }
    }
    crate::services::events::audit(
        &mut tx,
        "admin",
        actor,
        "feature.switch",
        "feature",
        key,
        Some(serde_json::json!({ "switch": before, "enabled": switch.get() })),
        Some(serde_json::json!({ "switch": enabled })),
    )
    .await?;
    tx.commit().await?;
    apply(db, cfg).await?;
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
            super::config::ProviderUnavailable::Policy => {
                "the source is not allowed by the sources policy (see <P>_STATUS)"
            }
            super::config::ProviderUnavailable::Credentials => {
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
