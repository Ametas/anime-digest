use super::*;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SuccessfulPaymentRequest {
    pub invoice_payload: String,
    pub currency: String,
    pub total_amount: i64,
    pub telegram_payment_charge_id: String,
    pub provider_payment_charge_id: Option<String>,
    /// unix-время конца оплаченного периода (только у рекуррентных платежей).
    pub subscription_expiration_date: Option<i64>,
    pub is_recurring: Option<bool>,
    pub is_first_recurring: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecordedPayment {
    pub payment_id: i64,
    /// Тот же платёж уже был записан: ничего не изменилось, результат прежний.
    pub duplicate: bool,
    /// Платёж сохранён без выдачи доступа: `bad_signature`, `malformed_payload`, `user_mismatch`, `currency_mismatch`, `unknown_plan`.
    pub anomaly: Option<String>,
    /// Это автопродление существующей подписки.
    pub renewal: bool,
    pub subscription: Option<SubscriptionInfo>,
}

pub(super) fn to_utc(unix: i64) -> Option<DateTime<Utc>> {
    Utc.timestamp_opt(unix, 0).single()
}

/// Тариф единственной подходящей автопродляемой подписки пользователя (для продления с нечитаемым payload).
pub(super) async fn renewable_plan(
    conn: &mut PgConnection,
    user_id: i64,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select plan_code from billing.subscriptions
         where user_id = $1 and auto_renew and source = 'payment'
           and (status = 'active' or ends_at > now() - make_interval(days => $2))
         order by ends_at desc nulls last limit 1",
    )
    .bind(user_id)
    .bind(LATE_RENEWAL_DAYS)
    .fetch_optional(conn)
    .await
}

/// Разобранный payload платежа: сам payload (если ему можно верить), причина отказа выдавать доступ и признак «продление с нечитаемым payload».
struct Decoded {
    payload: Option<InvoicePayload>,
    anomaly: Option<&'static str>,
    unverified: bool,
}

/// Разбор payload счёта. Документация Telegram не гарантирует, что продление приходит с прежним payload. Поэтому продление с нечитаемым
/// payload не бросаем (пользователь заплатил): привязываем к его единственной автопродляемой подписке и помечаем как непроверенное.
/// Чужой пользователь в payload по-прежнему аномалия.
async fn decode_payload(
    tx: &mut PgConnection,
    cfg: &Config,
    ctx: &AuthContext,
    req: &SuccessfulPaymentRequest,
    renewal: bool,
) -> Result<Decoded, ApiError> {
    let decoded = InvoicePayload::decode(&cfg.payload_secret, &req.invoice_payload);
    let mut out = Decoded {
        payload: None,
        anomaly: None,
        unverified: false,
    };
    match decoded {
        Ok(p) if p.user_id == ctx.user_id => out.payload = Some(p),
        Ok(_) => out.anomaly = Some("user_mismatch"),
        Err(err) => {
            let fallback = if renewal {
                renewable_plan(&mut *tx, ctx.user_id).await?
            } else {
                None
            };
            match fallback {
                Some(plan) => {
                    out.unverified = true;
                    out.payload = Some(InvoicePayload {
                        kind: Kind::Subscription,
                        user_id: ctx.user_id,
                        plan,
                        amount: req.total_amount,
                        exp: 0,
                    });
                }
                None => {
                    out.anomaly = Some(if err == PayloadError::BadSignature {
                        "bad_signature"
                    } else {
                        "malformed_payload"
                    })
                }
            }
        }
    }
    if out.anomaly.is_none() && req.currency != CURRENCY {
        out.anomaly = Some("currency_mismatch");
    }
    Ok(out)
}

/// Дубликат платежа: возвращаем то, что записали в первый раз (чужой charge id — конфликт).
async fn duplicate_result(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &AuthContext,
    charge: &str,
) -> Result<RecordedPayment, ApiError> {
    let existing: (i64, Option<i64>, Option<i64>, serde_json::Value) = sqlx::query_as(
        "select id, user_id, subscription_id, payload from billing.payments where provider = $1 and provider_charge_id = $2",
    )
    .bind(PROVIDER)
    .bind(charge)
    .fetch_one(&mut *tx)
    .await?;
    if existing.1.is_some_and(|u| u != ctx.user_id) {
        return Err(ApiError::Conflict(
            "this charge id belongs to another user".into(),
        ));
    }
    let subscription: Option<SubscriptionInfo> = match existing.2 {
        Some(id) => {
            sqlx::query_as(concat!(
                "select ",
                sub_cols!(),
                " from billing.subscriptions where id = $1"
            ))
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
        }
        None => None,
    };
    let stored = &existing.3;
    tx.commit().await?;
    Ok(RecordedPayment {
        payment_id: existing.0,
        duplicate: true,
        anomaly: stored["anomaly"].as_str().map(str::to_string),
        renewal: stored["renewal"].as_bool().unwrap_or(false),
        subscription,
    })
}

/// Аномалия: деньги списаны, доступ не выдаём, платёж остаётся видимым для разбора вручную.
async fn anomaly_result(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &AuthContext,
    req: &SuccessfulPaymentRequest,
    payment_id: i64,
    anomaly: Option<&'static str>,
) -> Result<RecordedPayment, ApiError> {
    sqlx::query("update billing.payments set payload = payload || $2 where id = $1")
        .bind(payment_id)
        .bind(serde_json::json!({ "anomaly": anomaly }))
        .execute(&mut *tx)
        .await?;
    events::emit(
        &mut tx,
        topic::PAYMENT_RECORDED,
        Some(ctx.user_id),
        serde_json::json!({ "payment_id": payment_id, "amount": req.total_amount, "currency": req.currency, "anomaly": anomaly }),
    )
    .await?;
    tx.commit().await?;
    Ok(RecordedPayment {
        payment_id,
        duplicate: false,
        anomaly: anomaly.map(str::to_string),
        renewal: false,
        subscription: None,
    })
}

/// Продление автоплатежом: та же подписка (на тариф из payload). Совпадение по пользователю и тарифу, потому что документация не
/// гарантирует, что payload при продлении тот же. `None` — подходящей подписки нет.
async fn renew_subscription(
    tx: &mut PgConnection,
    ctx: &AuthContext,
    plan_code: &str,
    period: Option<Duration>,
    expiration: Option<DateTime<Utc>>,
    charge: &str,
) -> Result<Option<SubscriptionInfo>, ApiError> {
    let current: Option<(i64, Option<DateTime<Utc>>)> = sqlx::query_as(
        "select id, ends_at from billing.subscriptions
         where user_id = $1 and plan_code = $2 and auto_renew and source = 'payment'
           and (status = 'active' or ends_at > now() - make_interval(days => $3))
         order by ends_at desc nulls last limit 1 for update",
    )
    .bind(ctx.user_id)
    .bind(plan_code)
    .bind(LATE_RENEWAL_DAYS)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, ends_at)) = current else {
        return Ok(None);
    };
    let base = ends_at.unwrap_or_else(Utc::now).max(Utc::now());
    let computed = base + period.unwrap_or_else(|| Duration::days(30));
    let new_end = expiration.map_or(computed, |e| e.max(computed));
    Ok(sqlx::query_as(concat!(
        "update billing.subscriptions set status = 'active', ends_at = $2,
                provider_subscription_id = coalesce(provider_subscription_id, $3)
         where id = $1 returning ",
        sub_cols!()
    ))
    .bind(id)
    .bind(new_end)
    .bind(charge)
    .fetch_optional(&mut *tx)
    .await?)
}

/// Новая подписка: первый платёж, разовая покупка или продление без найденной подписки. Сначала закрываем устаревшую автопродляемую строку,
/// иначе уникальный индекс не даст создать новую.
async fn start_subscription(
    tx: &mut PgConnection,
    ctx: &AuthContext,
    plan_code: &str,
    period: Option<Duration>,
    expiration: Option<DateTime<Utc>>,
    recurring: bool,
    charge: &str,
) -> Result<SubscriptionInfo, ApiError> {
    let stale: Vec<i64> = sqlx::query_scalar(
        "update billing.subscriptions set status = 'expired'
         where user_id = $1 and plan_code = $2 and status = 'active' and auto_renew
           and ends_at is not null and ends_at + billing.renewal_grace() <= now()
         returning id",
    )
    .bind(ctx.user_id)
    .bind(plan_code)
    .fetch_all(&mut *tx)
    .await?;
    for id in stale {
        events::emit(
            &mut *tx,
            topic::SUBSCRIPTION_EXPIRED,
            Some(ctx.user_id),
            serde_json::json!({ "subscription_id": id, "plan": plan_code }),
        )
        .await?;
    }
    let start = next_period_start(&mut *tx, ctx.user_id, plan_code)
        .await?
        .unwrap_or_else(Utc::now);
    let computed = period.map(|p| start + p);
    let ends_at = match (computed, expiration) {
        (Some(c), Some(e)) if recurring => Some(c.max(e)),
        (c, _) => c,
    };
    sqlx::query_as(concat!(
        "insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at, auto_renew, provider_subscription_id)
         values ($1, $2, 'active', 'payment', $3, $4, $5, $6)
         returning ", sub_cols!()
    ))
    .bind(ctx.user_id)
    .bind(plan_code)
    .bind(start)
    .bind(ends_at)
    .bind(recurring)
    .bind(recurring.then_some(charge))
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            ApiError::Conflict("an active auto-renewing subscription for this plan already exists".into())
        }
        _ => ApiError::from(e),
    })
}

/// Записывает успешный платёж Stars. См. описание инвариантов в начале модуля.
///
/// Первый платёж подписки (`is_first_recurring`) создаёт подписку и запоминает charge id (он нужен для
/// `editUserStarSubscription`). Продление (`is_recurring` без `is_first_recurring`) продлевает ту же строку: период
/// добавляется к её концу, а если Telegram сообщил `subscription_expiration_date` позже, берётся он (оплаченное не теряется).
/// Разовая покупка создаёт новую строку, начало которой совпадает с концом активной подписки того же тарифа.
pub async fn record_payment(
    db: &PgPool,
    cfg: &Config,
    ctx: &AuthContext,
    req: SuccessfulPaymentRequest,
) -> Result<RecordedPayment, ApiError> {
    let charge = req.telegram_payment_charge_id.trim().to_string();
    if charge.is_empty()
        || charge.len() > 128
        || req.invoice_payload.len() > 512
        || req.total_amount < 0
    {
        return Err(ApiError::invalid(
            "telegram_payment_charge_id, invoice_payload or total_amount is invalid",
        ));
    }

    let mut tx = db.begin().await?;
    lock_user(&mut tx, ctx.user_id).await?;

    let first = req.is_first_recurring.unwrap_or(false);
    let recurring = req.is_recurring.unwrap_or(false) || first;
    let renewal = recurring && !first;

    let Decoded {
        payload,
        mut anomaly,
        unverified: payload_unverified,
    } = decode_payload(&mut tx, cfg, ctx, &req, renewal).await?;
    // Telegram списал столько, сколько списал: платёж записываем как есть, расхождение с подписанной ценой помечаем.
    let amount_mismatch = payload
        .as_ref()
        .is_some_and(|p| !payload_unverified && p.amount != req.total_amount);
    let raw = serde_json::json!({
        "invoice_payload": req.invoice_payload,
        "provider_payment_charge_id": req.provider_payment_charge_id,
        "subscription_expiration_date": req.subscription_expiration_date,
        "is_recurring": recurring,
        "is_first_recurring": first,
        "anomaly": anomaly,
        "payload_unverified": payload_unverified,
        "amount_mismatch": amount_mismatch,
    });
    // Идемпотентность: платёж «занимает» charge id первым же оператором; параллельный дубликат ждёт коммита и пропускается.
    let inserted: Option<i64> = sqlx::query_scalar(
        "insert into billing.payments (user_id, bot_code, provider, provider_charge_id, amount, currency, status, payload)
         values ($1, $2, $3, $4, $5, $6, 'paid', $7)
         on conflict (provider, provider_charge_id) do nothing
         returning id",
    )
    .bind(ctx.user_id)
    .bind(&ctx.bot_code)
    .bind(PROVIDER)
    .bind(&charge)
    .bind(req.total_amount)
    .bind(&req.currency)
    .bind(&raw)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(payment_id) = inserted else {
        return duplicate_result(tx, ctx, &charge).await;
    };

    let plan_row: Option<(String, Option<i32>)> = match &payload {
        Some(p) if anomaly.is_none() => {
            sqlx::query_as("select code, period_days from billing.plans where code = $1")
                .bind(&p.plan)
                .fetch_optional(&mut *tx)
                .await?
        }
        _ => None,
    };
    if anomaly.is_none() && plan_row.is_none() {
        anomaly = Some("unknown_plan");
    }
    let (Some(payload), Some((plan_code, period_days)), None) = (payload, plan_row, anomaly) else {
        return anomaly_result(tx, ctx, &req, payment_id, anomaly).await;
    };

    let expiration = req.subscription_expiration_date.and_then(to_utc);
    let period = period_days.map(|d| Duration::days(i64::from(d)));
    let renewed = if renewal {
        renew_subscription(&mut tx, ctx, &plan_code, period, expiration, &charge).await?
    } else {
        None
    };
    let (subscription, was_renewed) = match renewed {
        Some(sub) => (sub, true),
        None => (
            start_subscription(
                &mut tx, ctx, &plan_code, period, expiration, recurring, &charge,
            )
            .await?,
            false,
        ),
    };

    sqlx::query("update billing.payments set subscription_id = $2, payload = payload || $3 where id = $1")
        .bind(payment_id)
        .bind(subscription.id)
        .bind(serde_json::json!({ "renewal": was_renewed, "plan_code": plan_code, "kind": if payload.kind == Kind::Subscription { "subscription" } else { "one_time" } }))
        .execute(&mut *tx)
        .await?;
    events::emit(
        &mut tx,
        if was_renewed { topic::SUBSCRIPTION_RENEWED } else { topic::SUBSCRIPTION_ACTIVATED },
        Some(ctx.user_id),
        serde_json::json!({
            "subscription_id": subscription.id, "plan": plan_code, "source": "payment",
            "starts_at": subscription.starts_at, "ends_at": subscription.ends_at, "auto_renew": subscription.auto_renew,
            "payment_id": payment_id,
        }),
    )
    .await?;
    events::emit(
        &mut tx,
        topic::PAYMENT_RECORDED,
        Some(ctx.user_id),
        serde_json::json!({ "payment_id": payment_id, "amount": req.total_amount, "currency": req.currency, "plan": plan_code, "subscription_id": subscription.id, "renewal": was_renewed }),
    )
    .await?;
    if !was_renewed {
        referrals::grant_reward_on_first_payment(&mut tx, &cfg.referral, ctx.user_id).await?;
    }
    tx.commit().await?;
    Ok(RecordedPayment {
        payment_id,
        duplicate: false,
        anomaly: None,
        renewal: was_renewed,
        subscription: Some(subscription),
    })
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PaymentLookup {
    pub payment_id: i64,
    /// Telegram id пользователя (нужен для `refundStarPayment`); пусто, если пользователь удалён.
    pub telegram_id: Option<i64>,
    pub amount: i64,
    pub currency: String,
    pub status: String,
    pub subscription_id: Option<i64>,
    pub created_at: DateTime<Utc>,
}

pub async fn lookup_by_charge(db: &PgPool, charge_id: &str) -> Result<PaymentLookup, ApiError> {
    type Row = (
        i64,
        Option<String>,
        i64,
        String,
        String,
        Option<i64>,
        DateTime<Utc>,
    );
    let row: Option<Row> = sqlx::query_as(
        "select p.id, i.external_id, p.amount, p.currency, p.status, p.subscription_id, p.created_at
         from billing.payments p
         left join hub.identities i on i.user_id = p.user_id and i.provider = 'telegram'
         where p.provider = $1 and p.provider_charge_id = $2",
    )
    .bind(PROVIDER)
    .bind(charge_id)
    .fetch_optional(db)
    .await?;
    let r = row.ok_or_else(|| ApiError::NotFound("payment not found".into()))?;
    Ok(PaymentLookup {
        payment_id: r.0,
        telegram_id: r.1.and_then(|v| v.parse().ok()),
        amount: r.2,
        currency: r.3,
        status: r.4,
        subscription_id: r.5,
        created_at: r.6,
    })
}
