//! Страницы тайтлов, которые мы предлагаем поисковикам. Вместе с остальными страницами сайта их собирает `listed`.

use sqlx::PgPool;

use super::{
    facts::{Substance, worth_indexing},
    listed::Listed,
    page::path,
};
use crate::services::{
    catalog::{language::Lang, slug::slug},
    providers::MediaType,
};

/// Сколько самых популярных тайтлов каждого раздела открыты поиску при любом описании.
const POPULAR: i64 = 3_000;

/// Сколько людей должно быть у тайтла, чтобы он входил в самые популярные раздела. Без людей популярных нет.
pub async fn popular_floor(db: &PgPool, media: MediaType) -> Result<i32, sqlx::Error> {
    floor(db, media, POPULAR).await
}

/// То же для первых `top` тайтлов раздела.
pub(super) async fn floor(db: &PgPool, media: MediaType, top: i64) -> Result<i32, sqlx::Error> {
    let last: Option<i32> = sqlx::query_scalar(concat!(
        "select t.members from catalog.titles t where ",
        visible_any!("t"),
        " and t.media_type = $1 order by t.members desc offset $2 limit 1"
    ))
    .bind(media.as_str())
    .bind(top - 1)
    .fetch_optional(db)
    .await?;
    Ok(last.unwrap_or_default().max(1))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    members: i32,
    name_orig: String,
    updated_at: chrono::DateTime<chrono::Utc>,
    fingerprint: String,
    about: i32,
    about_en: i32,
    released: bool,
    dated: bool,
}

/// Видимые тайтлы раздела, которым есть что показать (`facts::worth_indexing`), популярные первыми.
pub(super) async fn list(db: &PgPool, media: MediaType) -> Result<Vec<Listed>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select t.id, t.members, t.name_orig, t.updated_at, coalesce(char_length(t.description), 0) as about,
                coalesce(char_length(x.description), 0) as about_en,
                t.release_status not in ('anons', 'ongoing') as released,
                t.aired_on is not null or t.next_episode_at is not null as dated,
                md5(concat_ws('|', t.name_ru, t.name_orig, t.release_status, t.episodes_aired, t.episodes_total,
                    t.chapters_total, t.aired_on, t.next_episode_at, t.description, x.name, x.description)) as fingerprint
         from catalog.titles t left join catalog.title_texts x on x.title_id = t.id and x.lang = 'en' where ",
        visible_media!("t", "$1"),
        " order by t.members desc nulls last, t.id"
    ))
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let floor = popular_floor(db, media).await?;
    let langs = |r: &Row| -> Vec<Lang> {
        [(Lang::Ru, r.about), (Lang::En, r.about_en)]
            .into_iter()
            .filter(|(_, about)| {
                worth_indexing(&Substance {
                    about: usize::try_from(*about).unwrap_or_default(),
                    released: r.released,
                    dated: r.dated,
                    popular: r.members >= floor,
                })
            })
            .map(|(lang, _)| lang)
            .collect()
    };
    Ok(rows
        .into_iter()
        .map(|r| Listed {
            key: format!("title:{}", r.id),
            langs: langs(&r),
            path: path(media, r.id, &slug(&r.name_orig)),
            updated_at: Some(r.updated_at),
            fingerprint: r.fingerprint,
        })
        .filter(|p| !p.langs.is_empty())
        .collect())
}
