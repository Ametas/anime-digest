//! Страницы тайтлов, которые мы предлагаем поисковикам: один список для карты сайта и уведомлений IndexNow (`jobs::index_now`).

use sqlx::PgPool;

use super::{
    facts::{Substance, worth_indexing},
    page::path,
};
use crate::services::{
    catalog::{language::Lang, slug::slug},
    providers::MediaType,
};

/// Сколько тайтлов берём: предел формата sitemaps.org — 50 000 адресов на файл, остальное — главная и полки.
/// У тайтла до двух страниц, по языкам.
const MAX_PAGES: i64 = 24_000;

pub struct Page {
    pub id: i64,
    /// Без приставки языка (`Site::href`).
    pub path: String,
    /// На каких языках страницу стоит отдавать.
    pub langs: Vec<Lang>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// Отпечаток того, что видно на странице: `updated_at` меняется и от служебных обновлений.
    pub fingerprint: String,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    media_type: String,
    name_orig: String,
    updated_at: chrono::DateTime<chrono::Utc>,
    fingerprint: String,
    about: i32,
    about_en: i32,
    released: bool,
    dated: bool,
}

/// Видимые тайтлы, которым есть что показать (`facts::worth_indexing`), популярные первыми; манга — пока она включена.
pub async fn list(db: &PgPool, manga: bool) -> Result<Vec<Page>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select t.id, t.media_type, t.name_orig, t.updated_at, coalesce(char_length(t.description), 0) as about,
                coalesce(char_length(x.description), 0) as about_en,
                t.release_status not in ('anons', 'ongoing') as released,
                t.aired_on is not null or t.next_episode_at is not null as dated,
                md5(concat_ws('|', t.name_ru, t.name_orig, t.release_status, t.episodes_aired, t.episodes_total,
                    t.chapters_total, t.aired_on, t.next_episode_at, t.description, x.name, x.description)) as fingerprint
         from catalog.titles t left join catalog.title_texts x on x.title_id = t.id and x.lang = 'en' where ",
        visible_any!("t"),
        " and (t.media_type = 'anime' or $2) order by t.members desc nulls last, t.id limit $1"
    ))
    .bind(MAX_PAGES)
    .bind(manga)
    .fetch_all(db)
    .await?;
    let langs = |r: &Row| -> Vec<Lang> {
        [(Lang::Ru, r.about), (Lang::En, r.about_en)]
            .into_iter()
            .filter(|(_, about)| {
                worth_indexing(&Substance {
                    about: usize::try_from(*about).unwrap_or_default(),
                    released: r.released,
                    dated: r.dated,
                })
            })
            .map(|(lang, _)| lang)
            .collect()
    };
    Ok(rows
        .into_iter()
        .map(|r| Page {
            langs: langs(&r),
            id: r.id,
            path: path(
                MediaType::from_column(&r.media_type),
                r.id,
                &slug(&r.name_orig),
            ),
            updated_at: r.updated_at,
            fingerprint: r.fingerprint,
        })
        .filter(|p| !p.langs.is_empty())
        .collect())
}
