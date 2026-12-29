//! Списки тайтлов для полок и подборок каталога: лучшие по оценке и самые отслеживаемые, с любым набором жанров и периодом выхода.

use chrono::NaiveDate;
use sqlx::PgPool;

use super::{
    super::{brief::TitleBriefRow, language, personal},
    period::Span,
    shelf::{ShelfTitle, YearSpan},
};
use crate::{
    error::ApiError,
    services::providers::{MediaType, ProvidersConfig},
};

/// Клипы и трейлеры — не то, что ищут в сезоне и среди лучших.
macro_rules! not_a_clip {
    () => {
        "coalesce(t.kind, '') not in ('music', 'pv', 'cm')"
    };
}

/// Колонки [`ShelfTitle`] для тайтла с псевдонимом `t`.
macro_rules! shelf_cols {
    () => {
        concat!(
            title_brief_cols!("t"),
            ", t.aired_on, array(select g.name_ru from catalog.title_genres x join catalog.genres g on g.id = x.genre_id
               where x.title_id = t.id and not g.is_adult order by g.id limit 3) as genres"
        )
    };
}

/// Тайтл раздела `$1` со всеми жанрами из `$2` (слова адресов; пустой список — любые).
macro_rules! fits {
    () => {
        concat!(
            visible_media!("t", "$1"),
            " and ",
            not_a_clip!(),
            " and (cardinality($2::text[]) = 0 or t.id in (
                 select x.title_id from catalog.title_genres x join catalog.genres g on g.id = x.genre_id
                 where replace(g.code, '_', '-') = any($2) and not g.is_adult group by 1 having count(*) = cardinality($2)))"
        )
    };
}

/// Вышел в период с `$3` по `$4` (не включая). Первое января источники ставят, когда знают только год: такой тайтл подходит, если год входит целиком.
macro_rules! aired {
    () => {
        "($3::date is null or (t.aired_on >= $3 and t.aired_on < $4
           and (extract(doy from t.aired_on) <> 1 or t.aired_on + interval '1 year' <= $4)))"
    };
}

pub(super) use not_a_clip;
pub(super) use shelf_cols;

#[derive(sqlx::FromRow)]
pub(super) struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    aired_on: Option<NaiveDate>,
    genres: Vec<String>,
    /// Сколько тайтлов в списке всего, без деления на страницы.
    total: i64,
}

/// Какую часть списка отдать.
#[derive(Debug, Clone, Copy)]
pub(super) struct Part {
    pub limit: i64,
    pub offset: i64,
}

impl Part {
    /// Начало списка.
    pub fn first(limit: i64) -> Self {
        Self { limit, offset: 0 }
    }
}

/// Лучшие тайтлы. Оценка тянется к средней по выборке тем сильнее, чем меньше людей следит за тайтлом: иначе первыми стояли бы редкости с
/// десятком оценок. От франшизы — один тайтл, иначе половину полки займут сезоны одного сериала.
pub(super) async fn best(
    db: &PgPool,
    media: MediaType,
    genres: &[String],
    part: Part,
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(concat!(
        "with pool as (
           select t.id, coalesce(-f.franchise_id, t.id) as family, coalesce(t.members, 0)::float8 as members, t.score::float8 as score
           from catalog.titles t left join catalog.franchise_titles f on f.title_id = t.id
           where t.score > 0 and ",
        fits!(),
        "), mean as (select avg(members) + 1 as members, avg(score) as score from pool),
         rated as (select p.id, p.family, (p.members * p.score + m.members * m.score) / (p.members + m.members) as rating from pool p, mean m),
         best as (select distinct on (family) id, rating from rated order by family, rating desc, id)
         select ",
        shelf_cols!(),
        ", count(*) over () as total from best b join catalog.titles t on t.id = b.id order by b.rating desc, t.id limit $3 offset $4"
    ))
    .bind(media.as_str())
    .bind(genres)
    .bind(part.limit)
    .bind(part.offset)
    .fetch_all(db)
    .await
}

/// Самые отслеживаемые тайтлы, если нужно — вышедшие в период. Оценок у ещё не вышедшего нет, поэтому период смотрим так, а не через [`best`].
pub(super) async fn followed(
    db: &PgPool,
    media: MediaType,
    genres: &[String],
    span: Option<Span>,
    part: Part,
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(concat!(
        "select ",
        shelf_cols!(),
        ", count(*) over () as total from catalog.titles t where ",
        fits!(),
        " and ",
        aired!(),
        " order by t.members desc nulls last, t.id limit $5 offset $6"
    ))
    .bind(media.as_str())
    .bind(genres)
    .bind(span.map(|s| s.from))
    .bind(span.map(|s| s.to))
    .bind(part.limit)
    .bind(part.offset)
    .fetch_all(db)
    .await
}

/// Крайние годы выхода в разделе; дат нет — `None`.
pub(super) async fn years(db: &PgPool, media: MediaType) -> Result<Option<YearSpan>, sqlx::Error> {
    let (from, to): (Option<i32>, Option<i32>) = sqlx::query_as(concat!(
        "select extract(year from min(t.aired_on))::int4, extract(year from max(t.aired_on))::int4 from catalog.titles t where ",
        visible_media!("t", "$1"),
        " and ",
        not_a_clip!()
    ))
    .bind(media.as_str())
    .fetch_one(db)
    .await?;
    Ok(from.zip(to).map(|(from, to)| YearSpan { from, to }))
}

/// Готовые карточки (краткие данные тайтла с оценкой и постером источника, который выбрал `viewer`) и сколько тайтлов в списке всего.
pub(super) async fn finish(
    db: &PgPool,
    cfg: &ProvidersConfig,
    viewer: i64,
    rows: Vec<Row>,
) -> Result<(Vec<ShelfTitle>, i64), ApiError> {
    let total = rows.first().map_or(0, |r| r.total);
    let mut items: Vec<ShelfTitle> = rows
        .into_iter()
        .map(|r| ShelfTitle {
            title: r.title.into(),
            aired_on: r.aired_on,
            genres: r.genres,
            side: false,
            status: None,
        })
        .collect();
    decorate(db, cfg, viewer, &mut items).await?;
    Ok((items, total))
}

/// Названия, оценки и постеры для `viewer` и жанры на его языке.
pub(super) async fn decorate(
    db: &PgPool,
    cfg: &ProvidersConfig,
    viewer: i64,
    items: &mut [ShelfTitle],
) -> Result<(), ApiError> {
    let titles = items.iter_mut().map(|i| &mut i.title).collect();
    personal::decorate_briefs(db, cfg, viewer, titles).await?;
    let lang = language::of_user(db, viewer).await?;
    let genres = items.iter_mut().flat_map(|i| &mut i.genres).collect();
    Ok(language::genres(db, &lang, genres).await?)
}
