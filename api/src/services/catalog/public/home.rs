//! HTML гостевой главной (`page` — страницы тайтлов, `shelf_page` — полки).

use std::fmt::Write;

use super::{
    page::{PAGE_SPLIT, SITE_NAME, alternates, cover, esc, link_list, links},
    schema,
    shelf::{self, ShelfKind, Shelves},
    site::Site,
    week,
};
use crate::services::{
    catalog::{brief::TitleBrief, language::Lang},
    providers::MediaType,
};

/// Сколько жанров каждого раздела на главной.
const HOME_GENRES: usize = 12;

/// Гостевая главная: то, чего нет в сборке сайта (`web/scripts/home-shell.mjs`), — адреса, зависящие от домена, и ссылки на популярные тайтлы.
/// Части те же, что у страницы тайтла.
pub fn render(
    site: Site,
    popular: &[TitleBrief],
    anime: &Shelves,
    manga: Option<&Shelves>,
) -> String {
    let w = site.words();
    let mut head = format!(
        r#"<meta property="og:site_name" content="{SITE_NAME}"><meta property="og:locale" content="{}"><meta property="og:type" content="website">"#,
        w.locale
    );
    let mut schema = String::new();
    if !site.origin.is_empty() {
        let _ = write!(
            head,
            r#"<link rel="canonical" href="{0}">{1}<meta property="og:url" content="{0}">{2}<meta name="twitter:card" content="summary_large_image">"#,
            esc(&site.url("/")),
            alternates(site, "/"),
            cover(site)
        );
        schema = schema::site(site);
    }
    let mut body = String::new();
    links(
        &mut body,
        site,
        MediaType::Anime,
        w.popular,
        popular
            .iter()
            .map(|t| (t.id, t.slug.clone(), t.name.clone())),
    );
    let shelf = |media: MediaType, kind| {
        move |s: &shelf::ShelfRef| {
            (
                site.href(&shelf::path(media, kind, &s.slug)),
                s.name.clone(),
            )
        }
    };
    let roots = [
        (site.href("/anime"), w.anime_catalog.to_owned()),
        (site.href(&format!("/{}", week::ADDRESS)), w.week.to_owned()),
    ]
    .into_iter()
    .chain(manga.map(|_| (site.href("/manga"), w.manga_catalog.to_owned())));
    link_list(
        &mut body,
        w.catalog,
        roots.chain(anime.fresh.iter().map(|s| {
            let (path, name) = shelf(MediaType::Anime, ShelfKind::Season)(s);
            let name = match site.lang {
                Lang::Ru => format!("{name}: премьеры аниме"),
                Lang::En => format!("{name} anime premieres"),
            };
            (path, name)
        })),
    );
    link_list(
        &mut body,
        w.anime_genres,
        anime
            .genres
            .iter()
            .take(HOME_GENRES)
            .map(shelf(MediaType::Anime, ShelfKind::Genre)),
    );
    if let Some(manga) = manga {
        link_list(
            &mut body,
            w.manga_genres,
            manga
                .genres
                .iter()
                .take(HOME_GENRES)
                .map(shelf(MediaType::Manga, ShelfKind::Genre)),
        );
    }
    format!("{head}{PAGE_SPLIT}{body}{PAGE_SPLIT}{schema}")
}
