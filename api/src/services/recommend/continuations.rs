//! «Продолжения»: тайтлы, которые продолжают то, что пользователь уже смотрит или досмотрел, а в дневнике их нет («вышел второй сезон»).
//! Без нейросети: кандидаты — тайтлы тех же франшиз, решение по каждому принимают правила `rules` (одно место для всех рекомендаций).

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::rules::{self, Label, Options, Verdict};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            brief::{TitleBrief, TitleBriefRow},
            personal,
        },
        providers::{MediaType, ProvidersConfig},
    },
};

/// Сколько кандидатов из франшиз пользователя проверяем за раз (защита от очень больших дневников).
const MAX_CANDIDATES: i64 = 500;
/// Сколько продолжений отдаём по умолчанию и не больше скольких.
pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 50;

/// Продолжение тайтла из дневника.
#[derive(Debug, Serialize, ToSchema)]
pub struct Continuation {
    /// Предлагаемый тайтл (следующая часть основной истории).
    pub title: TitleBrief,
    /// Тайтл дневника, продолжением которого он является.
    pub after: TitleBrief,
    /// Предыдущая часть ещё смотрится или отложена (иначе досмотрена).
    pub in_progress: bool,
    /// Решение опирается на догадку по виду тайтла: у части франшизы признака «побочная история» ещё нет.
    pub approximate: bool,
    /// Когда выйдет следующая серия (только у идущих).
    pub next_episode_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Continuations {
    /// Свежие сверху: по последнему действию пользователя с предыдущей частью.
    pub items: Vec<Continuation>,
}

/// Тайтл из каталога с датами, нужными для порядка и подписи.
struct Loaded {
    brief: TitleBrief,
    next_episode_at: Option<DateTime<Utc>>,
    aired_on: Option<NaiveDate>,
}

#[derive(FromRow)]
struct BriefRow {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    next_episode_at: Option<DateTime<Utc>>,
    aired_on: Option<NaiveDate>,
}

/// Видимые тайтлы тех франшиз, где у пользователя есть начатая запись; самих их в дневнике нет.
async fn franchise_parts(db: &PgPool, user_id: i64) -> Result<Vec<i64>, ApiError> {
    Ok(sqlx::query_scalar(concat!(
        "select distinct t.id
         from diary.entries e
         join catalog.franchise_titles fe on fe.title_id = e.title_id
         join catalog.franchise_titles ft on ft.franchise_id = fe.franchise_id
         join catalog.titles t on t.id = ft.title_id and ",
        visible!("t"),
        "
         where e.user_id = $1 and e.status <> 'planned'
           and not exists (select 1 from diary.entries x where x.user_id = $1 and x.title_id = t.id)
         limit $2"
    ))
    .bind(user_id)
    .bind(MAX_CANDIDATES)
    .fetch_all(db)
    .await?)
}

/// То же для манги: прямые связи «следующая часть».
async fn next_manga(db: &PgPool, user_id: i64) -> Result<Vec<i64>, ApiError> {
    Ok(sqlx::query_scalar(concat!(
        "select distinct t.id
         from diary.entries e
         join catalog.v_manga_sequels l on l.title_id = e.title_id
         join catalog.titles t on t.id = l.next_id and ",
        visible_any!("t"),
        "
         where e.user_id = $1 and e.status <> 'planned'
           and not exists (select 1 from diary.entries x where x.user_id = $1 and x.title_id = t.id)
         limit $2"
    ))
    .bind(user_id)
    .bind(MAX_CANDIDATES)
    .fetch_all(db)
    .await?)
}

/// Продолжения для пользователя. `limit` — 1..=[`MAX_LIMIT`].
pub async fn list(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    media: MediaType,
    limit: i64,
) -> Result<Continuations, ApiError> {
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_LIMIT}")));
    }
    let candidates = match media {
        MediaType::Anime => franchise_parts(db, user_id).await?,
        MediaType::Manga => next_manga(db, user_id).await?,
    };
    let decisions = rules::evaluate(db, user_id, &candidates, &Options::default()).await?;
    // (кандидат, предыдущая часть, смотрит ли ещё, догадка)
    let sequels: Vec<(i64, i64, bool, bool)> = decisions
        .into_iter()
        .filter_map(|(id, d)| match d.verdict {
            Verdict::Show(Label::Sequel { after, in_progress }) => {
                Some((id, after, in_progress, d.approximate))
            }
            _ => None,
        })
        .collect();
    if sequels.is_empty() {
        return Ok(Continuations { items: Vec::new() });
    }
    let mut ids: Vec<i64> = sequels.iter().flat_map(|s| [s.0, s.1]).collect();
    ids.sort_unstable();
    ids.dedup();
    let rows: Vec<BriefRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", t.next_episode_at, t.aired_on from catalog.titles t where t.id = any($1)"
    ))
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let touched: HashMap<i64, DateTime<Utc>> = sqlx::query_as::<_, (i64, DateTime<Utc>)>(
        "select title_id, updated_at from diary.entries where user_id = $1 and title_id = any($2)",
    )
    .bind(user_id)
    .bind(&ids)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let mut by_id: HashMap<i64, Loaded> = rows
        .into_iter()
        .map(|r| {
            (
                r.title.t_id,
                Loaded {
                    brief: r.title.into(),
                    next_episode_at: r.next_episode_at,
                    aired_on: r.aired_on,
                },
            )
        })
        .collect();
    // свежее действие с предыдущей частью — выше; при равенстве — по дате выхода и id
    let mut ordered = sequels;
    ordered.sort_by(|a, b| {
        let key = |s: &(i64, i64, bool, bool)| {
            (
                std::cmp::Reverse(touched.get(&s.1).copied()),
                by_id.get(&s.0).and_then(|t| t.aired_on),
                s.0,
            )
        };
        key(a).cmp(&key(b))
    });
    ordered.truncate(limit as usize);
    let mut items = Vec::new();
    for (id, after, in_progress, approximate) in ordered {
        let Some(after) = by_id.get(&after).map(|t| t.brief.clone()) else {
            continue;
        };
        let Some(title) = by_id.remove(&id) else {
            continue;
        };
        items.push(Continuation {
            next_episode_at: title.next_episode_at,
            title: title.brief,
            after,
            in_progress,
            approximate,
        });
    }
    // названия и постеры — по предпочитаемому источнику пользователя (одной подменой на оба списка)
    let mut briefs: Vec<&mut TitleBrief> = Vec::new();
    for c in &mut items {
        briefs.push(&mut c.title);
        briefs.push(&mut c.after);
    }
    personal::decorate_briefs(db, cfg, user_id, briefs).await?;
    Ok(Continuations { items })
}
