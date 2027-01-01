//! Карта сайта для поисковиков: `/sitemap.xml` — список файлов, сами адреса — в `/sitemap-{раздел}-{номер}.xml`. В одном файле формат разрешает
//! не больше 50 000 адресов, поэтому разделы (`listed::Section`) режутся на части, и рост каталога карту не ломает.

use std::fmt::Write;

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use super::{
    listed::{Listed, Section},
    page::esc,
    site::Site,
};
use crate::services::catalog::language::Lang;

/// Адресов в одном файле: впятеро меньше предела формата, чтобы файл весил около мегабайта.
const PER_FILE: usize = 10_000;
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
const XMLNS: &str = "http://www.sitemaps.org/schemas/sitemap/0.9";

/// Адрес страницы и когда она менялась.
type Url = (String, Option<DateTime<Utc>>);

/// Адреса раздела на всех языках. Порядок по пути, а не по популярности: иначе страницы переезжали бы из файла в файл между чтениями.
fn urls(origin: &str, mut listed: Vec<Listed>) -> Vec<Url> {
    listed.sort_by(|a, b| a.path.cmp(&b.path));
    listed
        .iter()
        .flat_map(|p| {
            let url = |lang: &Lang| {
                Site {
                    origin,
                    lang: *lang,
                }
                .url(&p.path)
            };
            p.langs.iter().map(move |lang| (url(lang), p.updated_at))
        })
        .collect()
}

fn entry(xml: &mut String, tag: &str, url: &str, updated_at: Option<DateTime<Utc>>) {
    let _ = write!(xml, "<{tag}><loc>{}</loc>", esc(url));
    if let Some(at) = updated_at {
        let _ = write!(xml, "<lastmod>{}</lastmod>", at.format("%Y-%m-%d"));
    }
    let _ = write!(xml, "</{tag}>");
}

fn file_url(origin: &str, section: Section, number: usize) -> String {
    format!("{origin}/sitemap-{}-{number}.xml", section.as_str())
}

/// Список файлов карты; `origin` — `https://host` сайта (адреса в карте обязаны быть абсолютными).
pub async fn index(db: &PgPool, origin: &str, manga: bool) -> Result<String, sqlx::Error> {
    let mut xml = format!(r#"{HEAD}<sitemapindex xmlns="{XMLNS}">"#);
    for section in Section::all(manga) {
        let urls = urls(origin, section.list(db, manga).await?);
        for (i, part) in urls.chunks(PER_FILE).enumerate() {
            let updated_at = part.iter().filter_map(|(_, at)| *at).max();
            entry(
                &mut xml,
                "sitemap",
                &file_url(origin, section, i + 1),
                updated_at,
            );
        }
    }
    xml.push_str("</sitemapindex>");
    Ok(xml)
}

/// Файл раздела, номера с единицы; такого нет — `None`.
pub async fn file(
    db: &PgPool,
    origin: &str,
    section: Section,
    number: usize,
    manga: bool,
) -> Result<Option<String>, sqlx::Error> {
    let urls = urls(origin, section.list(db, manga).await?);
    Ok(part(&urls, number))
}

fn part(urls: &[Url], number: usize) -> Option<String> {
    let part = urls.chunks(PER_FILE).nth(number.checked_sub(1)?)?;
    let mut xml = format!(r#"{HEAD}<urlset xmlns="{XMLNS}">"#);
    for (url, updated_at) in part {
        entry(&mut xml, "url", url, *updated_at);
    }
    xml.push_str("</urlset>");
    Some(xml)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каталог больше одного файла: каждый адрес ровно в одном из них, лишнего файла нет.
    #[test]
    fn a_big_section_is_split_without_losing_pages() {
        let listed = (0..PER_FILE)
            .map(|i| Listed::both(format!("/anime/{i}"), String::new()))
            .chain([Listed::both("/anime/last".into(), String::new())])
            .collect();
        let urls = urls("https://neksa.example", listed);
        let files: Vec<String> = (1..).map_while(|n| part(&urls, n)).collect();
        let sizes: Vec<usize> = files.iter().map(|f| f.matches("<loc>").count()).collect();
        assert_eq!(sizes, [PER_FILE, PER_FILE, 2]);
        let all = files.concat();
        for (url, _) in &urls {
            assert_eq!(
                all.matches(&format!("<loc>{url}</loc>")).count(),
                1,
                "{url}"
            );
        }
        assert!(part(&urls, 0).is_none());
    }
}
