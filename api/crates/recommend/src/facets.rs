//! Значения для фильтров страницы рекомендаций: виды тайтлов, диапазон лет и жанры каталога (только видимое в разделе, без 18+).

use crate::mood::{self, Mood};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use anime_providers::MediaType;

use anime_core::{
    error::ApiError,
    vocab::{self, Kind, VOCAB_VERSION},
};

#[derive(Debug, Serialize, ToSchema)]
pub struct GenreOption {
    pub id: i64,
    pub name: String,
}

/// Тег каталога для фильтра: ключ, название, вид и сколько видимых тайтлов его имеют.
#[derive(Debug, Serialize, ToSchema)]
pub struct TagOption {
    pub key: String,
    pub ru: String,
    /// `flag` или `level`.
    pub kind: String,
    pub count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Facets {
    /// Виды тайтлов каталога (`tv`, `movie`, `ova`…).
    pub kinds: Vec<String>,
    pub year_min: Option<i32>,
    pub year_max: Option<i32>,
    /// Жанры, у которых есть видимые тайтлы; самые частые первыми.
    pub genres: Vec<GenreOption>,
    /// Теги каталога в порядке словаря; пусто, пока каталог не размечен.
    pub tags: Vec<TagOption>,
    /// Сколько видимых тайтлов размечено тегами и сколько всего: охват разметки.
    pub tagged_titles: i64,
    pub visible_titles: i64,
    /// Тон (R15): взаимоисключающие «полегче» и «помрачнее»; клиент показывает их одной шкалой с положением «как обычно».
    pub tones: Vec<Mood>,
    /// Независимые переключатели настроения в порядке показа; подписи — у клиента.
    pub moods: Vec<Mood>,
}

pub async fn load(db: &PgPool, media: MediaType) -> Result<Facets, ApiError> {
    let kinds: Vec<String> = sqlx::query_scalar(concat!(
        "select t.kind from catalog.titles t where ",
        visible_media!("t", "$1"),
        " and t.kind is not null group by t.kind order by count(*) desc, t.kind"
    ))
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let (year_min, year_max): (Option<i32>, Option<i32>) = sqlx::query_as(concat!(
        "select min(extract(year from t.aired_on))::int, max(extract(year from t.aired_on))::int
         from catalog.titles t where ",
        visible_media!("t", "$1")
    ))
    .bind(media.as_str())
    .fetch_one(db)
    .await?;
    let genres: Vec<(i64, String)> = sqlx::query_as(concat!(
        "select g.id, g.name_ru from catalog.genres g
         join catalog.title_genres tg on tg.genre_id = g.id
         join catalog.titles t on t.id = tg.title_id
         where not g.is_adult and ",
        visible_media!("t", "$1"),
        " group by g.id, g.name_ru order by count(*) desc, g.name_ru"
    ))
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let counts: Vec<(String, i64)> = sqlx::query_as(concat!(
        "select c.tag, count(*) from catalog.current_title_tags c join catalog.titles t on t.id = c.title_id
         where c.vocab_version = $1 and ",
        visible_media!("t", "$2"),
        " group by c.tag"
    ))
    .bind(VOCAB_VERSION)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let (tagged_titles, visible_titles): (i64, i64) = sqlx::query_as(concat!(
        "select count(*) filter (where exists (select 1 from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = $1)), count(*)
         from catalog.titles t where ",
        visible_media!("t", "$2")
    ))
    .bind(VOCAB_VERSION)
    .bind(media.as_str())
    .fetch_one(db)
    .await?;
    let tags = vocab::TAGS
        .iter()
        .filter_map(|def| {
            let count = counts.iter().find(|(k, _)| k == def.key)?.1;
            Some(TagOption {
                key: def.key.to_string(),
                ru: def.ru.to_string(),
                kind: if def.kind == Kind::Level {
                    "level"
                } else {
                    "flag"
                }
                .to_string(),
                count,
            })
        })
        .collect();
    // настроение считается по тегам: пока размечено меньше половины манги, переключатели почти ничего бы не меняли
    let (tones, moods) = if media.is_anime() || tagged_titles * 2 >= visible_titles.max(1) {
        (mood::TONES.to_vec(), mood::INDEPENDENT.to_vec())
    } else {
        (vec![], vec![])
    };
    Ok(Facets {
        tones,
        moods,
        kinds,
        year_min,
        year_max,
        genres: genres
            .into_iter()
            .map(|(id, name)| GenreOption { id, name })
            .collect(),
        tags,
        tagged_titles,
        visible_titles,
    })
}
