//! Рефералы: статистика для пригласившего и конфигурируемая награда.
//! Сама привязка происходит при создании пользователя (`hub.ensure_user_ex`), здесь её нет.

use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

use super::{
    billing::{self, SubscriptionInfo},
    events::{self, topic},
};
use crate::{config::ReferralConfig, error::ApiError};

#[derive(Debug, Serialize, ToSchema)]
pub struct RewardInfo {
    pub enabled: bool,
    pub plan: String,
    pub days: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReferralInfo {
    pub code: String,
    /// Параметр `/start` для ссылки на бота-хаба: `https://t.me/<хаб>?start=<start_param>`.
    pub start_param: String,
    pub invited_total: i64,
    /// Сколько из приглашённых хотя бы раз оплатили.
    pub invited_paid: i64,
    pub reward: RewardInfo,
}

pub async fn info(
    db: &PgPool,
    cfg: &ReferralConfig,
    user_id: i64,
) -> Result<ReferralInfo, ApiError> {
    let row: Option<(String, i64, i64)> = sqlx::query_as(
        "select u.referral_code,
                (select count(*) from hub.users i where i.referred_by = u.id),
                (select count(*) from hub.users i where i.referred_by = u.id
                   and exists (select 1 from billing.payments p where p.user_id = i.id and p.status = 'paid'))
         from hub.users u where u.id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let (code, invited_total, invited_paid) =
        row.ok_or_else(|| ApiError::NotFound("user not found".into()))?;
    Ok(ReferralInfo {
        start_param: format!("ref_{code}"),
        code,
        invited_total,
        invited_paid,
        reward: RewardInfo {
            enabled: cfg.reward_enabled,
            plan: cfg.reward_plan.clone(),
            days: cfg.reward_days,
        },
    })
}

/// Награда приглашающему при первой оплате приглашённого (по умолчанию выключена).
/// Идемпотентность: ключ `referral:<id приглашённого>` в `provider_subscription_id` + уникальный индекс.
/// Вызывать в транзакции платежа. Возвращает выданную подписку.
pub async fn grant_reward_on_first_payment(
    conn: &mut PgConnection,
    cfg: &ReferralConfig,
    paid_user_id: i64,
) -> Result<Option<SubscriptionInfo>, ApiError> {
    if !cfg.reward_enabled || cfg.reward_days <= 0 {
        return Ok(None);
    }
    let referrer: Option<i64> =
        sqlx::query_scalar("select referred_by from hub.users where id = $1")
            .bind(paid_user_id)
            .fetch_one(&mut *conn)
            .await?;
    let Some(referrer) = referrer else {
        return Ok(None);
    };

    let paid_payments: i64 = sqlx::query_scalar(
        "select count(*) from billing.payments where user_id = $1 and status = 'paid'",
    )
    .bind(paid_user_id)
    .fetch_one(&mut *conn)
    .await?;
    if paid_payments != 1 {
        return Ok(None); // не первая оплата
    }

    let key = format!("referral:{paid_user_id}");
    let granted = billing::grant_period(
        conn,
        referrer,
        &cfg.reward_plan,
        cfg.reward_days,
        "referral",
        Some(&key),
    )
    .await?;
    if let Some(sub) = &granted {
        events::emit(
            &mut *conn,
            topic::SUBSCRIPTION_ACTIVATED,
            Some(referrer),
            serde_json::json!({ "subscription_id": sub.id, "plan": sub.plan_code, "source": "referral", "invited_user_id": paid_user_id }),
        )
        .await?;
    }
    Ok(granted)
}
