use super::*;

/// Максимальная цена подписки Stars по документации Telegram.
pub(super) const MAX_SUBSCRIPTION_PRICE: i32 = 10_000;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InvoiceRequest {
    pub plan_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Invoice {
    pub plan_code: String,
    pub plan_name: String,
    /// `subscription` (автопродление Stars) или `one_time`.
    pub mode: String,
    /// Цена в Stars: единственная позиция счёта.
    pub amount: i64,
    pub currency: String,
    pub period_days: Option<i32>,
    /// Для `createInvoiceLink`: 2592000 (30 дней), пусто у разовой покупки.
    pub subscription_period: Option<i64>,
    /// Подписанный payload (до 128 байт): передать в `createInvoiceLink` как есть.
    pub payload: String,
    pub expires_at: DateTime<Utc>,
}

pub async fn create_invoice(
    db: &PgPool,
    cfg: &Config,
    ctx: &AuthContext,
    plan_code: &str,
) -> Result<Invoice, ApiError> {
    let plan: Option<(String, i32, Option<i32>, bool)> = sqlx::query_as(
        "select name, price_stars, period_days, is_active from billing.plans where code = $1",
    )
    .bind(plan_code)
    .fetch_optional(db)
    .await?;
    let (name, price, period_days, active) =
        plan.ok_or_else(|| ApiError::NotFound(format!("plan {plan_code} not found")))?;
    if !active {
        return Err(ApiError::NotFound(format!(
            "plan {plan_code} is not on sale"
        )));
    }
    if price <= 0 {
        return Err(ApiError::invalid(
            "this plan is free and cannot be purchased",
        ));
    }
    if !payload::plan_code_fits(plan_code) {
        return Err(ApiError::invalid(
            "plan code is too long or has unsupported characters for an invoice payload",
        ));
    }

    let subscription = cfg.billing.mode == BillingMode::Subscription;
    if subscription {
        // Telegram: период подписки только 30 дней, цена до 10000 Stars.
        if period_days != Some(30) || price > MAX_SUBSCRIPTION_PRICE {
            return Err(ApiError::invalid(
                "plan cannot be sold as a Stars subscription: it needs a 30-day period and a price up to 10000",
            ));
        }
        let renewing: bool = sqlx::query_scalar(
            "select exists (select 1 from billing.subscriptions
                            where user_id = $1 and plan_code = $2 and status = 'active' and auto_renew
                              and ends_at + billing.renewal_grace() > now())",
        )
        .bind(ctx.user_id)
        .bind(plan_code)
        .fetch_one(db)
        .await?;
        if renewing {
            return Err(ApiError::AlreadySubscribed);
        }
    }

    let expires_at = Utc::now() + Duration::seconds(cfg.billing.invoice_ttl_secs);
    let encoded = InvoicePayload {
        kind: if subscription {
            Kind::Subscription
        } else {
            Kind::OneTime
        },
        user_id: ctx.user_id,
        plan: plan_code.to_string(),
        amount: i64::from(price),
        exp: expires_at.timestamp(),
    }
    .encode(&cfg.payload_secret);
    Ok(Invoice {
        plan_code: plan_code.to_string(),
        plan_name: name,
        mode: if subscription {
            "subscription"
        } else {
            "one_time"
        }
        .to_string(),
        amount: i64::from(price),
        currency: CURRENCY.to_string(),
        period_days,
        subscription_period: subscription.then_some(SUBSCRIPTION_PERIOD_SECS),
        payload: encoded,
        expires_at,
    })
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PreCheckoutRequest {
    pub payload: String,
    pub currency: String,
    pub total_amount: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PreCheckoutDecision {
    pub ok: bool,
    /// Причина отказа: `payload_invalid`, `user_mismatch`, `plan_unavailable`, `currency_mismatch`, `amount_mismatch`,
    /// `payload_expired`, `price_changed`, `already_subscribed`.
    pub reason: Option<String>,
    /// Платёж распознан как автопродление существующей подписки.
    pub renewal: bool,
}

impl PreCheckoutDecision {
    fn ok(renewal: bool) -> Self {
        Self {
            ok: true,
            reason: None,
            renewal,
        }
    }
    fn reject(reason: &str) -> Self {
        Self {
            ok: false,
            reason: Some(reason.to_string()),
            renewal: false,
        }
    }
}

pub(super) async fn has_renewable_subscription(
    db: &PgPool,
    user_id: i64,
    plan: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "select exists (select 1 from billing.subscriptions
                        where user_id = $1 and plan_code = $2 and auto_renew and source = 'payment'
                          and (status = 'active' or ends_at > now() - make_interval(days => $3)))",
    )
    .bind(user_id)
    .bind(plan)
    .bind(LATE_RENEWAL_DAYS)
    .fetch_one(db)
    .await
}

/// Решение по pre_checkout_query. Всегда отвечает решением (ошибки только внутренние), чтобы бот успел ответить
/// Telegram за 10 секунд: на любую внутреннюю ошибку бот отказывает платежу, деньги не списываются.
pub async fn pre_checkout(
    db: &PgPool,
    cfg: &Config,
    ctx: &AuthContext,
    req: PreCheckoutRequest,
) -> Result<PreCheckoutDecision, ApiError> {
    let payload = match InvoicePayload::decode(&cfg.payload_secret, &req.payload) {
        Ok(p) => p,
        Err(PayloadError::BadSignature | PayloadError::Malformed) => {
            return Ok(PreCheckoutDecision::reject("payload_invalid"));
        }
    };
    if payload.user_id != ctx.user_id {
        return Ok(PreCheckoutDecision::reject("user_mismatch"));
    }
    let plan: Option<(i32, bool)> =
        sqlx::query_as("select price_stars, is_active from billing.plans where code = $1")
            .bind(&payload.plan)
            .fetch_optional(db)
            .await?;
    let Some((price, active)) = plan else {
        return Ok(PreCheckoutDecision::reject("plan_unavailable"));
    };
    if req.currency != CURRENCY {
        return Ok(PreCheckoutDecision::reject("currency_mismatch"));
    }
    if req.total_amount != payload.amount {
        return Ok(PreCheckoutDecision::reject("amount_mismatch"));
    }

    if payload.is_expired(Utc::now().timestamp()) {
        // Документация Telegram не говорит, приходит ли pre-checkout на продления и с каким payload.
        // Просроченный payload подписки принимаем только как продление существующей автопродляемой подписки
        // (сумма уже сверена с подписанной).
        let renewal = payload.kind == Kind::Subscription
            && has_renewable_subscription(db, ctx.user_id, &payload.plan).await?;
        return Ok(if renewal {
            PreCheckoutDecision::ok(true)
        } else {
            PreCheckoutDecision::reject("payload_expired")
        });
    }

    // Свежий счёт = новая покупка: тариф должен продаваться по той же цене.
    if !active {
        return Ok(PreCheckoutDecision::reject("plan_unavailable"));
    }
    if i64::from(price) != payload.amount {
        return Ok(PreCheckoutDecision::reject("price_changed"));
    }
    if payload.kind == Kind::Subscription {
        let renewing: bool = sqlx::query_scalar(
            "select exists (select 1 from billing.subscriptions
                            where user_id = $1 and plan_code = $2 and status = 'active' and auto_renew
                              and ends_at + billing.renewal_grace() > now())",
        )
        .bind(ctx.user_id)
        .bind(&payload.plan)
        .fetch_one(db)
        .await?;
        if renewing {
            return Ok(PreCheckoutDecision::reject("already_subscribed"));
        }
    }
    Ok(PreCheckoutDecision::ok(false))
}
