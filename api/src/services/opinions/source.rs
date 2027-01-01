//! Карточка тайтла для модели: всё, что ей можно утверждать, на языке будущего текста.

use anime_mascots::{Mascot, opinion};
use serde_json::json;
use sqlx::PgPool;

use crate::{
    error::ApiError,
    services::{
        catalog::language::{self, RUSSIAN},
        recommend::tag_filters::{self, TagBadge},
    },
};

/// Сколько знаков описания уходит модели.
const DESCRIPTION_CHARS: usize = 1200;
/// Сколько тайтлов франшизы перечисляем.
const FRANCHISE_LIMIT: i64 = 12;

/// Карточка и маскот, которому о ней говорить, если модель не выберет сама.
pub struct Source {
    pub likely: Mascot,
    pub card: String,
}

#[derive(sqlx::FromRow)]
struct Row {
    name: String,
    name_orig: String,
    kind: Option<String>,
    year: Option<i32>,
    release_status: String,
    episodes_total: Option<i32>,
    chapters_total: Option<i32>,
    description: Option<String>,
    genres: Vec<String>,
    codes: Vec<String>,
}

/// Карточка тайтла; его нет или он скрыт — `None`.
pub async fn load(db: &PgPool, title_id: i64, lang: &str) -> Result<Option<Source>, ApiError> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "select ",
        title_name!("t", "$2"),
        " as name, t.name_orig, t.kind, extract(year from t.aired_on)::int as year, t.release_status, t.episodes_total, t.chapters_total,
                case when $2 = 'ru' then t.description
                     else (select x.description from catalog.title_texts x where x.title_id = t.id and x.lang = $2) end as description,
                coalesce(g.names, '{}') as genres, coalesce(g.codes, '{}') as codes
         from catalog.titles t
         left join lateral (select array_agg(g.name_ru order by g.id) as names, array_agg(g.code order by g.id) filter (where g.code is not null) as codes
                            from catalog.title_genres tg join catalog.genres g on g.id = tg.genre_id and not g.is_adult
                            where tg.title_id = t.id) g on true
         where t.id = $1 and ",
        visible_any!("t")
    ))
    .bind(title_id)
    .bind(lang)
    .fetch_optional(db)
    .await?;
    let Some(mut r) = row else { return Ok(None) };
    language::genres(db, lang, r.genres.iter_mut().collect()).await?;
    let marked = tag_filters::of_title(db, title_id).await?;
    let marks: Vec<String> = r
        .codes
        .iter()
        .cloned()
        .chain(marked.tags.iter().map(|t| t.key.clone()))
        .collect();
    let label = |t: &TagBadge| match lang {
        RUSSIAN => t.ru.clone(),
        _ => t.key.replace('_', " "),
    };
    let mut card = json!({
        "name": r.name, "name_orig": r.name_orig, "kind": r.kind, "year": r.year, "status": r.release_status,
        "episodes": r.episodes_total, "chapters": r.chapters_total, "genres": r.genres,
        "tags": marked.tags.iter().map(label).collect::<Vec<_>>(),
        "levels_0_3": marked.levels.iter().map(|t| (label(t), json!(t.level))).collect::<serde_json::Map<_, _>>(),
        "franchise": franchise(db, title_id, lang).await?,
        "description": r.description.map(|d| d.chars().take(DESCRIPTION_CHARS).collect::<String>()),
    });
    if let Some(fields) = card.as_object_mut() {
        fields.retain(|_, v| !v.is_null() && *v != json!([]) && *v != json!({}));
    }
    Ok(Some(Source {
        likely: opinion::pick(&marks, r.year, title_id),
        card: serde_json::to_string_pretty(&card).map_err(ApiError::internal)?,
    }))
}

#[derive(serde::Serialize, sqlx::FromRow)]
struct Relative {
    name: String,
    kind: Option<String>,
    year: Option<i32>,
    episodes: Option<i32>,
}

/// Остальные тайтлы франшизы: без них модель додумывает, есть ли продолжение.
async fn franchise(db: &PgPool, title_id: i64, lang: &str) -> Result<Vec<Relative>, ApiError> {
    Ok(sqlx::query_as(concat!(
        "select ",
        title_name!("t", "$2"),
        " as name, t.kind, extract(year from t.aired_on)::int as year, t.episodes_total as episodes
         from catalog.franchise_titles me
         join catalog.franchise_titles ft on ft.franchise_id = me.franchise_id and ft.title_id <> me.title_id
         join catalog.titles t on t.id = ft.title_id
         where me.title_id = $1 and ",
        visible_any!("t"),
        " order by t.aired_on nulls last, t.id limit $3"
    ))
    .bind(title_id)
    .bind(lang)
    .bind(FRANCHISE_LIMIT)
    .fetch_all(db)
    .await?)
}
