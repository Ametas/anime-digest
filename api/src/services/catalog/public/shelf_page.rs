//! HTML полки каталога для поисковиков (`shelf`): заголовок и список со ссылками. Части те же, что у страницы тайтла (`page`).

use std::fmt::Write;

use super::{
    answers,
    page::{PAGE_SPLIT, cover, esc, link_list, path as title_path, social, source},
    schema,
    shelf::{Address, CatalogShelf, ShelfKind, ShelfRef, ShelfTitle, Shelves, path},
    site::{Noun, Site, count, full_date, kind_word},
    week,
};
use crate::services::{
    catalog::{excerpt, language::Lang},
    providers::MediaType,
};

const META_CHARS: usize = 160;

/// «аниме-сериал, 12 серий, премьера: 7 января 2027, оценка 8.1. Фэнтези, Экшен».
fn about(site: Site, item: &ShelfTitle, kind: Option<ShelfKind>) -> String {
    // год у премьеры сезона и у части франшизы мало что говорит: нужен день
    let dated = matches!(kind, Some(ShelfKind::Season | ShelfKind::Franchise));
    let russian = site.lang == Lang::Ru;
    let t = &item.title;
    let mut facts = vec![kind_word(site.lang, t.kind.as_deref()).to_owned()];
    if let Some(n) = t.episodes_total.filter(|n| *n > 1) {
        facts.push(count(site.lang, n.into(), Noun::Episode));
    }
    match (item.aired_on.filter(|_| dated), t.year) {
        (Some(day), _) => {
            let day = full_date(site.lang, day);
            facts.push(match russian {
                true => format!("премьера: {day}"),
                false => format!("premiered {day}"),
            });
        }
        (None, Some(year)) => facts.push(match russian {
            true => format!("{year} год"),
            false => year.to_string(),
        }),
        _ => {}
    }
    if let Some(s) = t.score.filter(|s| *s > 0.0) {
        facts.push(match russian {
            true => format!("оценка {s:.1}"),
            false => format!("score {s:.1}"),
        });
    }
    let mut text = facts.join(", ");
    if !item.genres.is_empty() {
        let what = match (kind, russian) {
            (Some(ShelfKind::Like), true) => "Общее: ",
            (Some(ShelfKind::Like), false) => "In common: ",
            _ => "",
        };
        let _ = write!(text, ". {what}{}", item.genres.join(", "));
    }
    text
}

fn titles(
    b: &mut String,
    site: Site,
    media: MediaType,
    kind: Option<ShelfKind>,
    items: &[&ShelfTitle],
) {
    let dash = match site.lang {
        Lang::Ru => '—',
        Lang::En => '–',
    };
    b.push_str("<ol>");
    for item in items {
        let t = &item.title;
        let _ = write!(
            b,
            r#"<li><a href="{}">{}</a> {dash} {}</li>"#,
            esc(&site.href(&title_path(media, t.id, &t.slug))),
            esc(&t.name),
            esc(&about(site, item, kind))
        );
    }
    b.push_str("</ol>");
}

fn body(site: Site, address: &Address, shelf: &CatalogShelf, known: &Shelves) -> String {
    let (media, w) = (address.media, site.words());
    let mut b = String::from("<article data-prerender>");
    if shelf.kind.is_some() {
        let _ = write!(
            b,
            r#"<p><a href="{}">{}</a></p>"#,
            site.href(&format!("/{}", media.as_str())),
            w.section(media)
        );
    }
    let _ = write!(
        b,
        "<h1>{}</h1><p>{}</p>",
        esc(&shelf.title),
        esc(shelf.caption.as_deref().unwrap_or_default())
    );
    b.push_str(&answers::html(&shelf.answers, site));
    let (side, main): (Vec<_>, Vec<_>) = shelf.items.iter().partition(|i| i.side);
    if !side.is_empty() {
        let _ = write!(b, "<h2>{}</h2>", w.main_story);
    }
    titles(&mut b, site, media, shelf.kind, &main);
    if !side.is_empty() {
        let _ = write!(b, "<h2>{}</h2>", w.side_stories);
        titles(&mut b, site, media, shelf.kind, &side);
    }
    if shelf.kind.is_none() && media.is_anime() {
        let _ = write!(
            b,
            r#"<p><a href="{}">{}</a></p>"#,
            site.href(&format!("/{}", week::ADDRESS)),
            w.week
        );
    }
    let list = |kind, refs: &[ShelfRef]| {
        let links: Vec<_> = refs
            .iter()
            .map(|s| (site.href(&path(media, kind, &s.slug)), s.name.clone()))
            .collect();
        links.into_iter()
    };
    link_list(&mut b, w.seasons, list(ShelfKind::Season, &known.seasons));
    link_list(
        &mut b,
        w.genres_and_themes,
        list(ShelfKind::Genre, &known.genres),
    );
    b.push_str(&source(site));
    b.push_str("</article>");
    b
}

/// `<head>` страницы каталога; картинка — общая.
pub(super) fn head(site: Site, title: &str, about: &str, path: &str) -> String {
    let description = excerpt::cut(about, META_CHARS);
    let mut head = social(site, title, &description, path, "website", true);
    if !site.origin.is_empty() {
        head.push_str(&cover(site));
    }
    head
}

pub fn render(site: Site, address: &Address, shelf: &CatalogShelf, known: &Shelves) -> String {
    // у страницы с номером слово после него могло быть любым: канонический адрес — с настоящим
    let address = &Address {
        media: address.media,
        shelf: shelf.kind.zip(shelf.slug.clone()),
    };
    let head = head(site, &shelf.page_title, &shelf.description, &address.path());
    let mut crumbs = vec![(
        site.words().section(address.media).to_owned(),
        format!("/{}", address.media.as_str()),
    )];
    if shelf.kind.is_some() {
        crumbs.push((shelf.name.clone(), address.path()));
    }
    // у франшизы это порядок просмотра: дополнительное в него не входит
    let listed = shelf.items.iter().filter(|i| !i.side).map(|i| {
        let t = &i.title;
        (t.name.clone(), title_path(address.media, t.id, &t.slug))
    });
    format!(
        "{head}{PAGE_SPLIT}{}{PAGE_SPLIT}{}{}{}",
        body(site, address, shelf, known),
        schema::questions(&shelf.answers),
        schema::list(site, &shelf.title, listed),
        schema::breadcrumbs(site, &crumbs)
    )
}
