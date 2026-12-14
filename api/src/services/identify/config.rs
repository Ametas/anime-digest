//! Настройки поиска тайтла по кадру: адрес и ключ поискового сервиса (trace.moe), суточная квота пользователя, срок кеша.

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct IdentifyConfig {
    /// Адрес API поискового сервиса (`TRACEMOE_BASE_URL`); в тестах — сервер-заглушка.
    pub base_url: String,
    /// Ключ спонсора (`TRACEMOE_API_KEY`): повышает суточную квоту сервиса. Без ключа квота общая на адрес сервера (100 в сутки).
    pub api_key: Option<String>,
    /// Сколько запросов к сервису один пользователь может сделать в сутки (`IDENTIFY_USER_PER_DAY`); совпадения из кеша не считаются.
    pub user_per_day: u32,
    /// Таймаут запроса к сервису, секунд (`IDENTIFY_TIMEOUT_SECS`).
    pub timeout_secs: u64,
    /// Сколько секунд хранится ответ сервиса по хешу кадра (`IDENTIFY_CACHE_SECS`).
    pub cache_secs: u64,
}

impl IdentifyConfig {
    pub fn from_lookup(get: &impl Fn(&str) -> Option<String>) -> Result<Self> {
        let text = |key: &str| {
            get(key)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let num = |key: &str, default: u64| -> Result<u64> {
            text(key)
                .map(|v| v.parse::<u64>())
                .transpose()
                .with_context(|| format!("{key} must be a number"))
                .map(|v| v.unwrap_or(default))
        };
        Ok(IdentifyConfig {
            base_url: text("TRACEMOE_BASE_URL")
                .unwrap_or_else(|| "https://api.trace.moe".to_string())
                .trim_end_matches('/')
                .to_string(),
            api_key: text("TRACEMOE_API_KEY"),
            user_per_day: num("IDENTIFY_USER_PER_DAY", 20)? as u32,
            timeout_secs: num("IDENTIFY_TIMEOUT_SECS", 30)?.max(1),
            cache_secs: num("IDENTIFY_CACHE_SECS", 86_400)?.max(60),
        })
    }
}
