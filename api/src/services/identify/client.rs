//! Клиент поискового сервиса (trace.moe): кадр уходит одним запросом, ответ — найденные сцены с серией, временем и совпадением. Сервис без ключа пускает один
//! запрос одновременно (иначе `402`), поэтому запросы идут по очереди через замок в Redis. Кадр сервис не хранит (условия: `docs/sources-policy.md`).

use std::{sync::OnceLock, time::Duration};

use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::config::IdentifyConfig;
use crate::error::ApiError;

/// Сколько ждём освобождения замка, прежде чем отказать «повторите позже»: при очереди из нескольких запросов каждый занимает сервис секунды.
const LOCK_WAIT: Duration = Duration::from_secs(12);
const LOCK_POLL: Duration = Duration::from_millis(200);
/// Замок сам истекает, если процесс упал, не отпустив его.
const LOCK_TTL_MS: u64 = 45_000;

/// Одна найденная сцена.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RawHit {
    /// Идентификатор MAL (он же Shikimori); без него тайтл в каталоге не найти.
    pub mal_id: Option<i64>,
    pub native: Option<String>,
    pub romaji: Option<String>,
    pub adult: bool,
    /// Серия как текст (в ответе бывает числом, строкой или пустой).
    pub episode: Option<String>,
    /// Секунда начала сцены.
    pub at_seconds: Option<f64>,
    pub similarity: f64,
}

fn http(timeout: u64) -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout))
            .user_agent("anime-hub")
            .build()
            .expect("http client")
    })
}

fn episode_text(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => n.as_f64().map(|f| {
            if f.fract() == 0.0 {
                format!("{}", f as i64)
            } else {
                f.to_string()
            }
        }),
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Array(items) => items.first().and_then(episode_text),
        _ => None,
    }
}

/// Разбор ответа сервиса (`result[]` с `anilistInfo`); записи без совпадения или с мусором пропускаются.
pub fn parse_hits(body: &Value) -> Vec<RawHit> {
    body.get("result")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let similarity = r.get("similarity").and_then(Value::as_f64)?;
            let info = r.get("anilist").filter(|a| a.is_object());
            let title = |key: &str| {
                info.and_then(|a| a.get("title"))
                    .and_then(|t| t.get(key))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            };
            Some(RawHit {
                mal_id: info.and_then(|a| a.get("idMal")).and_then(Value::as_i64),
                native: title("native"),
                romaji: title("romaji"),
                adult: info
                    .and_then(|a| a.get("isAdult"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                episode: r.get("episode").and_then(episode_text),
                at_seconds: r.get("from").and_then(Value::as_f64),
                similarity,
            })
        })
        .collect()
}

/// Берёт замок на запрос к сервису; `Err` — очередь не дождались.
async fn lock(redis: &ConnectionManager, prefix: &str) -> Result<(String, String), ApiError> {
    let key = format!("{prefix}identify:lock");
    let token = format!("{:x}", rand_token());
    let mut conn = redis.clone();
    let deadline = tokio::time::Instant::now() + LOCK_WAIT;
    loop {
        let got: redis::RedisResult<Option<String>> = redis::cmd("SET")
            .arg(&key)
            .arg(&token)
            .arg("NX")
            .arg("PX")
            .arg(LOCK_TTL_MS)
            .query_async(&mut conn)
            .await;
        match got {
            Ok(Some(_)) => return Ok((key, token)),
            // Redis недоступен: замок не держим, сервис сам откажет лишним запросам
            Err(_) => return Ok((key, token)),
            Ok(None) => {}
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(ApiError::RateLimited {
                retry_after_secs: 5,
            });
        }
        tokio::time::sleep(LOCK_POLL).await;
    }
}

fn rand_token() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    nanos ^ (u128::from(std::process::id()) << 96)
}

async fn unlock(redis: &ConnectionManager, key: &str, token: &str) {
    const SCRIPT: &str = "if redis.call('GET', KEYS[1]) == ARGV[1] then return redis.call('DEL', KEYS[1]) end return 0";
    let mut conn = redis.clone();
    let _: redis::RedisResult<i64> = redis::Script::new(SCRIPT)
        .key(key)
        .arg(token)
        .invoke_async(&mut conn)
        .await;
}

/// Ищет сцену по кадру. `402` и `429` сервиса (квота, параллельный запрос) — «повторите позже», остальные сбои — ошибка источника.
pub async fn search(
    cfg: &IdentifyConfig,
    redis: &ConnectionManager,
    prefix: &str,
    image: Vec<u8>,
    content_type: &'static str,
) -> Result<Vec<RawHit>, ApiError> {
    let (key, token) = lock(redis, prefix).await?;
    let mut req = http(cfg.timeout_secs)
        .post(format!("{}/search?anilistInfo", cfg.base_url))
        .timeout(Duration::from_secs(cfg.timeout_secs))
        .header("content-type", content_type)
        .body(image);
    if let Some(k) = &cfg.api_key {
        req = req.header("x-trace-key", k);
    }
    let res = req.send().await;
    unlock(redis, &key, &token).await;
    let res = res.map_err(|e| {
        tracing::warn!(error = %e, "identify: the search service is unreachable");
        ApiError::SourceUnavailable("the search service is not answering".into())
    })?;
    match res.status().as_u16() {
        200 => {}
        402 | 429 | 503 => {
            return Err(ApiError::RateLimited {
                retry_after_secs: 30,
            });
        }
        code => {
            tracing::warn!(status = code, "identify: the search service refused");
            return Err(ApiError::SourceUnavailable(format!(
                "the search service answered {code}"
            )));
        }
    }
    let body: Value = res.json().await.map_err(|e| {
        tracing::warn!(error = %e, "identify: unreadable answer");
        ApiError::SourceUnavailable("unreadable answer of the search service".into())
    })?;
    if body
        .get("error")
        .and_then(Value::as_str)
        .is_some_and(|e| !e.is_empty())
    {
        return Err(ApiError::SourceUnavailable(
            "the search service reported an error".into(),
        ));
    }
    Ok(parse_hits(&body))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn hits_are_read_with_numbers_strings_and_missing_fields() {
        let body = json!({"error": "", "result": [
            {"anilist": {"id": 1, "idMal": 63053, "title": {"native": "恐怖", "romaji": "Kyoufu"}, "isAdult": false}, "episode": 10, "from": 514.5, "similarity": 0.988},
            {"anilist": {"id": 2, "idMal": null, "title": {"romaji": "OVA thing"}, "isAdult": true}, "episode": "OVA", "similarity": 0.9},
            {"anilist": 3, "episode": null, "similarity": 0.5},
            {"anilist": {"id": 4}, "episode": [7, 8], "from": 12.0},
        ]});
        let hits = parse_hits(&body);
        assert_eq!(hits.len(), 3, "запись без совпадения пропущена");
        assert_eq!(
            (
                hits[0].mal_id,
                hits[0].episode.as_deref(),
                hits[0].at_seconds
            ),
            (Some(63053), Some("10"), Some(514.5))
        );
        assert!(
            hits[1].adult && hits[1].episode.as_deref() == Some("OVA") && hits[1].mal_id.is_none()
        );
        assert_eq!((hits[2].mal_id, hits[2].episode.as_deref()), (None, None));
    }
}
