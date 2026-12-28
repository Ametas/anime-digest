//! Карта сайта для поисковиков: главная и страницы видимых тайтлов каталога, которым есть что показать (`facts::worth_indexing`), манги — пока она включена, одним файлом (до 50 000 адресов — предел формата).

use std::fmt::Write;

use sqlx::PgPool;

use super::{
    facts::{Substance, worth_indexing},
    page::{esc, path},
};
use crate::{
    error::ApiError,
    services::{catalog::slug::slug, providers::MediaType},
};

/// Сколько тайтлов берём в карту: предел формата sitemaps.org — 50 000 адресов на файл, главная — ещё один.
const MAX_URLS: i64 = 49_000;

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    media_type: String,
    name_orig: String,
    updated_at: chrono::DateTime<chrono::Utc>,
    about: i32,
    released: bool,
    dated: bool,
}

/// XML карты сайта; `origin` — `https://host` сайта (адреса в карте обязаны быть абсолютными).
pub async fn render(db: &PgPool, origin: &str, manga: bool) -> Result<String, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select t.id, t.media_type, t.name_orig, t.updated_at, coalesce(char_length(t.description), 0) as about,
                t.release_status not in ('anons', 'ongoing') as released,
                t.aired_on is not null or t.next_episode_at is not null as dated
         from catalog.titles t where ",
        visible_any!("t"),
        " and (t.media_type = 'anime' or $2) order by t.id limit $1"
    ))
    .bind(MAX_URLS)
    .bind(manga)
    .fetch_all(db)
    .await?;
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );
    let _ = write!(xml, "<url><loc>{}/</loc></url>", esc(origin));
    for r in rows {
        let page = Substance {
            about: usize::try_from(r.about).unwrap_or_default(),
            released: r.released,
            dated: r.dated,
        };
        if !worth_indexing(&page) {
            continue;
        }
        let media = MediaType::from_column(&r.media_type);
        let loc = format!("{origin}{}", path(media, r.id, &slug(&r.name_orig)));
        let _ = write!(
            xml,
            "<url><loc>{}</loc><lastmod>{}</lastmod></url>",
            esc(&loc),
            r.updated_at.format("%Y-%m-%d")
        );
    }
    xml.push_str("</urlset>");
    Ok(xml)
}
