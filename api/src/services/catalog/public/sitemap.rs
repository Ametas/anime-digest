//! Карта сайта для поисковиков: главная, полки каталога (`shelf`) и страницы тайтлов (`pages`), одним файлом.

use std::fmt::Write;

use sqlx::PgPool;

use super::{
    page::esc,
    pages,
    shelf::{self, ShelfKind, Shelves},
    site::Site,
    week,
};
use crate::{
    error::ApiError,
    services::{catalog::language::Lang, providers::MediaType},
};

/// XML карты сайта; `origin` — `https://host` сайта (адреса в карте обязаны быть абсолютными), `numbered` — пути страниц
/// франшиз, «похожих» и персонажей: в списке полок раздела их нет.
pub async fn render(
    db: &PgPool,
    origin: &str,
    shelves: &[(MediaType, Shelves)],
    numbered: Vec<String>,
    manga: bool,
) -> Result<String, ApiError> {
    let pages = pages::list(db, manga).await?;
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );
    let url = |lang, path: &str| esc(&Site { origin, lang }.url(path));
    // полки и главная есть на обоих языках, тайтлы — там, где о них есть что сказать
    let mut plain = |path: String| {
        for lang in [Lang::Ru, Lang::En] {
            let _ = write!(xml, "<url><loc>{}</loc></url>", url(lang, &path));
        }
    };
    plain("/".into());
    plain(format!("/{}", week::ADDRESS));
    for (media, known) in shelves {
        plain(format!("/{}", media.as_str()));
        for s in &known.seasons {
            plain(shelf::path(*media, ShelfKind::Season, &s.slug));
        }
        for g in &known.genres {
            plain(shelf::path(*media, ShelfKind::Genre, &g.slug));
        }
    }
    numbered.into_iter().for_each(&mut plain);
    for p in pages {
        for lang in &p.langs {
            let _ = write!(
                xml,
                "<url><loc>{}</loc><lastmod>{}</lastmod></url>",
                url(*lang, &p.path),
                p.updated_at.format("%Y-%m-%d")
            );
        }
    }
    xml.push_str("</urlset>");
    Ok(xml)
}
