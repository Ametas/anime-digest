//! Страница «Аниме, похожие на …» (`/anime/like/59-steins-gate`): что посмотреть после популярного тайтла. Список — похожие Shikimori
//! (`catalog.title_similar`) в его порядке, без своей франшизы и по одному тайтлу от каждой чужой: сезоны одного сериала ничего не добавляют.
//! Страница есть только у самых популярных тайтлов и только если сравнивать есть с чем.

use sqlx::PgPool;

use super::{
    super::{
        brief::{TitleBrief, TitleBriefRow},
        language::Lang,
        personal,
    },
    answers,
    pages::floor,
    shelf::{CatalogShelf, ShelfKind, ShelfTitle},
    shelf_rows::{self, not_a_clip},
    site::{Noun, count},
};
use crate::{
    error::ApiError,
    services::{
        diary::groups::page_slug,
        providers::{MediaType, ProvidersConfig},
    },
};

/// У скольких самых популярных тайтлов раздела есть такая страница: «похожее на» ищут о том, что смотрели многие.
const POPULAR: i64 = 1_000;
/// Меньше похожих — ещё не страница.
const MIN: i64 = 6;
const LIMIT: i64 = 30;

/// Похожие тайтлы `t` на тайтл `$own`, которые идут на его страницу.
macro_rules! fits {
    ($own:literal) => {
        concat!(
            visible_any!("t"),
            " and ",
            not_a_clip!(),
            " and not exists (select 1 from catalog.franchise_titles a join catalog.franchise_titles b on b.franchise_id = a.franchise_id
               where a.title_id = t.id and b.title_id = ",
            $own,
            ")"
        )
    };
}

/// Слова адресов всех таких страниц раздела, популярные первыми; `only` — страница одного тайтла.
pub async fn list(
    db: &PgPool,
    media: MediaType,
    only: Option<i64>,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(i64, String)> = sqlx::query_as(concat!(
        "select o.id, o.name_orig from catalog.titles o where ",
        visible_media!("o", "$1"),
        " and coalesce(o.kind, '') not in ('music', 'pv', 'cm') and o.members >= $2 and ($3::bigint is null or o.id = $3)
         and (select count(distinct coalesce(-f.franchise_id, t.id)) from catalog.title_similar s
              join catalog.titles t on t.id = s.similar_id left join catalog.franchise_titles f on f.title_id = t.id
              where s.title_id = o.id and ",
        fits!("o.id"),
        ") >= $4 order by o.members desc, o.id"
    ))
    .bind(media.as_str())
    .bind(floor(db, media, POPULAR).await?)
    .bind(only)
    .bind(MIN)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| page_slug(id, &name))
        .collect())
}

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    aired_on: Option<chrono::NaiveDate>,
    /// Общие с самим тайтлом.
    genres: Vec<String>,
}

/// Название тайтла на языке страницы.
async fn name_of(
    db: &PgPool,
    cfg: &ProvidersConfig,
    id: i64,
    lang: Lang,
) -> Result<String, ApiError> {
    let name: String =
        sqlx::query_scalar("select coalesce(name_ru, name_orig) from catalog.titles where id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    let mut brief = TitleBrief::bare(id, name);
    personal::decorate_briefs(db, cfg, lang.guest(), vec![&mut brief]).await?;
    Ok(brief.name)
}

/// Страница тайтла `id`; `None` — такой нет.
pub async fn shelf(
    db: &PgPool,
    cfg: &ProvidersConfig,
    media: MediaType,
    id: i64,
    lang: Lang,
) -> Result<Option<CatalogShelf>, ApiError> {
    let Some(slug) = list(db, media, Some(id)).await?.pop() else {
        return Ok(None);
    };
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "with near as (select distinct on (coalesce(-f.franchise_id, t.id)) t.id, s.rank from catalog.title_similar s
           join catalog.titles t on t.id = s.similar_id left join catalog.franchise_titles f on f.title_id = t.id
           where s.title_id = $1 and ",
        fits!("$1"),
        " order by coalesce(-f.franchise_id, t.id), s.rank)
         select ",
        title_brief_cols!("t"),
        ", t.aired_on, array(select g.name_ru from catalog.title_genres x join catalog.genres g on g.id = x.genre_id
             where x.title_id = t.id and not g.is_adult
               and x.genre_id in (select o.genre_id from catalog.title_genres o where o.title_id = $1)
             order by g.id limit 3) as genres
         from near n join catalog.titles t on t.id = n.id order by n.rank, t.id limit $2"
    ))
    .bind(id)
    .bind(LIMIT)
    .fetch_all(db)
    .await?;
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
    shelf_rows::decorate(db, cfg, lang.guest(), &mut items).await?;
    let name = name_of(db, cfg, id, lang).await?;
    let title = heading(media, &name, lang);
    let total = items.len() as i64;
    let size = count(lang, total, Noun::Title);
    Ok(Some(CatalogShelf {
        kind: Some(ShelfKind::Like),
        slug: Some(slug),
        name: title.clone(),
        caption: Some(size.clone()),
        answers: answers::of_like(media, &name, &items, lang),
        approximate: false,
        page_title: format!("{title}: {size}"),
        description: description(&title, &items, lang),
        title,
        total,
        items,
    }))
}

/// «Аниме, похожие на «Врата Штейна»»: так страницу и ищут.
pub fn heading(media: MediaType, name: &str, lang: Lang) -> String {
    match (lang, media.is_anime()) {
        (Lang::Ru, true) => format!("Аниме, похожие на «{name}»"),
        (Lang::Ru, false) => format!("Манга, похожая на «{name}»"),
        (Lang::En, true) => format!("Anime like {name}"),
        (Lang::En, false) => format!("Manga like {name}"),
    }
}

fn description(title: &str, items: &[ShelfTitle], lang: Lang) -> String {
    let top: Vec<&str> = items
        .iter()
        .take(4)
        .map(|i| i.title.name.as_str())
        .collect();
    match lang {
        Lang::Ru => format!(
            "{title}: {} и другие, с оценками и общими жанрами.",
            top.join(", ")
        ),
        Lang::En => format!(
            "{title}: {} and more, with scores and shared genres.",
            top.join(", ")
        ),
    }
}
