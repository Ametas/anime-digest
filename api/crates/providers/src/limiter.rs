//! Общий лимитер запросов к источникам для API и воркера. Состояние в Redis, поэтому лимит один на все экземпляры; у каждого провайдера свои ключи.
//!
//! Пример: у Shikimori по документации 5 запросов в секунду и 90 в минуту; мы держимся ниже (по умолчанию 3 и 60) и делим запас:
//! воркер упирается в свой порог за минуту ([`Class::Worker`], 45), интерактивный поиск API — в общий ([`Class::Api`], 60),
//! поэтому фоновая синхронизация не может съесть всю минуту у пользователя, ждущего поиска.
//!
//! Алгоритм — скользящий журнал: `ZSET` времён запросов за последние 60 с. Проверка и запись — один Lua-скрипт (атомарно),
//! время берётся у Redis (`TIME`), а не у клиентов, поэтому часы экземпляров не расходятся. После ответа 429 ключ-карантин
//! останавливает все экземпляры на время `Retry-After`.

use std::time::Duration;

use redis::{Script, aio::ConnectionManager};

/// Кто просит слот: у классов разный порог за минуту.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Фоновая синхронизация и импорт.
    Worker,
    /// Запрос, на который ждёт пользователь.
    Api,
}

/// Слот не получен за отведённое время.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy {
    /// Через сколько стоит повторить.
    pub retry_after: Duration,
}

#[derive(Debug, Clone, Copy)]
pub struct Rates {
    pub per_sec: u32,
    pub rpm_worker: u32,
    pub rpm_api: u32,
}

const SCRIPT: &str = r#"
local t = redis.call('TIME')
local now = tonumber(t[1]) * 1000 + math.floor(tonumber(t[2]) / 1000)
local ttl = redis.call('PTTL', KEYS[2])
if ttl > 0 then return ttl end
redis.call('ZREMRANGEBYSCORE', KEYS[1], '-inf', now - 60000)
local per_sec = tonumber(ARGV[1])
local per_min = tonumber(ARGV[2])
local minute = redis.call('ZCARD', KEYS[1])
if minute >= per_min then
  local oldest = redis.call('ZRANGE', KEYS[1], 0, 0, 'WITHSCORES')
  return math.max(1, tonumber(oldest[2]) + 60000 - now + 1)
end
local recent = redis.call('ZRANGEBYSCORE', KEYS[1], now - 999, '+inf', 'WITHSCORES', 'LIMIT', 0, per_sec)
if #recent / 2 >= per_sec then
  return math.max(1, tonumber(recent[2]) + 1000 - now + 1)
end
redis.call('ZADD', KEYS[1], now, now .. '-' .. ARGV[3])
redis.call('PEXPIRE', KEYS[1], 61000)
return 0
"#;

/// Сколько раз спрашиваем Redis, если он не ответил. Клиент ждёт ответа полсекунды, и одна заминка под нагрузкой обрывала бы фоновый обход на середине.
const REDIS_TRIES: u32 = 3;
const REDIS_PAUSE: Duration = Duration::from_millis(200);

#[derive(Clone)]
pub struct ProviderLimiter {
    redis: ConnectionManager,
    prefix: String,
    code: String,
    rates: Rates,
    script: std::sync::Arc<Script>,
}

impl ProviderLimiter {
    pub fn new(code: &str, redis: ConnectionManager, prefix: String, rates: Rates) -> Self {
        Self {
            redis,
            prefix,
            code: code.to_string(),
            rates,
            script: std::sync::Arc::new(Script::new(SCRIPT)),
        }
    }

    fn log_key(&self) -> String {
        format!("{}prov:{}:log", self.prefix, self.code)
    }

    fn block_key(&self) -> String {
        format!("{}prov:{}:block", self.prefix, self.code)
    }

    /// Одна попытка: 0 — слот получен, иначе сколько миллисекунд ждать.
    async fn try_once(&self, class: Class) -> redis::RedisResult<u64> {
        let cap = match class {
            Class::Worker => self.rates.rpm_worker,
            Class::Api => self.rates.rpm_api,
        };
        let mut conn = self.redis.clone();
        self.script
            .key(self.log_key())
            .key(self.block_key())
            .arg(self.rates.per_sec)
            .arg(cap)
            .arg(uuid::Uuid::new_v4().simple().to_string())
            .invoke_async(&mut conn)
            .await
    }

    /// Ждёт слот не дольше `max_wait`. Redis не ответил и со второго раза, и с третьего — считаем, что слота нет (лучше не ходить к источнику без лимитера).
    pub async fn acquire(&self, class: Class, max_wait: Duration) -> Result<(), Busy> {
        let started = std::time::Instant::now();
        let mut failed = 0;
        loop {
            let wait = match self.try_once(class).await {
                Ok(0) => return Ok(()),
                Ok(ms) => Duration::from_millis(ms),
                Err(err) => {
                    tracing::warn!(provider = %self.code, error = %err, "provider limiter unavailable");
                    failed += 1;
                    if failed == REDIS_TRIES || started.elapsed() >= max_wait {
                        return Err(Busy {
                            retry_after: Duration::from_secs(5),
                        });
                    }
                    REDIS_PAUSE
                }
            };
            if started.elapsed() + wait > max_wait {
                return Err(Busy { retry_after: wait });
            }
            tokio::time::sleep(wait).await;
        }
    }

    /// Ответ 429: все экземпляры молчат `delay`.
    pub async fn penalize(&self, delay: Duration) {
        let mut conn = self.redis.clone();
        let result: redis::RedisResult<()> = redis::cmd("SET")
            .arg(self.block_key())
            .arg(1)
            .arg("PX")
            .arg(delay.as_millis() as u64)
            .query_async(&mut conn)
            .await;
        if let Err(err) = result {
            tracing::warn!(provider = %self.code, error = %err, "cannot set provider quarantine");
        }
    }

    /// Сколько ещё источник «молчит» после 429 (для здоровья); `None` — карантина нет.
    pub async fn quarantine_left(&self) -> Option<Duration> {
        let mut conn = self.redis.clone();
        let ms: redis::RedisResult<i64> = redis::cmd("PTTL")
            .arg(self.block_key())
            .query_async(&mut conn)
            .await;
        match ms {
            Ok(ms) if ms > 0 => Some(Duration::from_millis(ms as u64)),
            _ => None,
        }
    }
}
