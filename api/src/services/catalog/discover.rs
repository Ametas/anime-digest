//! Блоки главной сайта, которым не нужен вкус человека: «Популярное сегодня» и «Случайное». Только из базы.

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    brief::{TitleBrief, TitleBriefRow},
    personal,
};
use crate::{
    error::ApiError,
    services::{diary::Status, editorial::sequel, providers::ProvidersConfig},
};

const POPULAR: i64 = 5;
const RANDOM: i64 = 3;
/// С какого числа зрителей говорим, что тайтл смотрят у нас: меньше — и блок рассказывал бы о дневнике конкретного человека.
const MIN_WATCHERS: i64 = 3;
/// Случайный тайтл должен быть стоящим.
const MIN_SCORE: f64 = 7.0;
/// Из скольких случайных кандидатов выбираем: дорогая проверка «не продолжение» идёт только по ним.
const SAMPLE: i64 = 60;

#[derive(Debug, Serialize, ToSchema)]
pub struct PopularToday {
    pub items: Vec<PopularTitle>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PopularTitle {
    pub title: TitleBrief,
    /// Сколько человек отмечали серии за последние сутки; пусто — слишком мало, чтобы называть число.
    pub watchers: Option<i64>,
    /// Статус записи дневника; пусто — тайтла в дневнике нет.
    pub status: Option<Status>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RandomTitles {
    pub items: Vec<TitleBrief>,
}

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    watchers: Option<i64>,
    status: Option<String>,
}

/// Сначала то, что за сутки смотрели у нас, потом выходящее сейчас по числу зрителей в каталоге.
pub async fn popular(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
) -> Result<PopularToday, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "with seen as (
            select title_id, count(distinct user_id) as watchers from diary.events
            where kind = 'progress' and created_at > now() - interval '24 hours'
              and (payload->>'to')::int > (payload->>'from')::int
            group by title_id having count(distinct user_id) >= $2)
         select ",
        title_brief_cols!("t"),
        ", s.watchers, en.status
         from catalog.titles t
         left join seen s on s.title_id = t.id
         left join diary.entries en on en.title_id = t.id and en.user_id = $1
         where (s.title_id is not null or (t.release_status = 'ongoing' and t.media_type = 'anime' and t.members > 0)) and ",
        visible!("t"),
        " order by s.watchers desc nulls last, t.members desc nulls last, t.id limit $3"
    ))
    .bind(user_id)
    .bind(MIN_WATCHERS)
    .bind(POPULAR)
    .fetch_all(db)
    .await?;
    let mut items: Vec<PopularTitle> = rows
        .into_iter()
        .map(|r| PopularTitle {
            title: r.title.into(),
            watchers: r.watchers,
            status: r.status.as_deref().and_then(Status::parse),
        })
        .collect();
    let briefs = items.iter_mut().map(|i| &mut i.title).collect();
    personal::decorate_briefs(db, cfg, user_id, briefs).await?;
    Ok(PopularToday { items })
}

/// Несколько случайных вышедших тайтлов, с которых можно начать: не продолжения, не из дневника и не из скрытого в рекомендациях.
pub async fn random(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
) -> Result<RandomTitles, ApiError> {
    #[derive(FromRow)]
    struct Found {
        #[sqlx(flatten)]
        title: TitleBriefRow,
    }
    let rows: Vec<Found> = sqlx::query_as(concat!(
        "with skipped as (
            select title_id from diary.entries where user_id = $1
            union select title_id from diary.recommendation_dismissals where user_id = $1
         ), sample as materialized (
            select t.id from catalog.titles t
            where t.media_type = 'anime' and t.release_status = 'released' and t.kind in ('tv', 'movie', 'ona', 'ova')
              and t.score >= $2 and t.poster_url is not null and ",
        visible!("t"),
        " and not exists (select from skipped x where x.title_id = t.id)
              and not exists (select from catalog.franchise_titles own
                 join catalog.franchise_titles other on other.franchise_id = own.franchise_id
                 join skipped x on x.title_id = other.title_id where own.title_id = t.id)
            order by random() limit $3
         )
         select ",
        title_brief_cols!("t"),
        " from sample join catalog.titles t on t.id = sample.id where not ",
        sequel!(),
        " order by random() limit $4"
    ))
    .bind(user_id)
    .bind(MIN_SCORE)
    .bind(SAMPLE)
    .bind(RANDOM)
    .fetch_all(db)
    .await?;
    let mut items: Vec<TitleBrief> = rows.into_iter().map(|r| r.title.into()).collect();
    personal::decorate_briefs(db, cfg, user_id, items.iter_mut().collect()).await?;
    Ok(RandomTitles { items })
}
