use super::*;

/// Платёж при возврате: id, пользователь, подписка, статус, сумма.
pub(super) type RefundRow = (i64, Option<i64>, Option<i64>, String, i64);

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RefundRequest {
    pub telegram_payment_charge_id: String,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RefundResult {
    pub payment_id: i64,
    /// Возврат этого платежа уже был зарегистрирован: ничего не изменилось.
    pub already_refunded: bool,
    /// Подписка, отозванная возвратом.
    pub subscription_id: Option<i64>,
}

/// Регистрирует возврат (сам `refundStarPayment` вызывает бот-хаб). Платёж → `refunded`, привязанная подписка → `refunded`
/// и без автопродления. Если возвращён один из платежей автопродляемой подписки, отзывается вся подписка.
pub async fn register_refund(
    db: &PgPool,
    actor: &str,
    req: RefundRequest,
) -> Result<RefundResult, ApiError> {
    let mut tx = db.begin().await?;
    let payment: Option<RefundRow> = sqlx::query_as(
        "select id, user_id, subscription_id, status, amount from billing.payments
         where provider = $1 and provider_charge_id = $2 for update",
    )
    .bind(PROVIDER)
    .bind(req.telegram_payment_charge_id.trim())
    .fetch_optional(&mut *tx)
    .await?;
    let (payment_id, user_id, subscription_id, status, amount) =
        payment.ok_or_else(|| ApiError::NotFound("payment not found".into()))?;
    match status.as_str() {
        "refunded" => {
            tx.commit().await?;
            return Ok(RefundResult {
                payment_id,
                already_refunded: true,
                subscription_id,
            });
        }
        "paid" => {}
        other => {
            return Err(ApiError::Conflict(format!(
                "payment has status {other} and cannot be refunded"
            )));
        }
    }

    sqlx::query(
        "update billing.payments set status = 'refunded', refunded_at = now() where id = $1",
    )
    .bind(payment_id)
    .execute(&mut *tx)
    .await?;

    let mut revoked = None;
    if let Some(sub_id) = subscription_id {
        // Блокируем пользователя до изменения подписки, как и при её создании.
        if let Some(uid) = user_id {
            lock_user(&mut tx, uid).await?;
        }
        revoked = sqlx::query_scalar(
            "update billing.subscriptions set status = 'refunded', auto_renew = false
             where id = $1 and status in ('active', 'expired') returning id",
        )
        .bind(sub_id)
        .fetch_optional(&mut *tx)
        .await?;
    }

    events::emit(
        &mut tx,
        topic::PAYMENT_REFUNDED,
        user_id,
        serde_json::json!({ "payment_id": payment_id, "amount": amount, "subscription_id": subscription_id, "reason": req.reason }),
    )
    .await?;
    if let Some(sub_id) = revoked {
        events::emit(
            &mut tx,
            topic::SUBSCRIPTION_CANCELED,
            user_id,
            serde_json::json!({ "subscription_id": sub_id, "reason": "refunded" }),
        )
        .await?;
    }
    events::audit(
        &mut tx,
        "bot",
        actor,
        "payment.refund",
        "payment",
        &payment_id.to_string(),
        None,
        Some(serde_json::json!({ "subscription_id": subscription_id, "reason": req.reason })),
    )
    .await?;
    tx.commit().await?;
    Ok(RefundResult {
        payment_id,
        already_refunded: false,
        subscription_id: revoked,
    })
}
