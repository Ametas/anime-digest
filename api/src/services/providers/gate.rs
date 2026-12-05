//! Шлюз запросов к одному источнику: лимитер, выключатель, повторы и здоровье. Один на провайдера, общий для API и воркера:
//! всё состояние (скользящий журнал, карантин 429, выключатель, счётчики) лежит в Redis, поэтому процессы видят одно и то же.
//!
//! Порядок запроса: выключатель разрешает → лимитер выдаёт слот → запрос. Ответ 429 ставит общий карантин на `Retry-After`;
//! 5xx и сетевые сбои считаются отказами выключателя и повторяются. Фоновый запрос повторяется с нарастающей паузой; запрос, который ждёт человек,
//! делает несколько коротких попыток (таймаут каждой мал, общий бюджет меньше таймаута клиента бота) и только потом сообщает «источник недоступен»:
//! случайный сбой источника не должен доходить до пользователя. После `failures` отказов за окно выключатель размыкается на `open_for`,
//! затем пропускает пробные запросы, и первый же отказ размыкает его снова.

use std::time::Duration;

use chrono::{DateTime, TimeZone, Utc};
use redis::{Script, aio::ConnectionManager};
use serde::Serialize;
use utoipa::ToSchema;

use super::{
    ProviderError,
    limiter::{Class, ProviderLimiter, Rates},
};

#[derive(Debug, Clone, Copy)]
pub struct BreakerConfig {
    /// Сколько отказов за `window` размыкают выключатель.
    pub failures: u32,
    pub window: Duration,
    /// Сколько выключатель остаётся разомкнутым.
    pub open_for: Duration,
}

impl Default for BreakerConfig {
    fn default() -> Self {
        Self {
            failures: 5,
            window: Duration::from_secs(60),
            open_for: Duration::from_secs(60),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GateConfig {
    pub rates: Rates,
    pub breaker: BreakerConfig,
    /// Повторы фоновых запросов при 5xx и сетевых сбоях (не считая первой попытки).
    pub retries: u32,
    pub timeout: Duration,
    /// Общий бюджет запроса, который ждёт человек (интерактивный класс), вместе с ожиданием слота и повторами: меньше таймаута клиента бота,
    /// чтобы ответ «источник недоступен» успевал дойти до пользователя, а не обрывался таймаутом на стороне бота.
    pub api_timeout: Duration,
    /// Сколько попыток делает такой запрос (первая и повторы) при таймауте, сетевом сбое или 5xx; укладывается в `api_timeout`.
    pub api_attempts: u32,
    /// Таймаут одной такой попытки: короткий, чтобы зависшее соединение быстро сменилось повтором.
    pub api_attempt_timeout: Duration,
    /// Пауза после 429 без `Retry-After`.
    pub default_quarantine: Duration,
}

impl GateConfig {
    pub fn new(rates: Rates) -> Self {
        Self {
            rates,
            breaker: BreakerConfig::default(),
            retries: 2,
            timeout: Duration::from_secs(10),
            api_timeout: Duration::from_secs(8),
            api_attempts: 3,
            api_attempt_timeout: Duration::from_millis(2500),
            default_quarantine: Duration::from_secs(30),
        }
    }
}

/// Меньше этого на попытку не остаётся смысла: источник не успеет ответить.
const MIN_ATTEMPT: Duration = Duration::from_millis(400);

const FAILURE_SCRIPT: &str = r#"
local probing = redis.call('EXISTS', KEYS[3]) == 1
local n = redis.call('INCR', KEYS[1])
if n == 1 then redis.call('PEXPIRE', KEYS[1], ARGV[2]) end
if probing or n >= tonumber(ARGV[1]) then
  redis.call('SET', KEYS[2], 1, 'PX', ARGV[3])
  redis.call('SET', KEYS[3], 1, 'PX', tonumber(ARGV[3]) + tonumber(ARGV[2]))
  redis.call('DEL', KEYS[1])
  return 1
end
return 0
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

/// Видимое состояние источника: для эндпоинта админки и строк лога.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProviderHealth {
    pub provider: String,
    pub breaker: BreakerState,
    /// Через сколько секунд выключатель перейдёт в пробный режим.
    pub breaker_open_secs: Option<u64>,
    /// Сколько секунд источник ещё «молчит» после ответа 429.
    pub quarantine_secs: Option<u64>,
    pub last_ok_at: Option<DateTime<Utc>>,
    pub last_error_at: Option<DateTime<Utc>>,
    /// Последняя ошибка (коротко, без адресов и секретов).
    pub last_error: Option<String>,
    pub ok_count: u64,
    pub error_count: u64,
    pub opened_count: u64,
    /// Отправленные запросы по дням (последние 7, новые первыми): сколько от воркера и сколько от пользователей. Видно, кто и сколько тратит из лимита.
    pub calls_by_day: Vec<DayCalls>,
}

/// Запросы к источнику за один день (UTC).
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct DayCalls {
    /// Дата `YYYY-MM-DD`.
    pub day: String,
    /// Фоновая синхронизация и импорт.
    pub worker: u64,
    /// Запросы, на которые ждёт пользователь (поиск, карточка, франшиза).
    pub api: u64,
}

/// Сколько дней хранится счётчик запросов по дням.
const CALLS_KEEP_DAYS: i64 = 10;
/// Сколько дней показывает здоровье.
const CALLS_SHOW_DAYS: i64 = 7;

#[derive(Clone)]
pub struct Gate {
    code: String,
    redis: ConnectionManager,
    prefix: String,
    limiter: ProviderLimiter,
    cfg: GateConfig,
    script: std::sync::Arc<Script>,
}

fn clip(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).collect();
    s.chars().take(160).collect()
}

impl Gate {
    pub fn new(code: &str, redis: ConnectionManager, prefix: String, cfg: GateConfig) -> Self {
        Self {
            code: code.to_string(),
            limiter: ProviderLimiter::new(code, redis.clone(), prefix.clone(), cfg.rates),
            redis,
            prefix,
            cfg,
            script: std::sync::Arc::new(Script::new(FAILURE_SCRIPT)),
        }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn config(&self) -> &GateConfig {
        &self.cfg
    }

    pub fn limiter(&self) -> &ProviderLimiter {
        &self.limiter
    }

    fn key(&self, name: &str) -> String {
        format!("{}prov:{}:{name}", self.prefix, self.code)
    }

    fn calls_key(&self, day: &chrono::NaiveDate) -> String {
        self.key(&format!("calls:{}", day.format("%Y%m%d")))
    }

    /// Считает отправленный запрос: за сегодня, отдельно воркер и пользователи. Сбой счётчика на запрос не влияет.
    async fn count_call(&self, class: Class) {
        let key = self.calls_key(&Utc::now().date_naive());
        let field = if class == Class::Api { "api" } else { "worker" };
        let mut conn = self.redis.clone();
        let _: redis::RedisResult<()> = redis::pipe()
            .hincr(&key, field, 1)
            .ignore()
            .expire(&key, CALLS_KEEP_DAYS * 86_400)
            .ignore()
            .query_async(&mut conn)
            .await;
    }

    /// Выключатель: `Ok`, если запрос разрешён; иначе сколько ждать.
    async fn breaker_allows(&self) -> Result<(), Duration> {
        let mut conn = self.redis.clone();
        let ttl: redis::RedisResult<i64> = redis::cmd("PTTL")
            .arg(self.key("open"))
            .query_async(&mut conn)
            .await;
        match ttl {
            Ok(ms) if ms > 0 => Err(Duration::from_millis(ms as u64)),
            _ => Ok(()),
        }
    }

    /// Успешный ответ источника: выключатель сбрасывается, счётчик растёт.
    pub async fn report_success(&self) {
        let mut conn = self.redis.clone();
        let now = Utc::now().timestamp_millis();
        let result: redis::RedisResult<()> = redis::pipe()
            .del(self.key("fail"))
            .del(self.key("probe"))
            .hset(self.key("health"), "last_ok_ms", now)
            .hincr(self.key("health"), "ok_count", 1)
            .query_async(&mut conn)
            .await;
        if let Err(err) = result {
            tracing::warn!(provider = %self.code, error = %err, "cannot record provider success");
        }
    }

    /// Отказ источника (5xx, сеть, неразборчивый ответ): может разомкнуть выключатель.
    pub async fn report_failure(&self, error: &str) {
        let mut conn = self.redis.clone();
        let opened: redis::RedisResult<i64> = self
            .script
            .key(self.key("fail"))
            .key(self.key("open"))
            .key(self.key("probe"))
            .arg(self.cfg.breaker.failures)
            .arg(self.cfg.breaker.window.as_millis() as u64)
            .arg(self.cfg.breaker.open_for.as_millis() as u64)
            .invoke_async(&mut conn)
            .await;
        let opened = opened.unwrap_or(0) == 1;
        let now = Utc::now().timestamp_millis();
        let mut pipe = redis::pipe();
        pipe.hset(self.key("health"), "last_err_ms", now)
            .hset(self.key("health"), "last_error", clip(error))
            .hincr(self.key("health"), "error_count", 1);
        if opened {
            pipe.hincr(self.key("health"), "opened_count", 1);
        }
        let _: redis::RedisResult<()> = pipe.query_async(&mut conn).await;
        if opened {
            tracing::warn!(provider = %self.code, error = %clip(error), open_secs = self.cfg.breaker.open_for.as_secs(), "provider circuit breaker opened");
        }
    }

    /// Отправляет запрос через выключатель и лимитер. `build` вызывается на каждую попытку (запрос нельзя отправить дважды).
    /// Возвращает ответ с любым статусом кроме 429 и 5xx: 2xx/3xx/4xx разбирает адаптер (у каждого источника свои коды).
    pub async fn execute(
        &self,
        class: Class,
        wait: Duration,
        build: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, ProviderError> {
        let interactive = class == Class::Api;
        let attempts = if interactive {
            self.cfg.api_attempts.max(1)
        } else {
            1 + self.cfg.retries
        };
        let deadline = tokio::time::Instant::now() + self.cfg.api_timeout;
        let left = || deadline.saturating_duration_since(tokio::time::Instant::now());
        let mut last = String::new();
        for attempt in 0..attempts {
            if let Err(left) = self.breaker_allows().await {
                return Err(ProviderError::BreakerOpen(left));
            }
            // человек ждёт не дольше бюджета: и слот, и сама попытка укладываются в остаток
            let slot_wait = if interactive { wait.min(left()) } else { wait };
            self.limiter
                .acquire(class, slot_wait)
                .await
                .map_err(ProviderError::Busy)?;
            let timeout = if interactive {
                self.cfg
                    .api_attempt_timeout
                    .min(self.cfg.timeout)
                    .min(left().max(MIN_ATTEMPT))
            } else {
                self.cfg.timeout
            };
            self.count_call(class).await;
            match build().timeout(timeout).send().await {
                Err(e) => {
                    last = e.without_url().to_string();
                    self.report_failure(&last).await;
                }
                Ok(response) => {
                    let status = response.status();
                    if status.as_u16() == 429 {
                        let delay = response
                            .headers()
                            .get(reqwest::header::RETRY_AFTER)
                            .and_then(|v| v.to_str().ok())
                            .and_then(|v| v.trim().parse::<u64>().ok())
                            .map(Duration::from_secs)
                            .unwrap_or(self.cfg.default_quarantine)
                            .clamp(Duration::from_secs(1), Duration::from_secs(600));
                        self.limiter.penalize(delay).await;
                        let mut conn = self.redis.clone();
                        let _: redis::RedisResult<()> = redis::pipe()
                            .hset(
                                self.key("health"),
                                "last_err_ms",
                                Utc::now().timestamp_millis(),
                            )
                            .hset(self.key("health"), "last_error", "429 too many requests")
                            .hincr(self.key("health"), "error_count", 1)
                            .query_async(&mut conn)
                            .await;
                        return Err(ProviderError::RateLimited(delay));
                    }
                    if status.is_server_error() {
                        last = format!("status {status}");
                        self.report_failure(&last).await;
                    } else {
                        // Тело читается здесь же, в границах попытки: источник, который прислал заголовки и завис на теле, — такой же сбой,
                        // как таймаут, и повторяется так же. Адаптеры получают готовый ответ и разбирают его как раньше.
                        match buffered(response).await {
                            Ok(response) => {
                                self.report_success().await;
                                return Ok(response);
                            }
                            Err(e) => {
                                last = e;
                                self.report_failure(&last).await;
                            }
                        }
                    }
                }
            }
            if attempt + 1 < attempts {
                let pause = retry_backoff(attempt);
                // пользователю повтор, который не уложится в бюджет, не нужен: честнее сразу ответить «недоступен»
                if interactive && left() < pause + MIN_ATTEMPT {
                    break;
                }
                tokio::time::sleep(pause).await;
            }
        }
        Err(ProviderError::Unavailable(last))
    }

    pub async fn health(&self) -> ProviderHealth {
        let mut conn = self.redis.clone();
        let (open_ms, probe_ms): (i64, i64) = redis::pipe()
            .cmd("PTTL")
            .arg(self.key("open"))
            .cmd("PTTL")
            .arg(self.key("probe"))
            .query_async(&mut conn)
            .await
            .unwrap_or((-2, -2));
        let h: std::collections::HashMap<String, String> = redis::cmd("HGETALL")
            .arg(self.key("health"))
            .query_async(&mut conn)
            .await
            .unwrap_or_default();
        let ts = |k: &str| {
            h.get(k)
                .and_then(|v| v.parse::<i64>().ok())
                .and_then(|ms| Utc.timestamp_millis_opt(ms).single())
        };
        let num = |k: &str| h.get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let today = Utc::now().date_naive();
        let mut pipe = redis::pipe();
        let days: Vec<chrono::NaiveDate> = (0..CALLS_SHOW_DAYS)
            .map(|i| today - chrono::Duration::days(i))
            .collect();
        for d in &days {
            pipe.cmd("HGETALL").arg(self.calls_key(d));
        }
        let per_day: Vec<std::collections::HashMap<String, u64>> =
            pipe.query_async(&mut conn).await.unwrap_or_default();
        let calls_by_day = days
            .iter()
            .zip(per_day)
            .map(|(d, h)| DayCalls {
                day: d.format("%Y-%m-%d").to_string(),
                worker: h.get("worker").copied().unwrap_or(0),
                api: h.get("api").copied().unwrap_or(0),
            })
            .collect();
        let breaker = if open_ms > 0 {
            BreakerState::Open
        } else if probe_ms > 0 {
            BreakerState::HalfOpen
        } else {
            BreakerState::Closed
        };
        ProviderHealth {
            provider: self.code.clone(),
            breaker,
            breaker_open_secs: (open_ms > 0).then(|| (open_ms as u64).div_ceil(1000)),
            quarantine_secs: self
                .limiter
                .quarantine_left()
                .await
                .map(|d| d.as_secs().max(1)),
            last_ok_at: ts("last_ok_ms"),
            last_error_at: ts("last_err_ms"),
            last_error: h.get("last_error").cloned(),
            ok_count: num("ok_count"),
            error_count: num("error_count"),
            opened_count: num("opened_count"),
            calls_by_day,
        }
    }
}

/// Ответ с уже прочитанным телом (то же состояние, тот же статус и заголовки): чтение тела укладывается в таймаут попытки.
async fn buffered(response: reqwest::Response) -> Result<reqwest::Response, String> {
    let (status, version, headers) = (
        response.status(),
        response.version(),
        response.headers().clone(),
    );
    let body = response
        .bytes()
        .await
        .map_err(|e| format!("read body: {}", e.without_url()))?;
    let mut rebuilt = axum::http::Response::new(body);
    *rebuilt.status_mut() = status;
    *rebuilt.version_mut() = version;
    *rebuilt.headers_mut() = headers;
    Ok(reqwest::Response::from(rebuilt))
}

/// Пауза между повторами: 0,5 с, 1 с, 2 с … плюс до 25% случайной добавки (джиттер), чтобы воркеры не бились синхронно.
pub fn retry_backoff(attempt: u32) -> Duration {
    let base = 500u64 << attempt.min(6);
    let jitter = uuid::Uuid::new_v4().as_u128() as u64 % (base / 4 + 1);
    Duration::from_millis(base + jitter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_has_bounded_jitter() {
        for attempt in 0..5 {
            let d = retry_backoff(attempt);
            let base = Duration::from_millis(500 << attempt);
            assert!(
                d >= base && d <= base + base / 4 + Duration::from_millis(1),
                "{attempt}: {d:?}"
            );
        }
        assert!(
            retry_backoff(30) <= Duration::from_secs(41),
            "рост ограничен"
        );
    }

    #[test]
    fn health_errors_are_clipped_and_stripped_of_control_characters() {
        let s = clip(&format!("bad\n{}\u{7}", "x".repeat(400)));
        assert!(s.chars().count() <= 160 && !s.contains('\n') && !s.contains('\u{7}'));
    }
}
