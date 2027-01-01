//! HTML страницы тайтла для поисковиков и превью ссылок: то, что Caddy подставляет в оболочку сайта (`deploy/Caddyfile`, `/anime/*` и `/manga/*`).
//! Ответ — три части через `PAGE_SPLIT`: в `<head>` (заголовок, описание, канонический адрес, Open Graph), в `<div id="root">`
//! (название, факты, описание, жанры, ссылки на франшизу и похожие) и после него (разметка schema.org, `schema`). React после загрузки рисует
//! страницу поверх второй части, а третью не трогает.
//!
//! Безопасность: всё из данных экранируется (`esc`), в том числе фигурные скобки — Caddy исполняет вставку как шаблон, и `{{` из описания
//! тайтла не должно стать кодом шаблона. Скриптов и встроенных стилей нет (CSP сайта без исключений).

use std::fmt::Write;

use chrono::{DateTime, Utc};

use super::{
    super::{
        brief::{MangaBrief, TitleBrief},
        card::TitleCard,
        excerpt,
        language::Lang,
        similar::SimilarTitles,
    },
    answers::{self, TitleAnswers},
    facts, schema,
    shelf::{self, ShelfKind, Shelves},
    site::{Noun, Site, count, kind_word},
    week,
};
use crate::services::{diary::groups::FranchiseView, providers::MediaType};

/// Название сайта в разметке и превью ссылок.
pub const SITE_NAME: &str = "Neksa";
/// Разделитель частей страницы; Caddy делит ответ по нему.
pub const PAGE_SPLIT: &str = "<!--body-->";
/// Длина описания в `<meta name="description">`, знаков.
const META_CHARS: usize = 160;
/// Сколько жанров каждого раздела на главной.
const HOME_GENRES: usize = 12;

/// Экранирование для текста и атрибутов HTML и для шаблонов Caddy.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '{' => out.push_str("&#123;"),
            '}' => out.push_str("&#125;"),
            c => out.push(c),
        }
    }
    out
}

/// Раздел тайтла: главы и тома карточка отдаёт только у манги.
pub fn media_of(card: &TitleCard) -> MediaType {
    if card.title.manga.is_some() {
        MediaType::Manga
    } else {
        MediaType::Anime
    }
}

/// Адрес страницы тайтла (как `titlePath` на сайте).
pub fn path(media: MediaType, id: i64, slug: &str) -> String {
    let section = media.as_str();
    if slug.is_empty() {
        format!("/{section}/{id}")
    } else {
        format!("/{section}/{id}-{slug}")
    }
}

/// Общее для всех страниц начало `<head>`: заголовок, описание, канонический адрес, та же страница на другом языке и превью ссылки. `twins` — обе
/// языковые страницы отдаём поисковикам: ссылка на закрытую от них страницу ошибкой считалась бы у обеих.
pub(super) fn social(
    site: Site,
    title: &str,
    description: &str,
    path: &str,
    kind: &str,
    twins: bool,
) -> String {
    let (title, description, url) = (esc(title), esc(description), esc(&site.url(path)));
    let mut out = format!(
        r#"<title>{title}</title><meta name="description" content="{description}"><link rel="canonical" href="{url}">"#
    );
    if twins {
        out.push_str(&alternates(site, path));
    }
    let _ = write!(
        out,
        r#"<meta property="og:url" content="{url}"><meta property="og:site_name" content="{SITE_NAME}"><meta property="og:locale" content="{}"><meta property="og:type" content="{kind}"><meta property="og:title" content="{title}"><meta property="og:description" content="{description}">"#,
        site.words().locale
    );
    out
}

/// Языковые пары для поисковика; остальным языкам предлагаем английскую. Адреса обязаны быть абсолютными.
fn alternates(site: Site, path: &str) -> String {
    if site.origin.is_empty() {
        return String::new();
    }
    let url = |lang| esc(&Site { lang, ..site }.url(path));
    format!(
        r#"<link rel="alternate" hreflang="ru" href="{}"><link rel="alternate" hreflang="en" href="{1}"><link rel="alternate" hreflang="x-default" href="{1}">"#,
        url(Lang::Ru),
        url(Lang::En)
    )
}

/// Картинка превью страниц без своего постера.
pub(super) fn cover(site: Site) -> String {
    let file = match site.lang {
        Lang::Ru => "og.jpg",
        Lang::En => "og-en.jpg",
    };
    format!(
        r#"<meta property="og:image" content="{}/{file}">"#,
        esc(site.origin)
    )
}

/// `<head>`-часть: канонический адрес и превью должны быть абсолютными и вести на основной домен, с
/// какого бы адреса страницу ни открыли. Адреса нет — остаётся путь.
fn head(card: &TitleCard, site: Site, indexing: Indexing, now: DateTime<Utc>) -> String {
    let t = &card.title;
    let year = t.year.map(|y| format!(" ({y})")).unwrap_or_default();
    // объём: серии у аниме, главы у манги (у выходящей источник их числа не знает)
    let size = match &t.manga {
        None => t.episodes_total.map(|n| (n, Noun::Episode)),
        Some(m) => m.chapters_total.map(|n| (n, Noun::Chapter)),
    }
    .filter(|(n, _)| *n > 1)
    .map(|(n, noun)| format!(", {}", count(site.lang, n.into(), noun)))
    .unwrap_or_default();
    let kind = kind_word(site.lang, t.kind.as_deref());
    let title = match site.lang {
        Lang::Ru => format!("{}{year} — {kind}{size}", t.name),
        Lang::En => format!("{}{year} – {kind}{size}", t.name),
    };
    // у выходящего и анонса впереди то, ради чего страницу ищут: когда выйдет серия
    let news = (t.release_status != "released").then(|| facts::status(card, now, site.lang));
    let about = t.description.as_deref().unwrap_or(&title);
    let description = match news {
        Some(news) => excerpt::cut(&format!("{news} {about}"), META_CHARS),
        None => excerpt::cut(about, META_CHARS),
    };
    let indexed = facts::worth_indexing(&facts::Substance {
        popular: indexing.popular,
        ..facts::Substance::of(t)
    });
    let mut h = social(
        site,
        &title,
        &description,
        &path(media_of(card), t.id, &t.slug),
        if t.manga.is_some() {
            "book"
        } else {
            "video.tv_show"
        },
        indexed && indexing.twin,
    );
    if !indexed {
        h.push_str(r#"<meta name="robots" content="noindex, follow">"#);
    }
    if let Some(poster) = t
        .poster_url
        .as_deref()
        .filter(|p| p.starts_with("https://"))
    {
        let _ = write!(
            h,
            r#"<meta property="og:image" content="{}"><meta name="twitter:card" content="summary">"#,
            esc(poster)
        );
    }
    h
}

fn links(
    out: &mut String,
    site: Site,
    media: MediaType,
    label: &str,
    items: impl Iterator<Item = (i64, String, String)>,
) {
    link_list(
        out,
        label,
        items.map(|(id, slug, name)| (site.href(&path(media, id, &slug)), name)),
    );
}

/// Подписанный список ссылок: путь и название. Пустого списка нет.
pub(super) fn link_list(
    out: &mut String,
    label: &str,
    items: impl Iterator<Item = (String, String)>,
) {
    let mut items = items.peekable();
    if items.peek().is_none() {
        return;
    }
    let _ = write!(out, r#"<nav aria-label="{0}"><h2>{0}</h2><ul>"#, esc(label));
    for (path, name) in items {
        let _ = write!(
            out,
            r#"<li><a href="{}">{}</a></li>"#,
            esc(&path),
            esc(&name)
        );
    }
    out.push_str("</ul></nav>");
}

/// Что стоит на странице рядом с самим тайтлом.
pub struct Around<'a> {
    pub franchise: Option<&'a FranchiseView>,
    pub similar: &'a SimilarTitles,
    pub answers: &'a TitleAnswers,
    /// Полки каталога, на которые можно сослаться.
    pub known: &'a Shelves,
}

fn body(card: &TitleCard, around: &Around, site: Site, now: DateTime<Utc>) -> String {
    let Around {
        franchise,
        similar,
        answers,
        known,
    } = *around;
    let (t, w) = (&card.title, site.words());
    let media = media_of(card);
    let manga = |f: fn(&MangaBrief) -> Option<i32>| t.manga.as_ref().and_then(f);
    let mut b = String::from("<article data-prerender>");
    let _ = write!(b, "<h1>{}</h1>", esc(&t.name));
    if t.name_orig != t.name {
        let _ = write!(b, "<p>{}</p>", esc(&t.name_orig));
    }
    if !t.other_names.is_empty() {
        let names = t.other_names.join(" · ");
        let _ = write!(b, "<p>{}: {}</p>", w.other_names, esc(&names));
    }
    let facts = [
        t.score.map(|s| format!("{}: {s:.1}", w.score)),
        Some(kind_word(site.lang, t.kind.as_deref()).to_string()),
        t.year.map(|y| format!("{}: {y}", w.year)),
        t.episodes_total.map(|n| format!("{}: {n}", w.episodes)),
        manga(|m| m.chapters_total).map(|n| format!("{}: {n}", w.chapters)),
        manga(|m| m.volumes_total).map(|n| format!("{}: {n}", w.volumes)),
        t.latest_chapter
            .as_ref()
            .map(|c| format!("{}: {}", w.latest_chapter, c.number)),
    ];
    b.push_str("<ul>");
    for f in facts.into_iter().flatten() {
        let _ = write!(b, "<li>{}</li>", esc(&f));
    }
    b.push_str("</ul>");
    let _ = write!(b, "<p>{}</p>", esc(&facts::status(card, now, site.lang)));
    if let Some(d) = t.description.as_deref() {
        let _ = write!(b, "<p>{}</p>", esc(d));
        if let Some(who) = t.description_credit.as_deref() {
            let _ = write!(b, "<p>Synopsis by {}</p>", esc(who));
        }
    }
    b.push_str(&answers::html(answers, site));
    // жанр и сезон ведут на свои полки, если такая полка есть
    let genre = |name: &String| match known.genres.iter().find(|g| g.name == *name) {
        Some(g) => format!(
            r#"<a href="{}">{}</a>"#,
            esc(&site.href(&shelf::path(media, ShelfKind::Genre, &g.slug))),
            esc(name)
        ),
        None => esc(name),
    };
    if !t.genres.is_empty() {
        let genres: Vec<String> = t.genres.iter().map(genre).collect();
        let _ = write!(b, "<p>{}: {}</p>", w.genres, genres.join(", "));
    }
    if let Some(s) = t
        .season
        .as_ref()
        .filter(|s| known.has(ShelfKind::Season, &s.slug).is_some())
    {
        let _ = write!(
            b,
            r#"<p>{}: <a href="{}">{}</a></p>"#,
            w.season,
            esc(&site.href(&shelf::path(media, ShelfKind::Season, &s.slug))),
            esc(&s.name)
        );
    }
    if let Some(f) = franchise.filter(|f| f.titles.len() > 1) {
        let others = f
            .titles
            .iter()
            .filter(|m| m.id != t.id)
            .map(|m| (m.id, m.slug.clone(), m.name.clone()));
        links(&mut b, site, media, w.franchise, others);
    }
    if let Some((f, slug)) = franchise.and_then(|f| Some((f, f.page.as_ref()?))) {
        let _ = write!(
            b,
            r#"<p><a href="{}">{}: {}</a></p>"#,
            esc(&site.href(&shelf::path(media, ShelfKind::Franchise, slug))),
            esc(&f.name),
            match site.lang {
                Lang::Ru => "порядок просмотра",
                Lang::En => "watch order",
            }
        );
    }
    links(
        &mut b,
        site,
        media,
        if media.is_anime() {
            w.similar_anime
        } else {
            w.similar_manga
        },
        similar
            .items
            .iter()
            .map(|m| (m.id, m.slug.clone(), m.name.clone())),
    );
    b.push_str(&source(site));
    if let Some(url) = t.latest_chapter.as_ref().and_then(|c| c.url.as_deref()) {
        let _ = write!(
            b,
            r#"<p>{}: <a href="{}" rel="noopener noreferrer">MangaUpdates</a></p>"#,
            w.released_chapters,
            esc(url)
        );
    }
    b.push_str("</article>");
    b
}

/// Откуда данные страницы. Английские тексты пришли из Kitsu.
pub(super) fn source(site: Site) -> String {
    let from = match site.lang {
        Lang::Ru => "Shikimori",
        Lang::En => "Shikimori, Kitsu",
    };
    format!("<p>{}: {from}</p>", site.words().catalog_data)
}

/// Гостевая главная: то, чего нет в сборке сайта (`web/scripts/home-shell.mjs`), — адреса, зависящие от домена, и ссылки на популярные тайтлы.
/// Части те же, что у страницы тайтла.
pub fn home(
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

/// Что о тайтле знает только каталог, а поиску это важно.
#[derive(Debug, Clone, Copy)]
pub struct Indexing {
    /// Из самых популярных своего раздела.
    pub popular: bool,
    /// На другом языке этот тайтл тоже достоин поиска.
    pub twin: bool,
}

/// Все части страницы через `PAGE_SPLIT`.
pub fn render(
    card: &TitleCard,
    around: &Around,
    site: Site,
    indexing: Indexing,
    now: DateTime<Utc>,
) -> String {
    let media = media_of(card);
    let t = &card.title;
    let crumbs = [
        (
            site.words().section(media).to_owned(),
            format!("/{}", media.as_str()),
        ),
        (t.name.clone(), path(media, t.id, &t.slug)),
    ];
    let series = around.franchise.and_then(|f| {
        let slug = f.page.as_ref()?;
        Some((
            f.name.as_str(),
            shelf::path(media, ShelfKind::Franchise, slug),
        ))
    });
    format!(
        "{}{PAGE_SPLIT}{}{PAGE_SPLIT}{}{}{}",
        head(card, site, indexing, now),
        body(card, around, site, now),
        schema::title(card, series, site),
        schema::questions(around.answers),
        schema::breadcrumbs(site, &crumbs)
    )
}

#[cfg(test)]
mod tests {
    use super::{MediaType, esc, path};

    #[test]
    fn data_cannot_become_markup_or_a_caddy_template() {
        assert_eq!(
            esc(r#"<script>"a" & 'b'</script>"#),
            "&lt;script&gt;&quot;a&quot; &amp; &#39;b&#39;&lt;/script&gt;"
        );
        assert_eq!(
            esc("{{ httpInclude \"/x\" }}"),
            "&#123;&#123; httpInclude &quot;/x&quot; &#125;&#125;"
        );
    }

    #[test]
    fn the_page_path_drops_an_empty_slug() {
        assert_eq!(path(MediaType::Anime, 5, ""), "/anime/5");
        assert_eq!(
            path(MediaType::Anime, 5, "steins-gate"),
            "/anime/5-steins-gate"
        );
        assert_eq!(path(MediaType::Manga, 7, "berserk"), "/manga/7-berserk");
    }
}
