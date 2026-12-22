//! Учёт расходов на модели: счётчик клиента пишет дневные суммы, админка читает сводку за период.
use super::{Llm, Meter, ModelSpec, Price, Spent, Usage, registry};
use crate::error::ApiError;
use chrono::NaiveDate;
use serde::Serialize;
use sqlx::PgPool;
use std::{collections::BTreeMap, sync::Arc};
use utoipa::ToSchema;

/// Счётчик для клиента моделей. Запись идёт в фоне: сбой учёта не должен задержать или сорвать ответ.
pub fn meter(db: PgPool) -> Meter {
    Arc::new(move |spent: Spent| {
        let db = db.clone();
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        runtime.spawn(async move {
            if let Err(err) = record(&db, &spent).await {
                tracing::error!(model=%spent.model,error=%err,"llm usage is not recorded");
            }
        });
    })
}

pub async fn record(db: &PgPool, s: &Spent) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into arena.llm_usage(day,connection,key_tail,model,purpose,priced,requests,failures,input,output,cache_read,cache_write,cost)
        values((now() at time zone 'Europe/Moscow')::date,$1,$2,$3,$4,$5,1,$6,$7,$8,$9,$10,$11::float8::numeric)
        on conflict (day,connection,key_tail,model,purpose,priced) do update set
            requests=llm_usage.requests+1,failures=llm_usage.failures+excluded.failures,
            input=llm_usage.input+excluded.input,output=llm_usage.output+excluded.output,
            cache_read=llm_usage.cache_read+excluded.cache_read,cache_write=llm_usage.cache_write+excluded.cache_write,
            cost=llm_usage.cost+excluded.cost",
    )
    .bind(&s.connection)
    .bind(&s.key_tail)
    .bind(&s.model)
    .bind(s.purpose)
    // у неудачного запроса нет расхода, поэтому и цена ему не нужна
    .bind(s.cost.is_some() || !s.ok)
    .bind(i64::from(!s.ok))
    .bind(s.usage.input)
    .bind(s.usage.output)
    .bind(s.usage.cache_read)
    .bind(s.usage.cache_write)
    .bind(s.cost.unwrap_or(0.0))
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Default, Serialize, ToSchema)]
pub struct LlmSpend {
    pub requests: i64,
    /// Запросы без ответа: ошибка или истёкшее ожидание.
    pub failures: i64,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    /// Доллары. Включает оценку по нынешней цене для запросов, сделанных до её указания.
    pub cost: f64,
    /// Запросы, стоимость которых неизвестна: у модели нет цены.
    pub unpriced: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LlmDay {
    pub day: NaiveDate,
    pub spend: LlmSpend,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LlmModelSpend {
    pub connection: String,
    /// Последние знаки ключа; пусто — расход посчитан до появления учёта по ключам.
    pub key_tail: String,
    pub model: String,
    pub spend: LlmSpend,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LlmPurposeSpend {
    /// `arena`, `site`, `channel` или `tags`.
    pub purpose: String,
    pub spend: LlmSpend,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LlmUsage {
    pub days: i32,
    pub total: LlmSpend,
    /// Все дни периода подряд, включая пустые.
    pub by_day: Vec<LlmDay>,
    /// По подключению, ключу и модели: дорогие первыми.
    pub models: Vec<LlmModelSpend>,
    pub purposes: Vec<LlmPurposeSpend>,
}

#[derive(sqlx::FromRow)]
struct Row {
    day: NaiveDate,
    connection: String,
    key_tail: String,
    model: String,
    purpose: String,
    priced: bool,
    requests: i64,
    failures: i64,
    input: i64,
    output: i64,
    cache_read: i64,
    cache_write: i64,
    cost: f64,
}

impl Row {
    fn spend(&self, price: Option<Price>) -> LlmSpend {
        let usage = Usage {
            input: self.input,
            output: self.output,
            cache_read: self.cache_read,
            cache_write: self.cache_write,
        };
        let estimate = if self.priced { None } else { usage.cost(price) };
        LlmSpend {
            requests: self.requests,
            failures: self.failures,
            input: self.input,
            output: self.output,
            cache_read: self.cache_read,
            cache_write: self.cache_write,
            cost: self.cost + estimate.unwrap_or(0.0),
            unpriced: if self.priced || estimate.is_some() {
                0
            } else {
                self.requests - self.failures
            },
        }
    }
}

impl LlmSpend {
    fn add(&mut self, o: &LlmSpend) {
        self.requests += o.requests;
        self.failures += o.failures;
        self.input += o.input;
        self.output += o.output;
        self.cache_read += o.cache_read;
        self.cache_write += o.cache_write;
        self.cost += o.cost;
        self.unpriced += o.unpriced;
    }
}

/// Сводка за последние `days` дней по Москве, включая сегодня.
pub async fn summary(db: &PgPool, llm: &Llm, days: i32) -> Result<LlmUsage, ApiError> {
    if !(1..=366).contains(&days) {
        return Err(ApiError::invalid("days must be from 1 to 366"));
    }
    let active = registry::load(db, llm).await?;
    let price = |id: &str| active.config().model(id).and_then(|m: &ModelSpec| m.price);
    let today = (chrono::Utc::now() + chrono::Duration::hours(3)).date_naive();
    let from = today - chrono::Duration::days(i64::from(days) - 1);
    let rows: Vec<Row> = sqlx::query_as(
        "select day,connection,key_tail,model,purpose,priced,requests,failures,input,output,cache_read,cache_write,cost::float8 as cost
        from arena.llm_usage where day between $1 and $2",
    )
    .bind(from)
    .bind(today)
    .fetch_all(db)
    .await?;
    let mut total = LlmSpend::default();
    let mut by_day: BTreeMap<NaiveDate, LlmSpend> = from
        .iter_days()
        .take_while(|d| *d <= today)
        .map(|d| (d, LlmSpend::default()))
        .collect();
    let mut models: BTreeMap<(String, String, String), LlmSpend> = BTreeMap::new();
    let mut purposes: BTreeMap<String, LlmSpend> = BTreeMap::new();
    for row in rows {
        let spend = row.spend(price(&row.model));
        total.add(&spend);
        by_day.entry(row.day).or_default().add(&spend);
        purposes.entry(row.purpose).or_default().add(&spend);
        models
            .entry((row.connection, row.key_tail, row.model))
            .or_default()
            .add(&spend);
    }
    let order = |a: &LlmSpend, b: &LlmSpend| {
        b.cost
            .total_cmp(&a.cost)
            .then((b.input + b.output).cmp(&(a.input + a.output)))
    };
    let mut models: Vec<_> = models
        .into_iter()
        .map(|((connection, key_tail, model), spend)| LlmModelSpend {
            connection,
            key_tail,
            model,
            spend,
        })
        .collect();
    models.sort_by(|a, b| order(&a.spend, &b.spend));
    let mut purposes: Vec<_> = purposes
        .into_iter()
        .map(|(purpose, spend)| LlmPurposeSpend { purpose, spend })
        .collect();
    purposes.sort_by(|a, b| order(&a.spend, &b.spend));
    Ok(LlmUsage {
        days,
        total,
        by_day: by_day
            .into_iter()
            .map(|(day, spend)| LlmDay { day, spend })
            .collect(),
        models,
        purposes,
    })
}
