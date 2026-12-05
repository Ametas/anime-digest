//! Админка: общий список платежей с фильтрами. Возврат платежа из веба пока не делаем (в вебе будет другая оплата, решение владельца):
//! возвраты Stars по-прежнему делает бот-хаб.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::error::ApiError;

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PaymentListQuery {
    /// `all` (по умолчанию), `paid`, `refunded`, `failed`.
    pub status: Option<String>,
    /// Только платежи с аномалией (сохранены без выдачи доступа).
    pub anomaly: Option<bool>,
    /// Telegram id плательщика (точно) или id платежа Telegram (по началу).
    pub q: Option<String>,
    /// Постраничный обход: id последнего платежа прошлой страницы (`next_after`).
    pub after: Option<i64>,
    /// 1..=100, по умолчанию 25.
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PaymentListItem {
    pub id: i64,
    pub user_id: Option<i64>,
    pub telegram_id: Option<i64>,
    pub username: Option<String>,
    /// Какой подписке принадлежит платёж (если выдан доступ).
    pub plan_code: Option<String>,
    pub bot_code: String,
    pub amount: i64,
    pub currency: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub refunded_at: Option<DateTime<Utc>>,
    pub anomaly: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PaymentTotals {
    /// Платежей всего (без учёта фильтров).
    pub count: i64,
    /// Сумма оплаченных (`paid`) в Stars (`XTR`).
    pub paid_stars: i64,
    /// Сумма возвращённых (`refunded`) в Stars.
    pub refunded_stars: i64,
    /// Платежей с аномалией.
    pub anomalies: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PaymentList {
    pub items: Vec<PaymentListItem>,
    pub totals: PaymentTotals,
    pub next_after: Option<i64>,
}

type Row = (
    i64,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    i64,
    String,
    String,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<String>,
);

pub async fn list(db: &PgPool, q: &PaymentListQuery) -> Result<PaymentList, ApiError> {
    let status = q.status.as_deref().unwrap_or("all");
    if !["all", "paid", "refunded", "failed"].contains(&status) {
        return Err(ApiError::invalid(
            "status must be all, paid, refunded or failed",
        ));
    }
    let limit = q.limit.unwrap_or(25).clamp(1, 100);
    let text = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    // цифры — Telegram id плательщика; остальное — начало id платежа Telegram (служебные символы шаблона `%`, `_`, `\` ищутся буквально)
    let telegram = text.filter(|s| s.bytes().all(|b| b.is_ascii_digit()));
    let charge = text.filter(|_| telegram.is_none()).map(|s| {
        let escaped = s
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        format!("{escaped}%")
    });
    let mut rows: Vec<Row> = sqlx::query_as(
        "select p.id, p.user_id, i.external_id, i.username, s.plan_code, p.bot_code, p.amount, p.currency, p.status,
                p.created_at, p.refunded_at, p.payload->>'anomaly'
         from billing.payments p
         left join hub.identities i on i.user_id = p.user_id and i.provider = 'telegram'
         left join billing.subscriptions s on s.id = p.subscription_id
         where ($1 = 'all' or p.status = $1)
           and (not $2 or p.payload->>'anomaly' is not null)
           and ($3::text is null or i.external_id = $3)
           and ($4::text is null or p.provider_charge_id like $4)
           and ($5::bigint is null or p.id < $5)
         order by p.id desc
         limit $6",
    )
    .bind(status)
    .bind(q.anomaly.unwrap_or(false))
    .bind(telegram)
    .bind(charge)
    .bind(q.after)
    .bind(limit + 1)
    .fetch_all(db)
    .await?;
    let next_after = (rows.len() as i64 > limit).then(|| rows[limit as usize - 1].0);
    rows.truncate(limit as usize);
    let (count, paid, refunded, anomalies): (i64, i64, i64, i64) = sqlx::query_as(
        "select count(*),
                coalesce(sum(amount) filter (where status = 'paid' and currency = 'XTR'), 0)::bigint,
                coalesce(sum(amount) filter (where status = 'refunded' and currency = 'XTR'), 0)::bigint,
                count(*) filter (where payload->>'anomaly' is not null)
         from billing.payments",
    )
    .fetch_one(db)
    .await?;
    Ok(PaymentList {
        items: rows
            .into_iter()
            .map(|r| PaymentListItem {
                id: r.0,
                user_id: r.1,
                telegram_id: r.2.and_then(|t| t.parse().ok()),
                username: r.3,
                plan_code: r.4,
                bot_code: r.5,
                amount: r.6,
                currency: r.7,
                status: r.8,
                created_at: r.9,
                refunded_at: r.10,
                anomaly: r.11,
            })
            .collect(),
        totals: PaymentTotals {
            count,
            paid_stars: paid,
            refunded_stars: refunded,
            anomalies,
        },
        next_after,
    })
}
