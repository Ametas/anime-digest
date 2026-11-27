//! Клиент Shikimori (REST 1.0). Каждый запрос идёт через общий лимитер ([`limiter`]) и уважает 429.
//!
//! Что требует документация: User-Agent с названием приложения, «не имитировать браузер», только HTTPS, 5 rps / 90 rpm.
//! Домен меняется (`shikimori.one` перенаправляет на `shikimori.io`): адрес только в конфиге (`SHIKIMORI_BASE_URL`).
//! DTO описывают только то, что нам нужно; остальные поля игнорируются, отсутствующие — `None`/пусто.

pub mod graphql;
pub use std::time::Duration;

use anyhow::{Result, bail};
use redis::aio::ConnectionManager;
use serde::Deserialize;

pub use crate::services::providers::limiter::{Busy, Class, ProviderLimiter, Rates};

const DEFAULT_BASE_URL: &str = "https://shikimori.io";
/// Пауза после 429, если сервер не прислал `Retry-After`.
const DEFAULT_QUARANTINE: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct ShikiConfig {
    pub base_url: String,
    /// Название приложения для User-Agent.
    pub app_name: String,
    pub rates: Rates,
    /// `r_plus` («лёгкая нагота») считать 18+. По умолчанию нет.
    pub hide_r_plus: bool,
    pub request_timeout: Duration,
}

impl ShikiConfig {
    pub fn from_lookup(get: &dyn Fn(&str) -> Option<String>) -> Result<Self> {
        let num = |key: &str, default: u32| -> Result<u32> {
            match get(key).filter(|v| !v.is_empty()) {
                None => Ok(default),
                Some(v) => v
                    .parse::<u32>()
                    .map_err(|_| anyhow::anyhow!("{key} must be a number")),
            }
        };
        let base_url = get("SHIKIMORI_BASE_URL")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
            .trim_end_matches('/')
            .to_string();
        let rates = Rates {
            per_sec: num("SHIKIMORI_RPS", 3)?.max(1),
            rpm_worker: num("SHIKIMORI_RPM_WORKER", 45)?.max(1),
            rpm_api: num("SHIKIMORI_RPM_API", 60)?.max(1),
        };
        // Жёсткая защита от опечатки в конфиге: выше официальных лимитов не позволяем.
        if rates.per_sec > 5 || rates.rpm_worker > 90 || rates.rpm_api > 90 {
            bail!("SHIKIMORI_RPS must be <= 5 and SHIKIMORI_RPM_* <= 90 (official limits)");
        }
        let hide_r_plus = match get("CATALOG_HIDE_R_PLUS").as_deref() {
            None | Some("") | Some("false" | "0") => false,
            Some("true" | "1") => true,
            Some(other) => bail!("CATALOG_HIDE_R_PLUS must be true or false, got {other:?}"),
        };
        Ok(Self {
            base_url,
            app_name: get("SHIKIMORI_APP_NAME")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "anime-hub-diary".to_string()),
            rates,
            hide_r_plus,
            request_timeout: Duration::from_secs(num("SHIKIMORI_TIMEOUT_SECS", 10)? as u64),
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ShikiError {
    /// Не дождались слота лимитера.
    #[error("shikimori limiter is busy")]
    Busy(Busy),
    /// Shikimori ответил 429.
    #[error("shikimori rate limited us")]
    RateLimited(Duration),
    #[error("not found on shikimori")]
    NotFound,
    /// 401/403 с JSON-ответом самого Shikimori (не заглушка DDoS-Guard).
    #[error("access forbidden by shikimori")]
    Forbidden,
    #[error("shikimori unavailable: {0}")]
    Unavailable(String),
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Image {
    pub original: Option<String>,
    pub preview: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Genre {
    pub id: i64,
    pub name: String,
    pub russian: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StatusStat {
    #[serde(default)]
    pub value: i64,
}

/// Тайтл из списка (`GET /api/animes`) или с деталями (`GET /api/animes/:id`): у элемента списка деталей нет.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Anime {
    pub id: i64,
    pub name: String,
    pub russian: Option<String>,
    pub image: Option<Image>,
    pub kind: Option<String>,
    /// Приходит строкой: `"8.72"`.
    pub score: Option<String>,
    pub status: String,
    /// `0` у идущих тайтлов с неизвестным числом серий.
    pub episodes: Option<i64>,
    pub episodes_aired: Option<i64>,
    pub aired_on: Option<String>,
    // ---- только в деталях ----
    pub english: Vec<Option<String>>,
    pub japanese: Vec<Option<String>>,
    pub synonyms: Vec<Option<String>>,
    pub rating: Option<String>,
    pub duration: Option<i64>,
    pub description: Option<String>,
    pub next_episode_at: Option<String>,
    pub myanimelist_id: Option<i64>,
    pub genres: Vec<Genre>,
    pub rates_statuses_stats: Vec<StatusStat>,
    /// `isCensored` из GraphQL: Shikimori считает тайтл цензурируемым (hentai, yaoi, yuri и т. п.). У REST поля нет.
    pub censored: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ShikiUser {
    pub id: i64,
    pub nickname: String,
}

/// Запись списка пользователя (`GET /api/users/:id/anime_rates`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Rate {
    /// 0 = без оценки.
    pub score: i64,
    pub status: String,
    pub text: Option<String>,
    pub episodes: i64,
    pub anime: Option<Anime>,
}

#[derive(Clone)]
pub struct Shikimori {
    http: reqwest::Client,
    cfg: ShikiConfig,
    limiter: ProviderLimiter,
}

impl Shikimori {
    pub fn new(cfg: ShikiConfig, redis: ConnectionManager, prefix: String) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(format!("{}/{}", cfg.app_name, env!("CARGO_PKG_VERSION")))
            .timeout(cfg.request_timeout)
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()?;
        let limiter = ProviderLimiter::new("shikimori", redis, prefix, cfg.rates);
        Ok(Self { http, cfg, limiter })
    }

    pub fn config(&self) -> &ShikiConfig {
        &self.cfg
    }

    pub fn limiter(&self) -> &ProviderLimiter {
        &self.limiter
    }

    /// Абсолютный URL картинки из относительного пути Shikimori.
    pub fn absolute_url(&self, path: &str) -> String {
        absolute_url(&self.cfg.base_url, path)
    }

    /// Отправляет запрос через лимитер и разбирает общие случаи: 429 (карантин), 404, 401/403 с JSON, прочие сбои.
    async fn send(
        &self,
        class: Class,
        wait: Duration,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, ShikiError> {
        self.limiter
            .acquire(class, wait)
            .await
            .map_err(ShikiError::Busy)?;
        let response = request
            .send()
            .await
            .map_err(|e| ShikiError::Unavailable(e.without_url().to_string()))?;
        let status = response.status();
        if status.as_u16() == 429 {
            let delay = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .map(Duration::from_secs)
                .unwrap_or(DEFAULT_QUARANTINE)
                .clamp(Duration::from_secs(1), Duration::from_secs(600));
            self.limiter.penalize(delay).await;
            return Err(ShikiError::RateLimited(delay));
        }
        let is_json = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("json"));
        match status.as_u16() {
            404 => return Err(ShikiError::NotFound),
            401 | 403 if is_json => return Err(ShikiError::Forbidden),
            _ => {}
        }
        if !status.is_success() || !is_json {
            // 5xx, заглушка защиты от ботов (HTML) и прочее: не наш формат, пробуем позже.
            return Err(ShikiError::Unavailable(format!("status {status}")));
        }
        Ok(response)
    }

    async fn get<T: for<'de> Deserialize<'de>>(
        &self,
        class: Class,
        wait: Duration,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, ShikiError> {
        let url = format!("{}{path}", self.cfg.base_url);
        let response = self
            .send(class, wait, self.http.get(&url).query(query))
            .await?;
        response
            .json::<T>()
            .await
            .map_err(|e| ShikiError::Unavailable(format!("bad json: {}", e.without_url())))
    }

    /// Запрос к GraphQL: тайтлы сразу с деталями (рейтинг, жанры, постер, следующая серия, `isCensored`). Один запрос заменяет
    /// список и по запросу деталей на каждый тайтл, поэтому укладывается в лимитер и в потолок времени поиска.
    pub async fn animes(
        &self,
        class: Class,
        wait: Duration,
        q: &graphql::AnimeQuery,
    ) -> Result<Vec<Anime>, ShikiError> {
        let url = format!("{}/api/graphql", self.cfg.base_url);
        let body = serde_json::json!({ "query": graphql::build_query(q) });
        let response = self
            .send(class, wait, self.http.post(&url).json(&body))
            .await?;
        let parsed: graphql::Response = response
            .json()
            .await
            .map_err(|e| ShikiError::Unavailable(format!("bad json: {}", e.without_url())))?;
        parsed.into_animes(&self.cfg.base_url)
    }

    pub async fn user_by_nickname(
        &self,
        class: Class,
        wait: Duration,
        nickname: &str,
    ) -> Result<ShikiUser, ShikiError> {
        // Ник кодируется как сегмент пути; `is_nickname=1` — искать по нику, а не по числовому id.
        let path = format!("/api/users/{}", encode_segment(nickname));
        self.get(class, wait, &path, &[("is_nickname", "1".to_string())])
            .await
    }

    /// Страница списка аниме пользователя. `censored = Some(true)` — без hentai/yaoi/yuri (для подсчёта 18+).
    pub async fn user_anime_rates(
        &self,
        class: Class,
        wait: Duration,
        user_id: i64,
        page: u32,
        limit: u32,
        censored: Option<bool>,
    ) -> Result<Vec<Rate>, ShikiError> {
        let mut query = vec![
            ("page", page.max(1).to_string()),
            ("limit", limit.clamp(1, 5000).to_string()),
        ];
        if let Some(c) = censored {
            query.push(("censored", c.to_string()));
        }
        self.get(
            class,
            wait,
            &format!("/api/users/{user_id}/anime_rates"),
            &query,
        )
        .await
    }
}

pub fn absolute_url(base: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        path.to_string()
    } else if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/{path}")
    }
}

/// Процентное кодирование сегмента пути (ник может содержать пробелы, кириллицу и т.п.).
fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(vars: &[(&str, &str)]) -> Result<ShikiConfig> {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        ShikiConfig::from_lookup(&|key| vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
    }

    #[test]
    fn defaults_stay_below_official_limits() {
        let c = cfg(&[]).unwrap();
        assert_eq!(c.base_url, "https://shikimori.io");
        assert!(c.rates.per_sec <= 5 && c.rates.rpm_api <= 90);
        assert!(c.rates.rpm_worker < c.rates.rpm_api);
        assert!(!c.hide_r_plus);
    }

    #[test]
    fn config_rejects_limits_above_the_official_ones() {
        assert!(cfg(&[("SHIKIMORI_RPS", "6")]).is_err());
        assert!(cfg(&[("SHIKIMORI_RPM_API", "91")]).is_err());
        assert!(cfg(&[("SHIKIMORI_RPS", "x")]).is_err());
        assert!(cfg(&[("CATALOG_HIDE_R_PLUS", "maybe")]).is_err());
    }

    #[test]
    fn base_url_is_normalized() {
        let c = cfg(&[("SHIKIMORI_BASE_URL", "https://shikimori.me/")]).unwrap();
        assert_eq!(c.base_url, "https://shikimori.me");
    }

    #[test]
    fn urls_are_made_absolute() {
        let base = "https://shikimori.io";
        assert_eq!(
            absolute_url(base, "/system/animes/original/21.jpg?1"),
            "https://shikimori.io/system/animes/original/21.jpg?1"
        );
        assert_eq!(
            absolute_url(base, "https://cdn.example/x.jpg"),
            "https://cdn.example/x.jpg"
        );
    }

    #[test]
    fn nicknames_are_percent_encoded() {
        assert_eq!(encode_segment("a b/c?"), "a%20b%2Fc%3F");
        assert_eq!(encode_segment("User_1-x.y"), "User_1-x.y");
        assert_eq!(encode_segment("ё"), "%D1%91");
    }
}
