//! «Вернуться к отложенному»: записи дневника в статусе «отложено», с которых пора продолжить. Порядок — по тому, как зашла остальная франшиза
//! (средний сигнал вкуса по её оценённым и досмотренным тайтлам), потом по давности. Франшиза, которая явно не зашла, не предлагается.
//! Без нейросети; один тайтл — одна запись дневника, решений правил здесь нет (тайтл уже в дневнике).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::taste::{self, TitleSignal};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            brief::{TitleBrief, TitleBriefRow},
            personal,
        },
        diary::Status,
        providers::ProvidersConfig,
    },
};

pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 50;
/// Франшиза со средним сигналом ниже этого (шкала пользователя, −1…1) не зашла: возвращаться к ней не предлагаем.
const NOT_WORTH_RETURNING: f64 = -0.5;

/// Отложенный тайтл.
#[derive(Debug, Serialize, ToSchema)]
pub struct OnHoldItem {
    pub title: TitleBrief,
    /// Сколько серий уже просмотрено.
    pub progress: i32,
    /// Когда запись последний раз менялась (когда отложили).
    pub held_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OnHoldTitles {
    pub items: Vec<OnHoldItem>,
}

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    title_id: i64,
    progress: i32,
    updated_at: DateTime<Utc>,
}

/// Средний сигнал франшизы по её тайтлам с вердиктом (оценка, «просмотрено», «брошено»); без данных — `0`. Отложенное без оценки вердикта не несёт.
fn franchise_scores(titles: &[TitleSignal]) -> HashMap<i64, f64> {
    let mut acc: HashMap<i64, (f64, f64)> = HashMap::new();
    for t in titles
        .iter()
        .filter(|t| t.status != Status::OnHold || t.rating.is_some())
    {
        let slot = acc.entry(t.franchise.unwrap_or(-t.title_id)).or_default();
        slot.0 += t.signal;
        slot.1 += 1.0;
    }
    acc.into_iter().map(|(k, (sum, n))| (k, sum / n)).collect()
}

/// Отложенное пользователя в порядке «к чему вернуться». `limit` — 1..=[`MAX_LIMIT`].
pub async fn list(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    limit: i64,
) -> Result<OnHoldTitles, ApiError> {
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_LIMIT}")));
    }
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", e.title_id, e.progress, e.updated_at
         from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.status = 'on_hold' and ",
        visible!("t")
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Ok(OnHoldTitles { items: Vec::new() });
    }
    let profile = taste::load(db, user_id).await?;
    let scores = franchise_scores(&profile.titles);
    let franchise_of: HashMap<i64, Option<i64>> = profile
        .titles
        .iter()
        .map(|t| (t.title_id, t.franchise))
        .collect();
    let mut ranked: Vec<(f64, Row)> = rows
        .into_iter()
        .map(|r| {
            let key = franchise_of
                .get(&r.title_id)
                .copied()
                .flatten()
                .unwrap_or(-r.title_id);
            (scores.get(&key).copied().unwrap_or(0.0), r)
        })
        .filter(|(score, _)| *score >= NOT_WORTH_RETURNING)
        .collect();
    ranked.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(b.1.updated_at.cmp(&a.1.updated_at))
            .then(a.1.title_id.cmp(&b.1.title_id))
    });
    ranked.truncate(limit as usize);
    let mut items: Vec<OnHoldItem> = ranked
        .into_iter()
        .map(|(_, r)| OnHoldItem {
            title: r.title.into(),
            progress: r.progress,
            held_at: r.updated_at,
        })
        .collect();
    personal::decorate_briefs(
        db,
        cfg,
        user_id,
        items.iter_mut().map(|i| &mut i.title).collect(),
    )
    .await?;
    Ok(OnHoldTitles { items })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::recommend::taste::Affinity;

    fn t(
        id: i64,
        franchise: Option<i64>,
        status: Status,
        rating: Option<i16>,
        signal: f64,
    ) -> TitleSignal {
        TitleSignal {
            title_id: id,
            signal,
            affinity: Affinity::of(signal),
            name: format!("t{id}"),
            status,
            rating,
            franchise,
            features: Vec::new(),
        }
    }

    #[test]
    fn a_franchise_is_scored_by_its_titles_with_a_verdict_and_held_ones_without_rating_do_not_count()
     {
        let scores = franchise_scores(&[
            t(1, Some(7), Status::Completed, Some(9), 0.8),
            t(2, Some(7), Status::Dropped, Some(4), -0.4),
            t(3, Some(7), Status::OnHold, None, 0.0),
            t(4, None, Status::OnHold, None, 0.0),
        ]);
        assert!((scores[&7] - 0.2).abs() < 1e-9);
        assert!(
            !scores.contains_key(&-4),
            "отложенное без оценки и без соседей данных не даёт"
        );
    }
}
