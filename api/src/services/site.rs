//! Внешний вид сайта для всех: праздник, сезон и сезонные эффекты. Одна строка `hub.site_appearance`; меняет администратор, каждое изменение
//! пишется в `hub.audit_log`. Что именно рисует праздник и как выбрать «по календарю», решает сайт: здесь только выбор владельца.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::events;
use crate::error::ApiError;

/// Праздники, которые можно выбрать (`auto` и `off` — отдельные значения). Новый праздник добавляется здесь и в оформлении сайта.
pub const HOLIDAYS: &[&str] = &["newyear", "defender", "women", "victory", "halloween"];
const SEASONS: &[&str] = &["auto", "winter", "spring", "summer", "autumn"];

#[derive(Debug, Clone, Serialize, FromRow, PartialEq, Eq, ToSchema)]
pub struct Appearance {
    /// `auto` (по календарю), `off` (без праздничного оформления) или праздник из списка: `newyear`, `defender`, `women`, `victory`, `halloween`.
    pub holiday: String,
    /// `auto` (по дате) или принудительный сезон для всех: `winter`, `spring`, `summer`, `autumn`. Личный выбор пользователя сильнее.
    pub season: String,
    /// Сезонные эффекты (снег, сакура, светлячки, листопад) разрешены. Выключенные администратором не включить и пользователю.
    pub fx: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutAppearance {
    pub holiday: String,
    pub season: String,
    pub fx: bool,
}

pub async fn get(db: &PgPool) -> Result<Appearance, ApiError> {
    Ok(sqlx::query_as(
        "select holiday, season, fx, updated_at from hub.site_appearance where singleton",
    )
    .fetch_one(db)
    .await?)
}

/// Заменить все три значения целиком (повтор безопасен). Неизвестный праздник или сезон — `400`.
pub async fn put(db: &PgPool, actor: &str, body: PutAppearance) -> Result<Appearance, ApiError> {
    if body.holiday != "auto" && body.holiday != "off" && !HOLIDAYS.contains(&body.holiday.as_str())
    {
        return Err(ApiError::invalid(format!(
            "holiday must be auto, off or one of: {}",
            HOLIDAYS.join(", ")
        )));
    }
    if !SEASONS.contains(&body.season.as_str()) {
        return Err(ApiError::invalid(format!(
            "season must be one of: {}",
            SEASONS.join(", ")
        )));
    }
    let mut tx = db.begin().await?;
    let before: Appearance = sqlx::query_as(
        "select holiday, season, fx, updated_at from hub.site_appearance where singleton for update",
    )
    .fetch_one(&mut *tx)
    .await?;
    let after: Appearance = sqlx::query_as(
        "update hub.site_appearance set holiday = $1, season = $2, fx = $3, updated_at = now(), updated_by = $4
         where singleton returning holiday, season, fx, updated_at",
    )
    .bind(&body.holiday)
    .bind(&body.season)
    .bind(body.fx)
    .bind(actor)
    .fetch_one(&mut *tx)
    .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "site.appearance.put",
        "site_appearance",
        "1",
        Some(serde_json::json!({"holiday": before.holiday, "season": before.season, "fx": before.fx})),
        Some(serde_json::json!({"holiday": after.holiday, "season": after.season, "fx": after.fx})),
    )
    .await?;
    tx.commit().await?;
    Ok(after)
}
