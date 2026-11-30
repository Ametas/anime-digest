use super::*;

/// Сколько после окончания ещё считаем, что приходящее продление относится к той же подписке.
pub(super) const LATE_RENEWAL_DAYS: i32 = 7;

#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct SubscriptionInfo {
    pub id: i64,
    pub plan_code: String,
    /// `active`, `expired`, `canceled`, `refunded`.
    pub status: String,
    /// `payment`, `grant`, `promo`, `referral`.
    pub source: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub auto_renew: bool,
}

/// Сериализует изменения подписок одного пользователя до конца транзакции.
pub async fn lock_user(conn: &mut PgConnection, user_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("billing:user:{user_id}"))
        .execute(conn)
        .await
        .map(|_| ())
}

/// Когда начать новый период тарифа: сразу или в момент окончания уже оплаченного (чтобы время не терялось).
/// `None` в ответе = у пользователя уже есть бессрочная подписка на этот тариф, начислять нечего.
pub(super) async fn next_period_start(
    conn: &mut PgConnection,
    user_id: i64,
    plan: &str,
) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
    let (latest_end, perpetual): (Option<DateTime<Utc>>, Option<bool>) = sqlx::query_as(
        "select max(ends_at), bool_or(ends_at is null) from billing.subscriptions
         where user_id = $1 and plan_code = $2 and status = 'active' and (ends_at is null or ends_at > now())",
    )
    .bind(user_id)
    .bind(plan)
    .fetch_one(&mut *conn)
    .await?;
    if perpetual == Some(true) {
        return Ok(None);
    }
    Ok(Some(
        latest_end.map_or_else(Utc::now, |end| end.max(Utc::now())),
    ))
}

/// Выдаёт подписку на `days` дней (`None` = бессрочно) без платежа: админская выдача, награда за приглашение.
/// Период начинается с конца уже активной подписки того же тарифа. Идемпотентно по `key` (для награды).
/// Вызывать в транзакции; блокировку пользователя берёт сама.
pub async fn grant_period(
    conn: &mut PgConnection,
    user_id: i64,
    plan_code: &str,
    days: impl Into<Option<i64>>,
    source: &str,
    key: Option<&str>,
) -> Result<Option<SubscriptionInfo>, ApiError> {
    let days: Option<i64> = days.into();
    lock_user(conn, user_id).await?;
    let plan_exists: bool =
        sqlx::query_scalar("select exists (select 1 from billing.plans where code = $1)")
            .bind(plan_code)
            .fetch_one(&mut *conn)
            .await?;
    if !plan_exists {
        return Err(ApiError::NotFound(format!("plan {plan_code} not found")));
    }
    let Some(start) = next_period_start(conn, user_id, plan_code).await? else {
        return Ok(None);
    };
    let ends_at = days.map(|d| start + Duration::days(d));
    let sub: Option<SubscriptionInfo> = sqlx::query_as(concat!(
        "insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at, provider_subscription_id)
         values ($1, $2, 'active', $3, $4, $5, $6)
         on conflict do nothing
         returning ", sub_cols!()
    ))
    .bind(user_id)
    .bind(plan_code)
    .bind(source)
    .bind(start)
    .bind(ends_at)
    .bind(key)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(sub)
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PaymentSubscription {
    pub subscription: SubscriptionInfo,
    /// Charge id платежей подписки, от нового к старому: для `editUserStarSubscription`. Какой именно принимает Telegram
    /// (первый или любой), документация не уточняет, поэтому бот пробует по порядку.
    pub charge_ids: Vec<String>,
}

pub(super) async fn current_payment_subscription(
    conn: &mut PgConnection,
    user_id: i64,
    for_update: bool,
) -> Result<Option<SubscriptionInfo>, sqlx::Error> {
    let sql = if for_update {
        concat!(
            "select ", sub_cols!(), " from billing.subscriptions
             where user_id = $1 and source = 'payment' and status = 'active' and provider_subscription_id is not null
             order by ends_at desc nulls first, id desc limit 1 for update"
        )
    } else {
        concat!(
            "select ", sub_cols!(), " from billing.subscriptions
             where user_id = $1 and source = 'payment' and status = 'active' and provider_subscription_id is not null
             order by ends_at desc nulls first, id desc limit 1"
        )
    };
    sqlx::query_as(sql).bind(user_id).fetch_optional(conn).await
}

pub async fn payment_subscription(
    db: &PgPool,
    user_id: i64,
) -> Result<PaymentSubscription, ApiError> {
    let mut conn = db.acquire().await?;
    let subscription = current_payment_subscription(&mut conn, user_id, false)
        .await?
        .ok_or_else(|| ApiError::NotFound("no active payment subscription".into()))?;
    let charge_ids: Vec<String> = sqlx::query_scalar(
        "select provider_charge_id from billing.payments
         where subscription_id = $1 and status = 'paid' order by created_at desc, id desc",
    )
    .bind(subscription.id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(PaymentSubscription {
        subscription,
        charge_ids,
    })
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AutoRenewRequest {
    pub auto_renew: bool,
    /// `user` (по умолчанию), `telegram` (апдейт `subscription` от Telegram), `renewal_failed`.
    pub reason: Option<String>,
}

/// Отмена и возобновление автопродления. Идемпотентно: повтор того же состояния ничего не меняет и событий не пишет.
pub async fn set_auto_renew(
    db: &PgPool,
    user_id: i64,
    req: AutoRenewRequest,
) -> Result<SubscriptionInfo, ApiError> {
    let reason = req.reason.as_deref().unwrap_or("user");
    if !["user", "telegram", "renewal_failed"].contains(&reason) {
        return Err(ApiError::invalid(
            "reason must be user, telegram or renewal_failed",
        ));
    }
    let mut tx = db.begin().await?;
    lock_user(&mut tx, user_id).await?;
    let current = current_payment_subscription(&mut tx, user_id, true)
        .await?
        .ok_or_else(|| ApiError::NotFound("no active payment subscription".into()))?;
    if current.auto_renew == req.auto_renew {
        tx.commit().await?;
        return Ok(current);
    }
    let updated: SubscriptionInfo = sqlx::query_as(concat!(
        "update billing.subscriptions set auto_renew = $2 where id = $1 returning ",
        sub_cols!()
    ))
    .bind(current.id)
    .bind(req.auto_renew)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.is_unique_violation() => ApiError::Conflict(
            "another auto-renewing subscription for this plan is already active".into(),
        ),
        _ => ApiError::from(e),
    })?;
    if req.auto_renew {
        events::emit(
            &mut tx,
            topic::SUBSCRIPTION_RESUMED,
            Some(user_id),
            serde_json::json!({ "subscription_id": updated.id, "plan": updated.plan_code }),
        )
        .await?;
    } else {
        events::emit(
            &mut tx,
            topic::SUBSCRIPTION_CANCELED,
            Some(user_id),
            serde_json::json!({ "subscription_id": updated.id, "plan": updated.plan_code, "reason": reason, "ends_at": updated.ends_at }),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(updated)
}
