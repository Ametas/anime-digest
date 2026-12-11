//! Значения для фильтров страницы рекомендаций: виды тайтлов, диапазон лет и жанры каталога (только видимое, без 18+ через `visible!`).

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::error::ApiError;

#[derive(Debug, Serialize, ToSchema)]
pub struct GenreOption {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Facets {
    /// Виды тайтлов каталога (`tv`, `movie`, `ova`…).
    pub kinds: Vec<String>,
    pub year_min: Option<i32>,
    pub year_max: Option<i32>,
    /// Жанры, у которых есть видимые тайтлы; самые частые первыми.
    pub genres: Vec<GenreOption>,
}

pub async fn load(db: &PgPool) -> Result<Facets, ApiError> {
    let kinds: Vec<String> = sqlx::query_scalar(concat!(
        "select t.kind from catalog.titles t where ",
        visible!("t"),
        " and t.kind is not null group by t.kind order by count(*) desc, t.kind"
    ))
    .fetch_all(db)
    .await?;
    let (year_min, year_max): (Option<i32>, Option<i32>) = sqlx::query_as(concat!(
        "select min(extract(year from t.aired_on))::int, max(extract(year from t.aired_on))::int
         from catalog.titles t where ",
        visible!("t")
    ))
    .fetch_one(db)
    .await?;
    let genres: Vec<(i64, String)> = sqlx::query_as(concat!(
        "select g.id, g.name_ru from catalog.genres g
         join catalog.title_genres tg on tg.genre_id = g.id
         join catalog.titles t on t.id = tg.title_id
         where not g.is_adult and ",
        visible!("t"),
        " group by g.id, g.name_ru order by count(*) desc, g.name_ru"
    ))
    .fetch_all(db)
    .await?;
    Ok(Facets {
        kinds,
        year_min,
        year_max,
        genres: genres
            .into_iter()
            .map(|(id, name)| GenreOption { id, name })
            .collect(),
    })
}
