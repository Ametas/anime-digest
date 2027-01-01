//! Заготовка админки: просмотр пользователя, выдача и отзыв подписки с записью в `hub.audit_log`.
//! Автоматический возврат платежей из админки вне объёма (задел: вызывать `register_refund` после `refundStarPayment`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    billing::{self, SubscriptionInfo},
    entitlements::{self, PlanState},
    events::{self, topic},
    logins,
};
use crate::error::ApiError;

/// Строка платежа для карточки пользователя: id, сумма, валюта, статус, подписка, создан, возвращён, аномалия.
type PaymentRow = (
    i64,
    i64,
    String,
    String,
    Option<i64>,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<String>,
);

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GrantRequest {
    pub plan_code: String,
    /// На сколько дней (1..3650); пусто = бессрочно.
    pub days: Option<i64>,
    /// Причина: попадает в аудит.
    pub reason: String,
}

pub async fn grant(
    db: &PgPool,
    actor: &str,
    telegram_id: i64,
    req: GrantRequest,
) -> Result<SubscriptionInfo, ApiError> {
    if req.days.is_some_and(|d| !(1..=3650).contains(&d)) {
        return Err(ApiError::invalid(
            "days must be between 1 and 3650 (or empty for a perpetual grant)",
        ));
    }
    let reason = req.reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(ApiError::invalid("reason is required (1..200 characters)"));
    }
    let mut tx = db.begin().await?;
    // подписку можно выдать и тому, кто ещё не заходил; без Telegram — только существующему аккаунту
    let user_id: i64 = if telegram_id < 0 {
        logins::by_admin_key(&mut *tx, telegram_id).await?
    } else {
        sqlx::query_scalar("select uid from hub.ensure_user_ex('telegram', $1)")
            .bind(telegram_id.to_string())
            .fetch_one(&mut *tx)
            .await?
    };
    let sub = billing::grant_period(&mut tx, user_id, &req.plan_code, req.days, "grant", None)
        .await?
        .ok_or_else(|| {
            ApiError::Conflict("the user already has a perpetual subscription for this plan".into())
        })?;
    events::emit(
        &mut tx,
        topic::SUBSCRIPTION_ACTIVATED,
        Some(user_id),
        serde_json::json!({ "subscription_id": sub.id, "plan": sub.plan_code, "source": "grant", "starts_at": sub.starts_at, "ends_at": sub.ends_at }),
    )
    .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "subscription.grant",
        "subscription",
        &sub.id.to_string(),
        None,
        Some(serde_json::json!({ "user_id": user_id, "plan": sub.plan_code, "days": req.days, "reason": reason })),
    )
    .await?;
    tx.commit().await?;
    Ok(sub)
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RevokeResult {
    pub subscription: SubscriptionInfo,
    /// У подписки с автопродлением Telegram продолжит списывать Stars: её нужно отменить в Telegram
    /// (`editUserStarSubscription`) или вернуть платёж, иначе следующее продление выдаст доступ заново.
    pub telegram_cancel_required: bool,
}

pub async fn revoke(
    db: &PgPool,
    actor: &str,
    subscription_id: i64,
) -> Result<RevokeResult, ApiError> {
    let mut tx = db.begin().await?;
    let owner: Option<i64> =
        sqlx::query_scalar("select user_id from billing.subscriptions where id = $1")
            .bind(subscription_id)
            .fetch_optional(&mut *tx)
            .await?;
    let user_id = owner.ok_or_else(|| ApiError::NotFound("subscription not found".into()))?;
    billing::lock_user(&mut tx, user_id).await?;
    let before: SubscriptionInfo = sqlx::query_as(concat!(
        "select ",
        sub_cols!(),
        " from billing.subscriptions where id = $1 for update"
    ))
    .bind(subscription_id)
    .fetch_one(&mut *tx)
    .await?;
    if before.status != "active" {
        tx.commit().await?;
        return Ok(RevokeResult {
            subscription: before,
            telegram_cancel_required: false,
        });
    }
    let telegram_cancel_required = before.source == "payment" && before.auto_renew;
    let after: SubscriptionInfo = sqlx::query_as(concat!(
        "update billing.subscriptions set status = 'canceled', auto_renew = false where id = $1 returning ", sub_cols!()
    ))
    .bind(subscription_id)
    .fetch_one(&mut *tx)
    .await?;
    events::emit(&mut tx, topic::SUBSCRIPTION_CANCELED, Some(user_id), serde_json::json!({ "subscription_id": after.id, "plan": after.plan_code, "reason": "admin_revoked" })).await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "subscription.revoke",
        "subscription",
        &subscription_id.to_string(),
        Some(serde_json::json!({ "status": before.status, "ends_at": before.ends_at, "auto_renew": before.auto_renew })),
        Some(serde_json::json!({ "status": after.status })),
    )
    .await?;
    tx.commit().await?;
    Ok(RevokeResult {
        subscription: after,
        telegram_cancel_required,
    })
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PaymentBrief {
    pub id: i64,
    pub amount: i64,
    pub currency: String,
    pub status: String,
    pub subscription_id: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub refunded_at: Option<DateTime<Utc>>,
    /// Платёж сохранён без выдачи доступа (см. `anomaly` в записи платежа).
    pub anomaly: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminUserView {
    pub user_id: i64,
    /// Чем называть человека в остальных ручках админки: Telegram id, а без Telegram — минус `user_id`.
    pub key: i64,
    /// Нет — Telegram не привязан.
    pub telegram_id: Option<i64>,
    pub username: Option<String>,
    pub display_name: Option<String>,
    /// Способы входа: `telegram`, `google`, `discord`.
    pub logins: Vec<String>,
    pub status: String,
    pub language: String,
    pub timezone: String,
    pub created_at: DateTime<Utc>,
    /// Причина последней блокировки (у заблокированного пользователя) и когда это произошло.
    pub blocked_reason: Option<String>,
    pub blocked_at: Option<DateTime<Utc>>,
    pub plan: PlanState,
    pub subscriptions: Vec<SubscriptionInfo>,
    /// Последние 20 платежей.
    pub payments: Vec<PaymentBrief>,
}

pub async fn view_user(db: &PgPool, key: i64) -> Result<AdminUserView, ApiError> {
    type Row = (
        Option<String>,
        Option<String>,
        String,
        String,
        String,
        DateTime<Utc>,
    );
    let user_id = logins::by_admin_key(db, key).await?;
    let row: Option<Row> = sqlx::query_as(
        "select i.username, u.display_name, u.status, u.language, u.timezone, u.created_at
         from hub.users u left join hub.identities i on i.user_id = u.id and i.provider = 'telegram'
         where u.id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let (username, display_name, status, language, timezone, created_at) =
        row.ok_or_else(|| ApiError::NotFound("user not found".into()))?;
    let subscriptions: Vec<SubscriptionInfo> = sqlx::query_as(concat!(
        "select ",
        sub_cols!(),
        " from billing.subscriptions where user_id = $1 order by id desc"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let payments: Vec<PaymentRow> = sqlx::query_as(
        "select id, amount, currency, status, subscription_id, created_at, refunded_at, payload->>'anomaly'
         from billing.payments where user_id = $1 order by id desc limit 20",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let block = if status == "blocked" {
        super::admin_users::last_block(db, user_id).await?
    } else {
        None
    };
    Ok(AdminUserView {
        plan: entitlements::plan_state(db, user_id).await?,
        blocked_reason: block.as_ref().map(|b| b.0.clone()),
        blocked_at: block.map(|b| b.1),
        user_id,
        key,
        telegram_id: (key > 0).then_some(key),
        username,
        display_name,
        logins: logins::list(db, user_id)
            .await?
            .into_iter()
            .map(|l| l.provider)
            .collect(),
        status,
        language,
        timezone,
        created_at,
        subscriptions,
        payments: payments
            .into_iter()
            .map(|p| PaymentBrief {
                id: p.0,
                amount: p.1,
                currency: p.2,
                status: p.3,
                subscription_id: p.4,
                created_at: p.5,
                refunded_at: p.6,
                anomaly: p.7,
            })
            .collect(),
    })
}
