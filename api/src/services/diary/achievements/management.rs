//! Явное решение администратора важнее правил дневника до сброса.
use super::{AchievementQuery, Achievements, collection, rules};
use crate::{
    error::ApiError,
    services::{
        admin_users::{ReasonBody, clean_reason},
        events,
    },
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SetAchievement {
    pub action: AchievementAction,
    /// Обязательная причина для аудита, 1..200 символов.
    pub reason: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AchievementAction {
    Grant,
    Revoke,
    Reset,
}

#[derive(Serialize, ToSchema)]
pub struct AchievementChange {
    pub changed: bool,
}

async fn user(db: &PgPool, telegram_id: i64) -> Result<i64, ApiError> {
    sqlx::query_scalar(
        "select user_id from hub.identities where provider='telegram' and external_id=$1",
    )
    .bind(telegram_id.to_string())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("user not found".into()))
}

pub async fn list(
    db: &PgPool,
    telegram_id: i64,
    q: AchievementQuery,
) -> Result<Achievements, ApiError> {
    collection(db, user(db, telegram_id).await?, q, true).await
}

pub async fn set(
    db: &PgPool,
    actor: &str,
    telegram_id: i64,
    code: &str,
    q: AchievementQuery,
    body: SetAchievement,
) -> Result<AchievementChange, ApiError> {
    let reason = ReasonBody {
        reason: body.reason,
    };
    let reason = clean_reason(&reason)?;
    let uid = user(db, telegram_id).await?;
    if !rules(db, uid, q).await?.1.iter().any(|r| r.code == code) {
        return Err(ApiError::NotFound(
            "achievement not found for this period".into(),
        ));
    }
    let (action, next) = match body.action {
        AchievementAction::Grant => ("achievement.grant", Some(true)),
        AchievementAction::Revoke => ("achievement.revoke", Some(false)),
        AchievementAction::Reset => ("achievement.reset", None),
    };
    let year = q.year.unwrap_or_default();
    let mut tx = db.begin().await?;
    let status: Option<String> =
        sqlx::query_scalar("select status from hub.users where id=$1 for update")
            .bind(uid)
            .fetch_optional(&mut *tx)
            .await?;
    if status.as_deref().is_none_or(|s| s == "deleted") {
        return Err(ApiError::Conflict("user unavailable".into()));
    }
    let old: Option<bool> = sqlx::query_scalar("select granted from diary.achievement_overrides where user_id=$1 and period_year=$2 and code=$3")
        .bind(uid).bind(year).bind(code).fetch_optional(&mut *tx).await?;
    if old != next {
        if let Some(value) = next {
            sqlx::query("insert into diary.achievement_overrides(user_id,period_year,code,granted) values($1,$2,$3,$4)
                on conflict(user_id,period_year,code) do update set granted=excluded.granted,changed_at=now()")
                .bind(uid).bind(year).bind(code).bind(value).execute(&mut *tx).await?;
        } else {
            sqlx::query("delete from diary.achievement_overrides where user_id=$1 and period_year=$2 and code=$3")
                .bind(uid).bind(year).bind(code).execute(&mut *tx).await?;
        }
        events::audit(
            &mut tx,
            "admin",
            actor,
            action,
            "user",
            &uid.to_string(),
            Some(serde_json::json!({"granted":old})),
            Some(serde_json::json!({"code":code,"year":q.year,"granted":next,"reason":reason})),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(AchievementChange {
        changed: old != next,
    })
}
