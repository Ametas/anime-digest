//! Карта сайта для поисковиков: страницы всех видимых тайтлов каталога, манги — пока она включена, одним файлом (до 50 000 адресов — предел формата).

use std::fmt::Write;

use sqlx::PgPool;

use super::page::{esc, path};
use crate::{
    error::ApiError,
    services::{catalog::slug::slug, providers::MediaType},
};

/// Предел адресов в одном файле карты сайта (формат sitemaps.org).
const MAX_URLS: i64 = 50_000;

/// XML карты сайта; `origin` — `https://host` сайта (адреса в карте обязаны быть абсолютными).
pub async fn render(db: &PgPool, origin: &str, manga: bool) -> Result<String, ApiError> {
    let rows: Vec<(i64, String, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(concat!(
        "select t.id, t.media_type, t.name_orig, t.updated_at from catalog.titles t where ",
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
    for (id, media, name_orig, updated) in rows {
        let media = MediaType::from_column(&media);
        let loc = format!("{origin}{}", path(media, id, &slug(&name_orig)));
        let _ = write!(
            xml,
            "<url><loc>{}</loc><lastmod>{}</lastmod></url>",
            esc(&loc),
            updated.format("%Y-%m-%d")
        );
    }
    xml.push_str("</urlset>");
    Ok(xml)
}
