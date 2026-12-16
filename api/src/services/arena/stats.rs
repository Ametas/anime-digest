//! Сводка арены: по каждой модели — исходы оценённых диалогов, средняя стоимость и задержка хода, доля кэша во входе.

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::error::ApiError;

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct ArenaModelStats {
    pub model: String,
    /// Версия системного промпта, на которой сыграны эти диалоги.
    pub prompt_version: String,
    /// Усилие Claude у этой модели в этих диалогах (`null` — умолчание модели или настройки нет).
    pub effort: Option<String>,
    /// Оценённых диалогов с этой моделью.
    pub battles: i64,
    pub wins: i64,
    pub losses: i64,
    pub ties: i64,
    /// Диалоги, где обе модели плохи (у одиночного диалога — ответ плохой).
    pub bad: i64,
    /// Одиночные диалоги, оценённые «хорошо».
    pub good: i64,
    /// Средняя стоимость хода, доллары; `null` — цена неизвестна.
    pub avg_cost: Option<f64>,
    pub avg_latency_ms: Option<f64>,
    pub avg_output_tokens: Option<f64>,
    /// Доля входных токенов, прочитанных из кэша: ноль на повторных запросах значит, что кэширование не работает.
    pub cache_share: Option<f64>,
    /// Ходов, где модель не ответила (ошибка поставщика).
    pub errors: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaStats {
    pub models: Vec<ArenaModelStats>,
}

pub async fn stats(db: &PgPool, owner_id: i64) -> Result<ArenaStats, ApiError> {
    let models: Vec<ArenaModelStats> = sqlx::query_as(
        "with sides as (
             select b.id, b.prompt_version, b.effort_a as effort, b.model_a as model, 'a' as side, b.vote, t.cost_a::float8 as cost, t.latency_a_ms as latency, t.usage_a as usage, t.error_a as error
             from arena.battles b join arena.turns t on t.battle_id = b.id where b.owner_id = $1 and b.vote is not null
             union all
             select b.id, b.prompt_version, b.effort_b, b.model_b, 'b', b.vote, t.cost_b::float8, t.latency_b_ms, t.usage_b, t.error_b
             from arena.battles b join arena.turns t on t.battle_id = b.id where b.owner_id = $1 and b.vote is not null and b.model_b is not null
         )
         select model, prompt_version, effort,
                count(distinct id) filter (where vote is not null) as battles,
                count(distinct id) filter (where vote = side) as wins,
                count(distinct id) filter (where vote in ('a', 'b') and vote <> side) as losses,
                count(distinct id) filter (where vote = 'tie') as ties,
                count(distinct id) filter (where vote = 'bad') as bad,
                count(distinct id) filter (where vote = 'good') as good,
                avg(cost) as avg_cost,
                avg(latency)::float8 as avg_latency_ms,
                avg((usage ->> 'output')::float8) as avg_output_tokens,
                case when sum((usage ->> 'input')::float8 + (usage ->> 'cache_read')::float8 + (usage ->> 'cache_write')::float8) > 0
                     then sum((usage ->> 'cache_read')::float8)
                          / sum((usage ->> 'input')::float8 + (usage ->> 'cache_read')::float8 + (usage ->> 'cache_write')::float8) end as cache_share,
                count(*) filter (where error is not null) as errors
         from sides group by prompt_version, model, effort order by prompt_version desc, wins desc, battles desc, model, effort",
    )
    .bind(owner_id)
    .fetch_all(db)
    .await?;
    Ok(ArenaStats { models })
}
