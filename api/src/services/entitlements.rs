//! Доступ и лимиты пользователя на основе представлений `billing.v_user_plan` и `billing.v_user_features`.
//! Данные всегда свежие (кеша нет). Лимиты проверяет этот слой, а не БД.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::error::ApiError;

#[derive(Debug, Serialize, ToSchema)]
pub struct PlanState {
    pub code: String,
    pub name: String,
    /// Конец подписки; пусто у бессрочной и у `free`.
    pub ends_at: Option<DateTime<Utc>>,
    pub auto_renew: Option<bool>,
    /// `payment`, `grant`, `promo`, `referral`; пусто у `free`.
    pub source: Option<String>,
    pub subscription_id: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema, Clone)]
pub struct FeatureState {
    pub key: String,
    /// `flag` или `limit`.
    pub kind: String,
    pub description: Option<String>,
    pub enabled: bool,
    /// Предел лимитной фичи; пусто = безлимит (если `enabled`).
    pub limit: Option<i64>,
    /// `none`, `day`, `month`: как сбрасывается счётчик.
    pub period: String,
    /// Израсходовано в текущем периоде (только у лимитных).
    pub used: Option<i64>,
    /// Сколько осталось; пусто = безлимит или не лимитная фича.
    pub remaining: Option<i64>,
    /// Начало текущего периода в часовом поясе пользователя (у `period = none` фиксированная дата 1970-01-01).
    pub period_start: Option<NaiveDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Entitlements {
    pub plan: PlanState,
    pub features: Vec<FeatureState>,
}

pub async fn plan_state(db: &PgPool, user_id: i64) -> Result<PlanState, ApiError> {
    type Row = (
        String,
        Option<String>,
        Option<DateTime<Utc>>,
        Option<bool>,
        Option<String>,
        Option<i64>,
    );
    let row: Option<Row> = sqlx::query_as(
        "select up.plan_code, p.name, up.plan_ends_at, up.auto_renew, up.source, up.subscription_id
         from billing.v_user_plan up left join billing.plans p on p.code = up.plan_code
         where up.user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let r = row.ok_or_else(|| ApiError::NotFound("user not found".into()))?;
    Ok(PlanState {
        name: r.1.unwrap_or_else(|| r.0.clone()),
        code: r.0,
        ends_at: r.2,
        auto_renew: r.3,
        source: r.4,
        subscription_id: r.5,
    })
}

type FeatureRow = (
    String,
    String,
    Option<String>,
    bool,
    Option<i64>,
    String,
    Option<NaiveDate>,
    Option<i64>,
);

macro_rules! feature_select {
    () => {
        "
    select vf.feature_key, vf.kind, ft.description, vf.enabled, vf.int_limit, vf.period,
           case when vf.kind = 'limit' then billing.current_period_start(vf.period, u.timezone) end,
           case when vf.kind = 'limit' then coalesce(uc.used, 0) end
    from billing.v_user_features vf
    join hub.users u on u.id = vf.user_id
    join billing.features ft on ft.key = vf.feature_key
    left join billing.usage_counters uc
           on uc.user_id = vf.user_id and uc.feature_key = vf.feature_key
          and uc.period_start = billing.current_period_start(vf.period, u.timezone)
    where vf.user_id = $1"
    };
}

fn feature_from_row(r: FeatureRow) -> FeatureState {
    let remaining = match (r.1.as_str(), r.3, r.4, r.7) {
        ("limit", true, Some(limit), Some(used)) => Some((limit - used).max(0)),
        _ => None,
    };
    FeatureState {
        key: r.0,
        kind: r.1,
        description: r.2,
        enabled: r.3,
        limit: r.4,
        period: r.5,
        used: r.7,
        remaining,
        period_start: r.6,
    }
}

pub async fn entitlements(db: &PgPool, user_id: i64) -> Result<Entitlements, ApiError> {
    let plan = plan_state(db, user_id).await?;
    let rows: Vec<FeatureRow> =
        sqlx::query_as(concat!(feature_select!(), " order by vf.feature_key"))
            .bind(user_id)
            .fetch_all(db)
            .await?;
    Ok(Entitlements {
        plan,
        features: rows.into_iter().map(feature_from_row).collect(),
    })
}

pub async fn feature(
    db: &PgPool,
    user_id: i64,
    key: &str,
) -> Result<Option<FeatureState>, ApiError> {
    let row: Option<FeatureRow> =
        sqlx::query_as(concat!(feature_select!(), " and vf.feature_key = $2"))
            .bind(user_id)
            .bind(key)
            .fetch_optional(db)
            .await?;
    Ok(row.map(feature_from_row))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UsageRequest {
    /// Сколько единиц потребить (по умолчанию 1, от 1 до 1000).
    pub amount: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UsageResult {
    pub key: String,
    pub used: i64,
    pub limit: Option<i64>,
    pub remaining: Option<i64>,
    pub period: String,
    pub period_start: NaiveDate,
}

/// Потребляет лимит атомарно: счётчик увеличивается не выше предела **одной SQL-операцией**
/// (`INSERT … ON CONFLICT DO UPDATE … WHERE used + n <= limit`), без цикла «прочитал, проверил, записал».
/// Параллельные запросы сериализуются блокировкой строки счётчика; при 50 запросах и лимите 10 ровно 10 успешных.
/// Период считается в часовом поясе пользователя (`billing.current_period_start`).
pub async fn consume(
    db: &PgPool,
    user_id: i64,
    key: &str,
    amount: Option<i64>,
) -> Result<UsageResult, ApiError> {
    let amount = amount.unwrap_or(1);
    if !(1..=1000).contains(&amount) {
        return Err(ApiError::invalid("amount must be between 1 and 1000"));
    }
    let row: Option<(i64, NaiveDate, Option<i64>, String)> = sqlx::query_as(
        "with f as (
             select vf.enabled, vf.int_limit, vf.kind, vf.period,
                    billing.current_period_start(vf.period, u.timezone) as ps
             from billing.v_user_features vf join hub.users u on u.id = vf.user_id
             where vf.user_id = $1 and vf.feature_key = $2
         ), ins as (
             insert into billing.usage_counters as uc (user_id, feature_key, period_start, used)
             select $1, $2, f.ps, $3 from f
             where f.kind = 'limit' and f.enabled and (f.int_limit is null or $3 <= f.int_limit)
             on conflict (user_id, feature_key, period_start) do update
                set used = uc.used + excluded.used
              where (select int_limit from f) is null or uc.used + excluded.used <= (select int_limit from f)
             returning used, period_start
         )
         select ins.used, ins.period_start, f.int_limit, f.period from ins cross join f",
    )
    .bind(user_id)
    .bind(key)
    .bind(amount)
    .fetch_optional(db)
    .await?;

    if let Some((used, period_start, limit, period)) = row {
        return Ok(UsageResult {
            key: key.to_string(),
            used,
            remaining: limit.map(|l| (l - used).max(0)),
            limit,
            period,
            period_start,
        });
    }

    // Не прошло: выясняем причину (уже после атомарной операции, только для сообщения об ошибке).
    match feature(db, user_id, key).await? {
        None => Err(ApiError::NotFound(format!("feature {key} not found"))),
        Some(f) if f.kind != "limit" => Err(ApiError::invalid(format!(
            "feature {key} is a flag, not a limit"
        ))),
        Some(f) if !f.enabled => Err(ApiError::FeatureDisabled {
            feature: key.to_string(),
        }),
        Some(f) => Err(ApiError::LimitExceeded {
            feature: key.to_string(),
            limit: f.limit,
            used: f.used.unwrap_or(0),
        }),
    }
}
