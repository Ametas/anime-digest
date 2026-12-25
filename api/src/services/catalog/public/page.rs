//! HTML страницы тайтла для поисковиков и превью ссылок: то, что Caddy подставляет в оболочку сайта (`deploy/Caddyfile`, `/anime/*` и `/manga/*`).
//! Ответ — две части через `PAGE_SPLIT`: в `<head>` (заголовок, описание, канонический адрес, Open Graph) и в `<div id="root">`
//! (название, факты, описание, жанры, ссылки на франшизу и похожие). React после загрузки рисует страницу поверх.
//!
//! Безопасность: всё из данных экранируется (`esc`), в том числе фигурные скобки — Caddy исполняет вставку как шаблон, и `{{` из описания
//! тайтла не должно стать кодом шаблона. Скриптов и встроенных стилей нет (CSP сайта без исключений).

use std::fmt::Write;

use anime_core::text::plural;

use super::super::{brief::MangaBrief, card::TitleCard, excerpt, similar::SimilarTitles};
use crate::services::{diary::groups::FranchiseView, providers::MediaType};

/// Разделитель частей `<head>` и тела; Caddy делит ответ по нему.
pub const PAGE_SPLIT: &str = "<!--body-->";
/// Длина описания в `<meta name="description">`, знаков.
const META_CHARS: usize = 160;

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

fn kind_word(kind: Option<&str>) -> &'static str {
    match kind {
        Some("tv") => "аниме-сериал",
        Some("movie") => "аниме-фильм",
        Some("ova") => "OVA",
        Some("ona") => "ONA",
        Some("special" | "tv_special") => "спецвыпуск",
        Some("music" | "pv" | "cm") => "клип",
        Some("manga") => "манга",
        Some("manhwa") => "манхва",
        Some("manhua") => "маньхуа",
        Some("light_novel") => "ранобэ",
        Some("novel") => "роман",
        Some("one_shot") => "манга, ваншот",
        Some("doujin") => "додзинси",
        _ => "аниме",
    }
}

fn head(card: &TitleCard) -> String {
    let t = &card.title;
    let year = t.year.map(|y| format!(" ({y})")).unwrap_or_default();
    // объём: серии у аниме, главы у манги (у выходящей источник их числа не знает)
    let size = match &t.manga {
        None => t.episodes_total.map(|n| (n, ["серия", "серии", "серий"])),
        Some(m) => m.chapters_total.map(|n| (n, ["глава", "главы", "глав"])),
    }
    .filter(|(n, _)| *n > 1)
    .map(|(n, w)| format!(", {n} {}", plural(i64::from(n), w[0], w[1], w[2])))
    .unwrap_or_default();
    let title = format!("{}{year} — {}{size}", t.name, kind_word(t.kind.as_deref()));
    let description = t
        .description
        .as_deref()
        .map(|d| excerpt::cut(d, META_CHARS))
        .unwrap_or_else(|| title.clone());
    let mut h = String::new();
    let _ = write!(h, "<title>{}</title>", esc(&title));
    let _ = write!(
        h,
        r#"<meta name="description" content="{}">"#,
        esc(&description)
    );
    let _ = write!(
        h,
        r#"<link rel="canonical" href="{}">"#,
        esc(&path(media_of(card), t.id, &t.slug))
    );
    let _ = write!(
        h,
        r#"<meta property="og:type" content="{}"><meta property="og:title" content="{}">"#,
        if t.manga.is_some() {
            "book"
        } else {
            "video.tv_show"
        },
        esc(&title)
    );
    let _ = write!(
        h,
        r#"<meta property="og:description" content="{}">"#,
        esc(&description)
    );
    if let Some(poster) = t
        .poster_url
        .as_deref()
        .filter(|p| p.starts_with("https://"))
    {
        let _ = write!(h, r#"<meta property="og:image" content="{}">"#, esc(poster));
    }
    h
}

fn links(
    out: &mut String,
    media: MediaType,
    label: &str,
    items: impl Iterator<Item = (i64, String, String)>,
) {
    let items: Vec<_> = items.collect();
    if items.is_empty() {
        return;
    }
    let _ = write!(
        out,
        r#"<nav aria-label="{}"><h2>{}</h2><ul>"#,
        esc(label),
        esc(label)
    );
    for (id, slug, name) in items {
        let _ = write!(
            out,
            r#"<li><a href="{}">{}</a></li>"#,
            esc(&path(media, id, &slug)),
            esc(&name)
        );
    }
    out.push_str("</ul></nav>");
}

fn body(card: &TitleCard, franchise: Option<&FranchiseView>, similar: &SimilarTitles) -> String {
    let t = &card.title;
    let media = media_of(card);
    let manga = |f: fn(&MangaBrief) -> Option<i32>| t.manga.as_ref().and_then(f);
    let mut b = String::from("<article>");
    let _ = write!(b, "<h1>{}</h1>", esc(&t.name));
    if t.name_orig != t.name {
        let _ = write!(b, "<p>{}</p>", esc(&t.name_orig));
    }
    let facts = [
        t.score.map(|s| format!("Оценка: {s:.1}")),
        Some(kind_word(t.kind.as_deref()).to_string()),
        t.year.map(|y| format!("Год: {y}")),
        t.episodes_total.map(|n| format!("Серий: {n}")),
        manga(|m| m.chapters_total).map(|n| format!("Глав: {n}")),
        manga(|m| m.volumes_total).map(|n| format!("Томов: {n}")),
        t.latest_chapter
            .as_ref()
            .map(|c| format!("Последняя глава на английском: {}", c.number)),
    ];
    b.push_str("<ul>");
    for f in facts.into_iter().flatten() {
        let _ = write!(b, "<li>{}</li>", esc(&f));
    }
    b.push_str("</ul>");
    if let Some(d) = t.description.as_deref() {
        let _ = write!(b, "<p>{}</p>", esc(d));
    }
    if !t.genres.is_empty() {
        let _ = write!(b, "<p>Жанры: {}</p>", esc(&t.genres.join(", ")));
    }
    if let Some(f) = franchise.filter(|f| f.titles.len() > 1) {
        let others = f
            .titles
            .iter()
            .filter(|m| m.id != t.id)
            .map(|m| (m.id, m.slug.clone(), m.name.clone()));
        links(&mut b, media, "Франшиза", others);
    }
    links(
        &mut b,
        media,
        if media.is_anime() {
            "С этим смотрят"
        } else {
            "Нравится тем же читателям"
        },
        similar
            .items
            .iter()
            .map(|m| (m.id, m.slug.clone(), m.name.clone())),
    );
    b.push_str("<p>Данные каталога: Shikimori</p>");
    if let Some(url) = t.latest_chapter.as_ref().and_then(|c| c.url.as_deref()) {
        let _ = write!(
            b,
            r#"<p>Вышедшие главы: <a href="{}" rel="noopener noreferrer">MangaUpdates</a></p>"#,
            esc(url)
        );
    }
    b.push_str("</article>");
    b
}

/// Обе части страницы через `PAGE_SPLIT`.
pub fn render(
    card: &TitleCard,
    franchise: Option<&FranchiseView>,
    similar: &SimilarTitles,
) -> String {
    format!(
        "{}{PAGE_SPLIT}{}",
        head(card),
        body(card, franchise, similar)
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
