//! Карта сайта для поисковиков: главная и страницы тайтлов (`pages`), одним файлом.

use std::fmt::Write;

use sqlx::PgPool;

use super::{page::esc, pages};
use crate::error::ApiError;

/// XML карты сайта; `origin` — `https://host` сайта (адреса в карте обязаны быть абсолютными).
pub async fn render(db: &PgPool, origin: &str, manga: bool) -> Result<String, ApiError> {
    let pages = pages::list(db, manga).await?;
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );
    let _ = write!(xml, "<url><loc>{}/</loc></url>", esc(origin));
    for p in pages {
        let _ = write!(
            xml,
            "<url><loc>{}</loc><lastmod>{}</lastmod></url>",
            esc(&format!("{origin}{}", p.path)),
            p.updated_at.format("%Y-%m-%d")
        );
    }
    xml.push_str("</urlset>");
    Ok(xml)
}
