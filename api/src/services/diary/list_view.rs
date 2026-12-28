//! Вид списка дневника: запоминаемые вкладка, сортировка и жанр, а также жанровые фасеты (сколько тайтлов в каждом жанре).
//! Выбор хранит API (`diary.settings`), поэтому бот и сайт открывают список в одном и том же виде.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{Status, entries::Sort};
use crate::{
    error::ApiError,
    services::{catalog::language, providers::MediaType},
};

/// Сколько жанров показывать в фасетах (самые частые).
const FACET_GENRES: i64 = 12;

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ListView {
    /// Вкладка: статус записей; `null` — все.
    pub status: Option<Status>,
    /// Сортировка (по умолчанию `recent`).
    pub sort: Sort,
    /// Жанр каталога; `null` — все жанры.
    pub genre_id: Option<i64>,
    /// Своя оценка записей, 1..10; `null` или отсутствует — любые.
    #[serde(default)]
    pub rating: Option<i16>,
    /// Только отслеживаемые тайтлы (есть подписка на выход серий или озвучки); по умолчанию — все.
    #[serde(default)]
    pub tracked: bool,
}

fn sort_text(s: Sort) -> &'static str {
    match s {
        Sort::Recent => "recent",
        Sort::Name => "name",
    }
}

#[derive(sqlx::FromRow)]
struct ViewRow {
    list_status: Option<String>,
    list_sort: String,
    list_genre: Option<i64>,
    list_rating: Option<i16>,
    list_tracked: bool,
}

pub async fn get(db: &PgPool, user_id: i64) -> Result<ListView, ApiError> {
    let row: Option<ViewRow> = sqlx::query_as(
        "select list_status, list_sort, list_genre, list_rating, list_tracked from diary.settings where user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let ViewRow {
        list_status: status,
        list_sort: sort,
        list_genre: genre_id,
        list_rating: rating,
        list_tracked: tracked,
    } = row.unwrap_or(ViewRow {
        list_status: None,
        list_sort: "recent".into(),
        list_genre: None,
        list_rating: None,
        list_tracked: false,
    });
    Ok(ListView {
        status: status.and_then(|s| serde_json::from_value(serde_json::Value::String(s)).ok()),
        sort: if sort == "name" {
            Sort::Name
        } else {
            Sort::Recent
        },
        genre_id,
        rating,
        tracked,
    })
}

/// Запомнить вид списка (все три значения целиком). Неизвестный жанр — `400`.
pub async fn put(db: &PgPool, user_id: i64, v: ListView) -> Result<ListView, ApiError> {
    if v.rating.is_some_and(|r| !(1..=10).contains(&r)) {
        return Err(ApiError::invalid("rating must be between 1 and 10"));
    }
    if let Some(g) = v.genre_id {
        let known: bool =
            sqlx::query_scalar("select exists (select 1 from catalog.genres where id = $1)")
                .bind(g)
                .fetch_one(db)
                .await?;
        if !known {
            return Err(ApiError::invalid("unknown genre_id"));
        }
    }
    sqlx::query(
        "insert into diary.settings (user_id, list_status, list_sort, list_genre, list_rating, list_tracked) values ($1, $2, $3, $4, $5, $6)
         on conflict (user_id) do update set list_status = excluded.list_status, list_sort = excluded.list_sort,
                                             list_genre = excluded.list_genre, list_rating = excluded.list_rating,
                                             list_tracked = excluded.list_tracked, updated_at = now()",
    )
    .bind(user_id)
    .bind(v.status)
    .bind(sort_text(v.sort))
    .bind(v.genre_id)
    .bind(v.rating)
    .bind(v.tracked)
    .execute(db)
    .await?;
    get(db, user_id).await
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GenreFacet {
    pub id: i64,
    pub name: String,
    /// Сколько тайтлов пользователя (с учётом выбранного статуса) в этом жанре.
    pub count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DiaryFacets {
    /// Самые частые жанры среди записей пользователя (18+ жанры и скрытые тайтлы не считаются); выбранный жанр присутствует всегда.
    pub genres: Vec<GenreFacet>,
    /// Сколько всего видимых записей с учётом статуса (для «Все жанры»).
    pub total: i64,
}

pub async fn facets(
    db: &PgPool,
    user_id: i64,
    media: MediaType,
    status: Option<Status>,
    selected: Option<i64>,
) -> Result<DiaryFacets, ApiError> {
    let total: i64 = sqlx::query_scalar(concat!(
        "select count(*) from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and ($2::text is null or e.status = $2) and ",
        visible_media!("t", "$3")
    ))
    .bind(user_id)
    .bind(status)
    .bind(media.as_str())
    .fetch_one(db)
    .await?;
    let mut genres: Vec<(i64, String, i64)> = sqlx::query_as(concat!(
        "select g.id, g.name_ru, count(*) as n
         from diary.entries e
         join catalog.titles t on t.id = e.title_id
         join catalog.title_genres tg on tg.title_id = t.id
         join catalog.genres g on g.id = tg.genre_id and not g.is_adult
         where e.user_id = $1 and ($2::text is null or e.status = $2) and ",
        visible_media!("t", "$4"),
        " group by g.id, g.name_ru order by n desc, g.name_ru limit $3"
    ))
    .bind(user_id)
    .bind(status)
    .bind(FACET_GENRES)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    if let Some(sel) = selected
        && !genres.iter().any(|g| g.0 == sel)
    {
        let name: Option<String> =
            sqlx::query_scalar("select name_ru from catalog.genres where id = $1 and not is_adult")
                .bind(sel)
                .fetch_optional(db)
                .await?;
        if let Some(name) = name {
            genres.push((sel, name, 0));
        }
    }
    let lang = language::of_user(db, user_id).await?;
    language::genres(db, &lang, genres.iter_mut().map(|g| &mut g.1).collect()).await?;
    Ok(DiaryFacets {
        genres: genres
            .into_iter()
            .map(|(id, name, count)| GenreFacet { id, name, count })
            .collect(),
        total,
    })
}
