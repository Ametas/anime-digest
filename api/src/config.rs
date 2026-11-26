//! Конфигурация из переменных окружения.

use anyhow::{Context, Result, bail};

use crate::auth::ServiceTokens;

const SERVICE_TOKEN_PREFIX: &str = "SERVICE_TOKEN_";

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub redis_url: String,
    pub shikimori_base_url: String,
    pub events_stream: String,
    pub service_tokens: ServiceTokens,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::from_vars(std::env::vars())
    }

    pub fn from_vars(vars: impl IntoIterator<Item = (String, String)>) -> Result<Self> {
        let vars: Vec<(String, String)> = vars.into_iter().collect();
        let get = |key: &str| vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let required = |key: &str| {
            get(key)
                .filter(|v| !v.is_empty())
                .with_context(|| format!("env {key} is required"))
        };

        let mut tokens = Vec::new();
        for (key, value) in &vars {
            if let Some(name) = key.strip_prefix(SERVICE_TOKEN_PREFIX) {
                if name.is_empty() || value.is_empty() {
                    continue;
                }
                tokens.push((name.to_lowercase(), value.clone()));
            }
        }
        if tokens.is_empty() {
            bail!(
                "no {SERVICE_TOKEN_PREFIX}<NAME> variables set: bots would not be able to call the API"
            );
        }

        Ok(Self {
            port: get("PORT")
                .map(|p| p.parse())
                .transpose()
                .context("PORT must be a number")?
                .unwrap_or(8080),
            database_url: required("DATABASE_URL")?,
            redis_url: required("REDIS_URL")?,
            shikimori_base_url: get("SHIKIMORI_BASE_URL").unwrap_or_default(),
            events_stream: get("EVENTS_STREAM").unwrap_or_else(|| "events".to_string()),
            service_tokens: ServiceTokens::new(tokens),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn collects_service_tokens_by_prefix() {
        let cfg = Config::from_vars(vars(&[
            ("DATABASE_URL", "postgres://x"),
            ("REDIS_URL", "redis://x"),
            ("SERVICE_TOKEN_ANNOUNCER", "aaa"),
            ("SERVICE_TOKEN_SUBS", "bbb"),
            ("BOT_ANNOUNCER_TOKEN", "must-be-ignored"),
        ]))
        .unwrap();
        assert_eq!(cfg.port, 8080);
        assert_eq!(cfg.service_tokens.authenticate("aaa"), Some("announcer"));
        assert_eq!(cfg.service_tokens.authenticate("bbb"), Some("subs"));
        assert_eq!(cfg.service_tokens.authenticate("must-be-ignored"), None);
    }

    #[test]
    fn fails_without_tokens_or_database() {
        assert!(Config::from_vars(vars(&[("DATABASE_URL", "x"), ("REDIS_URL", "y")])).is_err());
        assert!(Config::from_vars(vars(&[("REDIS_URL", "y"), ("SERVICE_TOKEN_A", "t")])).is_err());
    }
}
