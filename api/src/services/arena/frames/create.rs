//! Новый набор: десять тайтлов разной известности и по двенадцать кадров из каждого, равномерно по списку источника.

use sqlx::types::Json;

use super::{SOURCE, StoredFrame, StoredTitle};
use crate::{
    error::ApiError,
    services::{
        catalog::source_search::provider_error,
        providers::{Call, Screenshot},
    },
    state::AppState,
};

const TITLES: usize = 10;
const FRAMES: usize = 12;
/// Кандидатов берём с запасом: у части тайтлов кадров мало.
const SPARE: i64 = 12;

/// Кадры через равные промежутки: подряд идущие часто из одной сцены.
fn spread(shots: Vec<Screenshot>) -> Vec<StoredFrame> {
    let n = shots.len();
    (0..FRAMES)
        .map(|i| &shots[i * n / FRAMES])
        .map(|s| StoredFrame {
            id: s.id.clone(),
            url: s.url.clone(),
            preview: s.preview.clone(),
        })
        .collect()
}

/// Собирает набор и возвращает его id. Половина тайтлов — известные, половина — из середины каталога; тайтлы прошлых наборов не повторяются.
pub async fn create(state: &AppState, admin: i64) -> Result<i64, ApiError> {
    let found: Vec<(i64, String, String, bool)> = sqlx::query_as(concat!(
        "with ranked as (
           select t.id, percent_rank() over (order by t.members) as place from catalog.titles t
           where t.release_status = 'released' and t.kind in ('tv', 'movie', 'ona', 'ova') and t.members > 0 and ",
        visible!("t"),
        "), fit as (
           select t.id, coalesce(nullif(t.name_ru, ''), t.name_orig) as name, x.external_id, r.place >= 0.85 as known
           from ranked r join catalog.titles t on t.id = r.id
           join catalog.title_external_ids x on x.title_id = t.id and x.provider = $1 and x.media_type = 'anime'
           where r.place >= 0.3 and t.score >= 7
             and not exists (select 1 from arena.frame_tests f, jsonb_array_elements(f.titles) o where (o->>'title_id')::bigint = t.id)
         ), numbered as (select *, row_number() over (partition by known order by random()) as n from fit)
         select id, name, external_id, known from numbered where n <= $2 order by n"
    ))
    .bind(SOURCE)
    .bind(SPARE)
    .fetch_all(&state.db)
    .await?;
    let provider = state
        .providers
        .get(SOURCE)
        .ok_or_else(|| ApiError::SourceUnavailable("shikimori is switched off".into()))?;
    let ids: Vec<String> = found.iter().map(|t| t.2.clone()).collect();
    let mut shots = provider
        .screenshots(Call::api(), &ids)
        .await
        .map_err(|e| provider_error(&e))?;
    let (mut known, mut other) = (Vec::new(), Vec::new());
    for (title_id, name, external, is_known) in found {
        let Some(list) = shots.remove(&external).filter(|s| s.len() >= FRAMES) else {
            continue;
        };
        let title = StoredTitle {
            title_id,
            name,
            frames: spread(list),
        };
        if is_known { &mut known } else { &mut other }.push(title);
    }
    // не хватило одной половины — добираем из другой
    let half = (TITLES / 2).max(TITLES.saturating_sub(other.len()));
    let mut titles: Vec<StoredTitle> = known.into_iter().take(half).collect();
    titles.extend(other.into_iter().take(TITLES - titles.len()));
    if titles.is_empty() {
        return Err(ApiError::Conflict(
            "the catalog has no new titles with enough screenshots".into(),
        ));
    }
    Ok(sqlx::query_scalar(
        "insert into arena.frame_tests (created_by, titles) values ($1, $2) returning id",
    )
    .bind(admin)
    .bind(Json(titles))
    .fetch_one(&state.db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_spread_over_the_whole_list_without_repeats() {
        let shots = |n: usize| {
            (0..n)
                .map(|i| Screenshot {
                    id: i.to_string(),
                    url: String::new(),
                    preview: String::new(),
                })
                .collect::<Vec<_>>()
        };
        for n in [12, 13, 40, 75] {
            let ids: Vec<usize> = spread(shots(n))
                .iter()
                .map(|f| f.id.parse().unwrap())
                .collect();
            assert_eq!(ids.len(), FRAMES);
            assert!(ids.windows(2).all(|w| w[0] < w[1]), "{n}: {ids:?}");
            assert!(ids[FRAMES - 1] >= n * 10 / 12, "{n}: {ids:?}");
        }
    }
}
