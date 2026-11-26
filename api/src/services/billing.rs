//! Тарифы, счета, платежи Telegram Stars и подписки.
//!
//! Инварианты:
//! * платёж и подписка пишутся **одной транзакцией** вместе с событиями в outbox;
//! * запись платежа идемпотентна по `(provider, provider_charge_id)`: повтор возвращает прежний результат;
//! * изменения подписок одного пользователя сериализуются advisory-блокировкой, поэтому параллельные оплаты
//!   не перекрываются и оплаченное время не теряется;
//! * сумму, тариф и срок определяет сервер; доверять нечему, кроме подписи payload (см. `payload`).

use chrono::{DateTime, Duration, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;

use super::{
    events::{self, topic},
    payload::{self, InvoicePayload, Kind, PayloadError},
    referrals,
};
use crate::{
    auth::AuthContext,
    config::{BillingMode, Config, SUBSCRIPTION_PERIOD_SECS},
    error::ApiError,
};

/// Строка фичи тарифа: тариф, ключ, вид, описание, включена, лимит, период.
type FeatureRow = (
    String,
    String,
    String,
    Option<String>,
    bool,
    Option<i64>,
    String,
);
/// Платёж при возврате: id, пользователь, подписка, статус, сумма.
type RefundRow = (i64, Option<i64>, Option<i64>, String, i64);

pub const PROVIDER: &str = "telegram_stars";
pub const CURRENCY: &str = "XTR";
/// Максимальная цена подписки Stars по документации Telegram.
const MAX_SUBSCRIPTION_PRICE: i32 = 10_000;
/// Сколько после окончания ещё считаем, что приходящее продление относится к той же подписке.
const LATE_RENEWAL_DAYS: i32 = 7;

// ---------- тарифы ----------

#[derive(Debug, Serialize, ToSchema)]
pub struct PlanFeature {
    pub key: String,
    pub kind: String,
    pub description: Option<String>,
    pub enabled: bool,
    /// Предел; пусто = безлимит (если `enabled`).
    pub limit: Option<i64>,
    pub period: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PlanInfo {
    pub code: String,
    pub name: String,
    pub rank: i32,
    pub price_stars: i32,
    /// Пусто = бессрочный.
    pub period_days: Option<i32>,
    pub features: Vec<PlanFeature>,
}

pub async fn list_plans(db: &PgPool) -> Result<Vec<PlanInfo>, ApiError> {
    let plans: Vec<(String, String, i32, i32, Option<i32>)> = sqlx::query_as(
        "select code, name, rank, price_stars, period_days from billing.plans where is_active order by rank",
    )
    .fetch_all(db)
    .await?;
    let codes: Vec<String> = plans.iter().map(|p| p.0.clone()).collect();
    let features: Vec<FeatureRow> = sqlx::query_as(
        "select pf.plan_code, f.key, f.kind, f.description, pf.enabled, pf.int_limit, f.period
         from billing.plan_features pf join billing.features f on f.key = pf.feature_key
         where pf.plan_code = any($1) order by f.key",
    )
    .bind(&codes)
    .fetch_all(db)
    .await?;
    Ok(plans
        .into_iter()
        .map(|(code, name, rank, price_stars, period_days)| PlanInfo {
            features: features
                .iter()
                .filter(|f| f.0 == code)
                .map(|f| PlanFeature {
                    key: f.1.clone(),
                    kind: f.2.clone(),
                    description: f.3.clone(),
                    enabled: f.4,
                    limit: f.5,
                    period: f.6.clone(),
                })
                .collect(),
            code,
            name,
            rank,
            price_stars,
            period_days,
        })
        .collect())
}

// ---------- подписки ----------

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
async fn next_period_start(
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

// ---------- счёт ----------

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

// ---------- pre-checkout ----------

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

async fn has_renewable_subscription(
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

// ---------- запись платежа ----------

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

fn to_utc(unix: i64) -> Option<DateTime<Utc>> {
    Utc.timestamp_opt(unix, 0).single()
}

/// Тариф единственной подходящей автопродляемой подписки пользователя (для продления с нечитаемым payload).
async fn renewable_plan(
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

    // Документация Telegram не гарантирует, что продление приходит с прежним payload. Поэтому продление с нечитаемым
    // payload не бросаем (пользователь заплатил): привязываем к его единственной автопродляемой подписке и помечаем
    // как непроверенное. Чужой пользователь в payload по-прежнему аномалия.
    let mut payload_unverified = false;
    let decoded = InvoicePayload::decode(&cfg.payload_secret, &req.invoice_payload);
    let (payload, mut anomaly): (Option<InvoicePayload>, Option<&str>) = match decoded {
        Ok(p) if p.user_id == ctx.user_id => (Some(p), None),
        Ok(_) => (None, Some("user_mismatch")),
        Err(err) => {
            let fallback = if renewal {
                renewable_plan(&mut tx, ctx.user_id).await?
            } else {
                None
            };
            match fallback {
                Some(plan) => {
                    payload_unverified = true;
                    let synthetic = InvoicePayload {
                        kind: Kind::Subscription,
                        user_id: ctx.user_id,
                        plan,
                        amount: req.total_amount,
                        exp: 0,
                    };
                    (Some(synthetic), None)
                }
                None => (
                    None,
                    Some(if err == PayloadError::BadSignature {
                        "bad_signature"
                    } else {
                        "malformed_payload"
                    }),
                ),
            }
        }
    };
    if anomaly.is_none() && req.currency != CURRENCY {
        anomaly = Some("currency_mismatch");
    }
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
        // Дубликат: возвращаем то, что записали в первый раз.
        let existing: (i64, Option<i64>, Option<i64>, serde_json::Value) = sqlx::query_as(
            "select id, user_id, subscription_id, payload from billing.payments where provider = $1 and provider_charge_id = $2",
        )
        .bind(PROVIDER)
        .bind(&charge)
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
        return Ok(RecordedPayment {
            payment_id: existing.0,
            duplicate: true,
            anomaly: stored["anomaly"].as_str().map(str::to_string),
            renewal: stored["renewal"].as_bool().unwrap_or(false),
            subscription,
        });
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

    // Аномалия: деньги списаны, доступ не выдаём, платёж остаётся видимым для разбора вручную.
    let (Some(payload), Some((plan_code, period_days)), None) = (payload, plan_row, anomaly) else {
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
        return Ok(RecordedPayment {
            payment_id,
            duplicate: false,
            anomaly: anomaly.map(str::to_string),
            renewal: false,
            subscription: None,
        });
    };

    let expiration = req.subscription_expiration_date.and_then(to_utc);
    let period = period_days.map(|d| Duration::days(i64::from(d)));
    let mut renewed: Option<SubscriptionInfo> = None;

    if renewal {
        // Продление автоплатежом: та же подписка (на тариф из payload). Совпадение по пользователю и тарифу,
        // потому что документация не гарантирует, что payload при продлении тот же.
        let current: Option<(i64, Option<DateTime<Utc>>)> = sqlx::query_as(
            "select id, ends_at from billing.subscriptions
             where user_id = $1 and plan_code = $2 and auto_renew and source = 'payment'
               and (status = 'active' or ends_at > now() - make_interval(days => $3))
             order by ends_at desc nulls last limit 1 for update",
        )
        .bind(ctx.user_id)
        .bind(&plan_code)
        .bind(LATE_RENEWAL_DAYS)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((id, ends_at)) = current {
            let base = ends_at.unwrap_or_else(Utc::now).max(Utc::now());
            let computed = base + period.unwrap_or_else(|| Duration::days(30));
            let new_end = expiration.map_or(computed, |e| e.max(computed));
            renewed = sqlx::query_as(concat!(
                "update billing.subscriptions set status = 'active', ends_at = $2,
                        provider_subscription_id = coalesce(provider_subscription_id, $3)
                 where id = $1 returning ",
                sub_cols!()
            ))
            .bind(id)
            .bind(new_end)
            .bind(&charge)
            .fetch_optional(&mut *tx)
            .await?;
        }
    }

    let (subscription, was_renewed) = if let Some(sub) = renewed {
        (sub, true)
    } else {
        // Новая подписка: либо первый платёж, либо разовая покупка, либо продление без найденной подписки.
        // Сначала закрываем устаревшую автопродляемую строку, иначе уникальный индекс не даст создать новую.
        let stale: Vec<i64> = sqlx::query_scalar(
            "update billing.subscriptions set status = 'expired'
             where user_id = $1 and plan_code = $2 and status = 'active' and auto_renew
               and ends_at is not null and ends_at + billing.renewal_grace() <= now()
             returning id",
        )
        .bind(ctx.user_id)
        .bind(&plan_code)
        .fetch_all(&mut *tx)
        .await?;
        for id in stale {
            events::emit(
                &mut tx,
                topic::SUBSCRIPTION_EXPIRED,
                Some(ctx.user_id),
                serde_json::json!({ "subscription_id": id, "plan": plan_code }),
            )
            .await?;
        }

        let start = next_period_start(&mut tx, ctx.user_id, &plan_code)
            .await?
            .unwrap_or_else(Utc::now);
        let computed = period.map(|p| start + p);
        let ends_at = match (computed, expiration) {
            (Some(c), Some(e)) if recurring => Some(c.max(e)),
            (c, _) => c,
        };
        let created: SubscriptionInfo = sqlx::query_as(concat!(
            "insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at, auto_renew, provider_subscription_id)
             values ($1, $2, 'active', 'payment', $3, $4, $5, $6)
             returning ", sub_cols!()
        ))
        .bind(ctx.user_id)
        .bind(&plan_code)
        .bind(start)
        .bind(ends_at)
        .bind(recurring)
        .bind(recurring.then_some(&charge))
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(db) if db.is_unique_violation() => {
                ApiError::Conflict("an active auto-renewing subscription for this plan already exists".into())
            }
            _ => ApiError::from(e),
        })?;
        (created, false)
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

// ---------- возврат ----------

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

// ---------- подписка пользователя: отмена и возобновление автопродления ----------

#[derive(Debug, Serialize, ToSchema)]
pub struct PaymentSubscription {
    pub subscription: SubscriptionInfo,
    /// Charge id платежей подписки, от нового к старому: для `editUserStarSubscription`. Какой именно принимает Telegram
    /// (первый или любой), документация не уточняет, поэтому бот пробует по порядку.
    pub charge_ids: Vec<String>,
}

async fn current_payment_subscription(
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
