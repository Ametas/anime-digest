//! Серверные сессии сайта: непрозрачный токен, состояние в Redis.
//!
//! Токен — 256 случайных бит (base64url), в браузере он лежит только в cookie `HttpOnly`. В Redis ключом служит
//! SHA-256 токена, поэтому утечка дампа Redis не даёт готовых сессий. Сессию можно отозвать сразу: по одной
//! (`revoke`) или все сессии пользователя (`revoke_all`, для этого у пользователя ведётся множество хешей).
//!
//! Срок: простой — [`IDLE_TTL_SECS`] со скользящим продлением, но не дольше [`ABSOLUTE_TTL_SECS`] с момента входа.
//! Здесь же одноразовость подписи виджета: один и тот же `hash` второй раз не принимается.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::ApiError;

/// Сессия живёт, пока ею пользуются; без обращений гаснет через 30 дней.
pub const IDLE_TTL_SECS: i64 = 30 * 86_400;
/// Предел жизни сессии независимо от активности.
pub const ABSOLUTE_TTL_SECS: i64 = 90 * 86_400;
/// Как долго помним уже использованную подпись виджета (с запасом к её сроку годности).
const SEEN_LOGIN_TTL_SECS: i64 = 600;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Session {
    #[serde(rename = "u")]
    pub user_id: i64,
    /// Нет — человек вошёл через другой сервис и Telegram не привязал.
    #[serde(rename = "t")]
    pub telegram_id: Option<i64>,
    /// Момент входа (unix-секунды): от него считается абсолютный срок.
    #[serde(rename = "c")]
    pub created_at: i64,
}

#[derive(Clone)]
pub struct SessionStore {
    redis: ConnectionManager,
    prefix: String,
    /// Пространство ключей: `web` — пользователи сайта, `admin` — администраторы (отдельные сессии с короткими сроками).
    namespace: &'static str,
    idle_ttl: i64,
    absolute_ttl: i64,
}

/// Админская сессия: простой 30 минут, предел 8 часов (`docs/web-design.md`, §6.4).
pub const ADMIN_IDLE_TTL_SECS: i64 = 30 * 60;
pub const ADMIN_ABSOLUTE_TTL_SECS: i64 = 8 * 3600;

/// 32 случайных байта в base64url без паддинга.
pub fn new_token() -> Result<String, ApiError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|e| ApiError::internal(anyhow::anyhow!("no randomness: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// SHA-256 в hex: по нему сессия лежит в Redis.
pub fn token_hash(token: &str) -> String {
    use std::fmt::Write;
    Sha256::digest(token.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

fn redis_err(err: redis::RedisError) -> ApiError {
    ApiError::internal(err)
}

impl SessionStore {
    /// Сессии пользователей сайта: простой 30 суток, предел 90.
    pub fn new(redis: ConnectionManager, prefix: String) -> Self {
        Self {
            redis,
            prefix,
            namespace: "web",
            idle_ttl: IDLE_TTL_SECS,
            absolute_ttl: ABSOLUTE_TTL_SECS,
        }
    }

    /// Сессии администраторов: свои ключи в Redis и короткие сроки. В `user_id` лежит 0, личность — `telegram_id`.
    pub fn admin(redis: ConnectionManager, prefix: String) -> Self {
        Self {
            redis,
            prefix,
            namespace: "admin",
            idle_ttl: ADMIN_IDLE_TTL_SECS,
            absolute_ttl: ADMIN_ABSOLUTE_TTL_SECS,
        }
    }

    /// Хранилище админских сессий при тех же Redis и префиксе (чтобы блокировка пользователя закрывала и их).
    pub fn admin_twin(&self) -> Self {
        Self::admin(self.redis.clone(), self.prefix.clone())
    }

    fn session_key(&self, hash: &str) -> String {
        format!("{}{}:s:{hash}", self.prefix, self.namespace)
    }

    fn user_key(&self, user_id: i64) -> String {
        format!("{}{}:u:{user_id}", self.prefix, self.namespace)
    }

    /// Создаёт сессию и возвращает токен для cookie.
    pub async fn create(&self, user_id: i64, telegram_id: Option<i64>) -> Result<String, ApiError> {
        let token = new_token()?;
        let hash = token_hash(&token);
        let session = Session {
            user_id,
            telegram_id,
            created_at: now_secs(),
        };
        let body = serde_json::to_string(&session).map_err(ApiError::internal)?;
        let user_key = self.user_key(user_id);
        let mut conn = self.redis.clone();
        redis::pipe()
            .atomic()
            .cmd("SET")
            .arg(self.session_key(&hash))
            .arg(body)
            .arg("EX")
            .arg(self.idle_ttl)
            .ignore()
            .cmd("SADD")
            .arg(&user_key)
            .arg(&hash)
            .ignore()
            .cmd("EXPIRE")
            .arg(&user_key)
            .arg(self.absolute_ttl)
            .ignore()
            .query_async::<()>(&mut conn)
            .await
            .map_err(redis_err)?;
        Ok(token)
    }

    /// Находит сессию по токену из cookie и продлевает простой. `None` — нет такой, отозвана или истекла.
    pub async fn resolve(&self, token: &str) -> Result<Option<Session>, ApiError> {
        // Токен — base64url из 43 символов; всё остальное не стоит похода в Redis.
        if token.len() != 43 {
            return Ok(None);
        }
        let key = self.session_key(&token_hash(token));
        let mut conn = self.redis.clone();
        let raw: Option<String> = redis::cmd("GET")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .map_err(redis_err)?;
        let Some(session) = raw.and_then(|r| serde_json::from_str::<Session>(&r).ok()) else {
            return Ok(None);
        };
        let age = now_secs() - session.created_at;
        if age >= self.absolute_ttl {
            let _: () = redis::cmd("DEL")
                .arg(&key)
                .query_async(&mut conn)
                .await
                .map_err(redis_err)?;
            return Ok(None);
        }
        let ttl = self.idle_ttl.min(self.absolute_ttl - age);
        let _: () = redis::cmd("EXPIRE")
            .arg(&key)
            .arg(ttl)
            .query_async(&mut conn)
            .await
            .map_err(redis_err)?;
        Ok(Some(session))
    }

    /// Отзывает одну сессию (выход).
    /// Есть ли живая сессия с этим токеном — без продления простоя (для страниц, которые только спрашивают состояние).
    pub async fn peek(&self, token: &str) -> Result<Option<Session>, ApiError> {
        if token.len() != 43 {
            return Ok(None);
        }
        let mut conn = self.redis.clone();
        let raw: Option<String> = redis::cmd("GET")
            .arg(self.session_key(&token_hash(token)))
            .query_async(&mut conn)
            .await
            .map_err(redis_err)?;
        Ok(raw
            .and_then(|r| serde_json::from_str::<Session>(&r).ok())
            .filter(|s| now_secs() - s.created_at < self.absolute_ttl))
    }

    pub async fn revoke(&self, token: &str) -> Result<(), ApiError> {
        let hash = token_hash(token);
        let key = self.session_key(&hash);
        let mut conn = self.redis.clone();
        let raw: Option<String> = redis::cmd("GET")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .map_err(redis_err)?;
        let mut pipe = redis::pipe();
        pipe.atomic().cmd("DEL").arg(&key).ignore();
        if let Some(session) = raw.and_then(|r| serde_json::from_str::<Session>(&r).ok()) {
            pipe.cmd("SREM")
                .arg(self.user_key(session.user_id))
                .arg(&hash)
                .ignore();
        }
        pipe.query_async::<()>(&mut conn).await.map_err(redis_err)
    }

    /// Отзывает все сессии пользователя; возвращает, сколько их было.
    pub async fn revoke_all(&self, user_id: i64) -> Result<usize, ApiError> {
        let user_key = self.user_key(user_id);
        let mut conn = self.redis.clone();
        let hashes: Vec<String> = redis::cmd("SMEMBERS")
            .arg(&user_key)
            .query_async(&mut conn)
            .await
            .map_err(redis_err)?;
        let mut pipe = redis::pipe();
        pipe.atomic();
        for hash in &hashes {
            pipe.cmd("DEL").arg(self.session_key(hash)).ignore();
        }
        pipe.cmd("DEL").arg(&user_key).ignore();
        pipe.query_async::<()>(&mut conn).await.map_err(redis_err)?;
        Ok(hashes.len())
    }

    /// Запоминает подпись виджета: `true` — первый раз, `false` — уже предъявлялась (повтор отклоняем).
    pub async fn mark_login_seen(&self, login_hash: &str) -> Result<bool, ApiError> {
        let mut conn = self.redis.clone();
        let set: Option<String> = redis::cmd("SET")
            .arg(format!(
                "{}{}:login-seen:{login_hash}",
                self.prefix, self.namespace
            ))
            .arg(1)
            .arg("NX")
            .arg("EX")
            .arg(SEEN_LOGIN_TTL_SECS)
            .query_async(&mut conn)
            .await
            .map_err(redis_err)?;
        Ok(set.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_unique_and_hashed_for_storage() {
        let a = new_token().unwrap();
        let b = new_token().unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len(), 43, "256 бит в base64url без паддинга");
        assert!(
            a.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        );
        let h = token_hash(&a);
        assert_eq!(h.len(), 64);
        assert!(!h.contains(&a), "в Redis не должен лежать сам токен");
        assert_eq!(h, token_hash(&a));
    }
}
