//! Чтение переменных окружения для настроек источников: пустое значение считается незаданным, ошибки называют переменную.

use anyhow::{Result, bail};

use super::KNOWN;

/// Окружение как функция поиска: в проде — переменные процесса, в тестах — таблица.
pub(super) struct Env<'a> {
    get: &'a dyn Fn(&str) -> Option<String>,
}

impl<'a> Env<'a> {
    pub fn new(get: &'a dyn Fn(&str) -> Option<String>) -> Self {
        Self { get }
    }

    pub fn var(&self, key: &str) -> Option<String> {
        (self.get)(key).filter(|v| !v.trim().is_empty())
    }

    pub fn num(&self, key: &str, default: u32) -> Result<u32> {
        match self.var(key) {
            None => Ok(default),
            Some(v) => v
                .trim()
                .parse::<u32>()
                .map_err(|_| anyhow::anyhow!("{key} must be a number")),
        }
    }

    pub fn flag(&self, key: &str, default: bool) -> Result<bool> {
        match self.var(key).as_deref().map(str::trim) {
            None => Ok(default),
            Some("true" | "1") => Ok(true),
            Some("false" | "0") => Ok(false),
            Some(other) => bail!("{key} must be true or false, got {other:?}"),
        }
    }

    /// Список через запятую в нижнем регистре; `None` — переменная не задана.
    pub fn list(&self, key: &str) -> Option<Vec<String>> {
        self.var(key).map(|v| {
            v.split(',')
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
    }

    /// Список источников из переменной `key`, проверенный по [`KNOWN`]; не задан — `default`.
    pub fn providers(
        &self,
        key: &str,
        default: impl FnOnce() -> Vec<String>,
    ) -> Result<Vec<String>> {
        let items = self.list(key).unwrap_or_else(default);
        known(key, &items)?;
        Ok(items)
    }
}

/// Все элементы списка — известные источники.
pub(super) fn known(key: &str, items: &[String]) -> Result<()> {
    for c in items {
        if !KNOWN.contains(&c.as_str()) {
            bail!(
                "{key}: unknown provider {c:?} (known: {})",
                KNOWN.join(", ")
            );
        }
    }
    Ok(())
}
