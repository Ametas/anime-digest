//! Passkey администраторов: список, добавление, удаление, учёт использования (`hub.admin_passkeys`, миграция 0031).
//! Сама криптография — в [`crate::auth::webauthn`]; здесь только хранение и аудит. Роль администратора таблица не задаёт.

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::events;
use crate::error::ApiError;

/// Сколько ключей может держать один администратор: хватает на ноутбук, телефон и запасной токен.
pub const MAX_PER_ADMIN: i64 = 10;

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct PasskeyView {
    pub id: i64,
    pub name: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub last_used_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Сохранённый ключ для проверки входа.
#[derive(Debug, sqlx::FromRow)]
pub struct StoredKey {
    pub id: i64,
    pub public_key: Vec<u8>,
    pub sign_count: i64,
}

pub async fn count(db: &PgPool, telegram_id: i64) -> Result<i64, ApiError> {
    Ok(
        sqlx::query_scalar("select count(*) from hub.admin_passkeys where telegram_id = $1")
            .bind(telegram_id)
            .fetch_one(db)
            .await?,
    )
}

pub async fn list(db: &PgPool, telegram_id: i64) -> Result<Vec<PasskeyView>, ApiError> {
    Ok(sqlx::query_as(
        "select id, name, created_at, last_used_at from hub.admin_passkeys
         where telegram_id = $1 order by id",
    )
    .bind(telegram_id)
    .fetch_all(db)
    .await?)
}

/// Идентификаторы ключей администратора (для `allowCredentials` и `excludeCredentials`).
pub async fn credential_ids(db: &PgPool, telegram_id: i64) -> Result<Vec<Vec<u8>>, ApiError> {
    Ok(sqlx::query_scalar(
        "select credential_id from hub.admin_passkeys where telegram_id = $1 order by id",
    )
    .bind(telegram_id)
    .fetch_all(db)
    .await?)
}

/// Ключ этого администратора по идентификатору учётных данных; чужой ключ не находится.
pub async fn find(
    db: &PgPool,
    telegram_id: i64,
    credential_id: &[u8],
) -> Result<Option<StoredKey>, ApiError> {
    Ok(sqlx::query_as(
        "select id, public_key, sign_count from hub.admin_passkeys
         where telegram_id = $1 and credential_id = $2",
    )
    .bind(telegram_id)
    .bind(credential_id)
    .fetch_optional(db)
    .await?)
}

/// Запоминает успешное использование: новый счётчик и время.
pub async fn touch(db: &PgPool, id: i64, sign_count: u32) -> Result<(), ApiError> {
    sqlx::query(
        "update hub.admin_passkeys set sign_count = $2, last_used_at = now() where id = $1",
    )
    .bind(id)
    .bind(i64::from(sign_count))
    .execute(db)
    .await?;
    Ok(())
}

fn clean_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    let len = name.chars().count();
    if !(1..=64).contains(&len) || name.chars().any(char::is_control) {
        return Err(ApiError::invalid("name must be 1-64 characters"));
    }
    Ok(name.to_string())
}

/// Добавляет ключ. Лимит и повтор идентификатора — `409`; действие пишется в аудит.
pub async fn add(
    db: &PgPool,
    actor: &str,
    telegram_id: i64,
    name: &str,
    credential_id: &[u8],
    public_key: &[u8],
    sign_count: u32,
) -> Result<PasskeyView, ApiError> {
    let name = clean_name(name)?;
    let mut tx = db.begin().await?;
    // Лимит считаем под блокировкой администратора: два одновременных запроса не обойдут его.
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(telegram_id)
        .execute(&mut *tx)
        .await?;
    let have: i64 =
        sqlx::query_scalar("select count(*) from hub.admin_passkeys where telegram_id = $1")
            .bind(telegram_id)
            .fetch_one(&mut *tx)
            .await?;
    if have >= MAX_PER_ADMIN {
        return Err(ApiError::Conflict(format!(
            "at most {MAX_PER_ADMIN} passkeys per admin"
        )));
    }
    let inserted: Option<PasskeyView> = sqlx::query_as(
        "insert into hub.admin_passkeys (telegram_id, credential_id, public_key, sign_count, name)
         values ($1, $2, $3, $4, $5)
         on conflict (credential_id) do nothing
         returning id, name, created_at, last_used_at",
    )
    .bind(telegram_id)
    .bind(credential_id)
    .bind(public_key)
    .bind(i64::from(sign_count))
    .bind(&name)
    .fetch_optional(&mut *tx)
    .await?;
    let view =
        inserted.ok_or_else(|| ApiError::Conflict("this passkey is already registered".into()))?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "passkey.add",
        "passkey",
        &view.id.to_string(),
        None,
        Some(serde_json::json!({ "telegram_id": telegram_id, "name": view.name })),
    )
    .await?;
    tx.commit().await?;
    Ok(view)
}

/// Удаляет свой ключ. Чужой или несуществующий — `404`. Повторное удаление не ошибка только для аудита: строки уже нет.
pub async fn remove(db: &PgPool, actor: &str, telegram_id: i64, id: i64) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let name: Option<String> = sqlx::query_scalar(
        "delete from hub.admin_passkeys where id = $1 and telegram_id = $2 returning name",
    )
    .bind(id)
    .bind(telegram_id)
    .fetch_optional(&mut *tx)
    .await?;
    let name = name.ok_or_else(|| ApiError::NotFound("passkey not found".into()))?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "passkey.remove",
        "passkey",
        &id.to_string(),
        Some(serde_json::json!({ "telegram_id": telegram_id, "name": name })),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
