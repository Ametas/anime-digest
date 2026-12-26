use super::*;

/// Строка фичи тарифа: тариф, ключ, вид, описание, включена, лимит, период.
pub(super) type FeatureRow = (
    String,
    String,
    String,
    Option<String>,
    bool,
    Option<i64>,
    String,
);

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

/// `hidden` — ключи, которых в тарифе пока не показываем (`diary::hidden_features`).
pub async fn list_plans(db: &PgPool, hidden: &[&str]) -> Result<Vec<PlanInfo>, ApiError> {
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
                .filter(|f| f.0 == code && !hidden.contains(&f.1.as_str()))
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
