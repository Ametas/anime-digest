//! HTML полки каталога для поисковиков (`shelf`): заголовок и список со ссылками. Части те же, что у страницы тайтла (`page`).

use std::fmt::Write;

use anime_core::text::plural;

use super::{
    facts::full_date,
    page::{PAGE_SPLIT, esc, kind_word, link_list, path as title_path, social},
    schema,
    shelf::{Address, CatalogShelf, ShelfKind, ShelfTitle, Shelves, path},
    week,
};
use crate::services::{catalog::excerpt, providers::MediaType};

const META_CHARS: usize = 160;

/// «Каталог аниме» и «Каталог манги» — вершина обоих разделов.
pub fn root_name(media: MediaType) -> &'static str {
    if media.is_anime() {
        "Аниме"
    } else {
        "Манга"
    }
}

/// «аниме-сериал, 12 серий, премьера: 7 января 2027, оценка 8.1. Фэнтези, Экшен».
fn about(item: &ShelfTitle, dated: bool) -> String {
    let t = &item.title;
    let mut facts = vec![kind_word(t.kind.as_deref()).to_owned()];
    if let Some(n) = t.episodes_total.filter(|n| *n > 1) {
        facts.push(format!(
            "{n} {}",
            plural(n.into(), "серия", "серии", "серий")
        ));
    }
    match (item.aired_on.filter(|_| dated), t.year) {
        (Some(day), _) => facts.push(format!("премьера: {}", full_date(day))),
        (None, Some(year)) => facts.push(format!("{year} год")),
        _ => {}
    }
    if let Some(s) = t.score.filter(|s| *s > 0.0) {
        facts.push(format!("оценка {s:.1}"));
    }
    let mut text = facts.join(", ");
    if !item.genres.is_empty() {
        let _ = write!(text, ". {}", item.genres.join(", "));
    }
    text
}

fn titles(b: &mut String, media: MediaType, kind: Option<ShelfKind>, items: &[&ShelfTitle]) {
    // год у премьеры сезона и у части франшизы мало что говорит: нужен день
    let dated = matches!(kind, Some(ShelfKind::Season | ShelfKind::Franchise));
    b.push_str("<ol>");
    for item in items {
        let t = &item.title;
        let _ = write!(
            b,
            r#"<li><a href="{}">{}</a> — {}</li>"#,
            esc(&title_path(media, t.id, &t.slug)),
            esc(&t.name),
            esc(&about(item, dated))
        );
    }
    b.push_str("</ol>");
}

fn body(address: &Address, shelf: &CatalogShelf, known: &Shelves) -> String {
    let media = address.media;
    let mut b = String::from("<article data-prerender>");
    if shelf.kind.is_some() {
        let _ = write!(
            b,
            r#"<p><a href="/{}">{}</a></p>"#,
            media.as_str(),
            root_name(media)
        );
    }
    let _ = write!(
        b,
        "<h1>{}</h1><p>{}</p>",
        esc(&shelf.title),
        esc(shelf.caption.as_deref().unwrap_or_default())
    );
    let (side, main): (Vec<_>, Vec<_>) = shelf.items.iter().partition(|i| i.side);
    if !side.is_empty() {
        b.push_str("<h2>Основная история</h2>");
    }
    titles(&mut b, media, shelf.kind, &main);
    if !side.is_empty() {
        b.push_str("<h2>Спецвыпуски и побочные истории</h2>");
        titles(&mut b, media, shelf.kind, &side);
    }
    if shelf.kind.is_none() && media.is_anime() {
        let _ = write!(
            b,
            r#"<p><a href="/{}">Расписание аниме на неделю</a></p>"#,
            week::ADDRESS
        );
    }
    let list = |kind| {
        let refs = match kind {
            ShelfKind::Genre => &known.genres,
            ShelfKind::Season => &known.seasons,
            ShelfKind::Franchise => &known.franchises,
        };
        refs.iter()
            .map(move |s| (path(media, kind, &s.slug), s.name.clone()))
    };
    link_list(&mut b, "Сезоны", list(ShelfKind::Season));
    link_list(&mut b, "Жанры и темы", list(ShelfKind::Genre));
    link_list(&mut b, "Порядок просмотра", list(ShelfKind::Franchise));
    b.push_str("<p>Данные каталога: Shikimori</p></article>");
    b
}

/// `<head>` страницы каталога; картинка — общая.
pub(super) fn head(title: &str, about: &str, path: &str, origin: &str) -> String {
    let description = excerpt::cut(about, META_CHARS);
    let mut head = social(title, &description, &format!("{origin}{path}"), "website");
    if !origin.is_empty() {
        let _ = write!(
            head,
            r#"<meta property="og:image" content="{}/og.jpg">"#,
            esc(origin)
        );
    }
    head
}

pub fn render(address: &Address, shelf: &CatalogShelf, known: &Shelves, origin: &str) -> String {
    // у франшизы слово после номера могло быть любым: канонический адрес — с настоящим
    let address = &Address {
        media: address.media,
        shelf: shelf.kind.zip(shelf.slug.clone()),
    };
    let head = head(
        &shelf.page_title,
        &shelf.description,
        &address.path(),
        origin,
    );
    let mut crumbs = vec![(
        root_name(address.media).to_owned(),
        format!("/{}", address.media.as_str()),
    )];
    if shelf.kind.is_some() {
        crumbs.push((shelf.name.clone(), address.path()));
    }
    format!(
        "{head}{PAGE_SPLIT}{}{PAGE_SPLIT}{}",
        body(address, shelf, known),
        schema::breadcrumbs(origin, &crumbs)
    )
}
