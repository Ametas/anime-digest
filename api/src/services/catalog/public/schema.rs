//! Разметка schema.org для поисковиков — микроданными (`meta itemprop`), а не JSON-LD: скриптов в страницах нет, и сторожа сборки остаются без
//! исключений. Стоит после `<div id="root">`: React его не перерисовывает, и разметка видна роботу и до, и после запуска скриптов.
//!
//! Оценку не размечаем: она пришла из источника, а поисковики принимают в разметке только оценки, собранные самим сайтом.

use std::fmt::Write;

use super::{
    super::{card::TitleCard, excerpt},
    page::{SITE_NAME, esc, media_of, path},
    site::Site,
};

const DESCRIPTION_CHARS: usize = 500;

fn meta(out: &mut String, name: &str, value: &str) {
    let _ = write!(out, r#"<meta itemprop="{name}" content="{}">"#, esc(value));
}

fn link(out: &mut String, name: &str, url: &str) {
    let _ = write!(out, r#"<link itemprop="{name}" href="{}">"#, esc(url));
}

fn open(kind: &str) -> String {
    format!(r#"<div hidden itemscope itemtype="https://schema.org/{kind}">"#)
}

fn kind(card: &TitleCard) -> &'static str {
    match (&card.title.manga, card.title.kind.as_deref()) {
        (Some(_), _) => "Book",
        (None, Some("movie")) => "Movie",
        (None, Some("music" | "pv" | "cm")) => "VideoObject",
        _ => "TVSeries",
    }
}

/// Тайтл. Без адреса сайта разметки нет: ссылки в ней обязаны быть абсолютными. Клип — не сериал и не фильм, а `VideoObject` требует самого видео.
pub fn title(card: &TitleCard, site: Site) -> String {
    let kind = kind(card);
    if site.origin.is_empty() || kind == "VideoObject" {
        return String::new();
    }
    let t = &card.title;
    let mut out = open(kind);
    meta(&mut out, "name", &t.name);
    if t.name_orig != t.name {
        meta(&mut out, "alternateName", &t.name_orig);
    }
    for name in &t.other_names {
        meta(&mut out, "alternateName", name);
    }
    link(
        &mut out,
        "url",
        &site.url(&path(media_of(card), t.id, &t.slug)),
    );
    meta(&mut out, "inLanguage", site.lang.as_str());
    if let Some(d) = &t.description {
        meta(&mut out, "description", &excerpt::cut(d, DESCRIPTION_CHARS));
    }
    if let Some(p) = t
        .poster_url
        .as_deref()
        .filter(|p| p.starts_with("https://"))
    {
        link(&mut out, "image", p);
    }
    if let Some(day) = t.aired_on {
        meta(&mut out, "datePublished", &day.to_string());
    }
    if let Some(n) = t.episodes_total.filter(|_| kind == "TVSeries") {
        meta(&mut out, "numberOfEpisodes", &n.to_string());
    }
    for g in &t.genres {
        meta(&mut out, "genre", g);
    }
    out.push_str("</div>");
    out
}

/// Хлебные крошки от главной: в выдаче они заменяют адрес страницы. `crumbs` — название и путь.
pub fn breadcrumbs(site: Site, crumbs: &[(String, String)]) -> String {
    if site.origin.is_empty() {
        return String::new();
    }
    let mut out = open("BreadcrumbList");
    let home = (SITE_NAME.to_owned(), "/".to_owned());
    for (i, (name, path)) in std::iter::once(&home).chain(crumbs).enumerate() {
        out.push_str(
            r#"<div itemprop="itemListElement" itemscope itemtype="https://schema.org/ListItem">"#,
        );
        meta(&mut out, "position", &(i + 1).to_string());
        meta(&mut out, "name", name);
        link(&mut out, "item", &site.url(path));
        out.push_str("</div>");
    }
    out.push_str("</div>");
    out
}

/// Сам сайт: по этой разметке поисковик показывает название вместо домена.
pub fn site(site: Site) -> String {
    let mut out = open("WebSite");
    meta(&mut out, "name", SITE_NAME);
    link(&mut out, "url", &site.url("/"));
    meta(&mut out, "inLanguage", site.lang.as_str());
    out.push_str("</div>");
    out
}
