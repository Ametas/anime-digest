//! Слова полки каталога: короткие заголовок и подпись видны на странице, `page_title` и `description` — только в выдаче поисковика (`<title>`, `<meta>`).
//! Пояснений на самих страницах нет (решение владельца 28.12.2026): список говорит сам за себя.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};

use super::{
    super::{language::Lang, season::Season},
    english,
    shelf::{Address, ShelfKind, ShelfRef, ShelfTitle, Shelves},
    site::{Noun, Site, count},
};

pub(super) struct Words {
    pub title: String,
    pub caption: Option<String>,
    pub page_title: String,
    pub description: String,
}

/// «A», «B» и «C».
fn names<'a>(lang: Lang, list: impl Iterator<Item = &'a str>, quote: bool) -> String {
    if lang == Lang::En {
        return english::names(list, quote);
    }
    let list: Vec<String> = list
        .take(3)
        .map(|n| {
            if quote {
                format!("«{n}»")
            } else {
                n.to_lowercase()
            }
        })
        .collect();
    match list.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} и {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

/// Частые жанры списка, большие первыми.
fn frequent(items: &[ShelfTitle]) -> Vec<&str> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for g in items.iter().flat_map(|i| &i.genres) {
        *count.entry(g).or_default() += 1;
    }
    let mut list: Vec<_> = count.into_iter().collect();
    list.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    list.into_iter().map(|(g, _)| g).collect()
}

impl Words {
    pub fn of(
        site: Site,
        address: &Address,
        entry: Option<&ShelfRef>,
        known: &Shelves,
        items: &[ShelfTitle],
        total: i64,
        now: DateTime<Utc>,
    ) -> Self {
        let anime = address.media.is_anime();
        let lang = site.lang;
        let top = names(lang, items.iter().map(|i| i.title.name.as_str()), true);
        match (&address.shelf, entry) {
            (Some((ShelfKind::Season, slug)), Some(entry)) => {
                Self::season(lang, slug, entry, items, &top, now)
            }
            (Some((ShelfKind::Genre, _)), Some(entry)) if lang == Lang::En => {
                let (title, page_title, description) = english::genre(address.media, entry, &top);
                Self {
                    title,
                    caption: Some(count(lang, total, Noun::Title)),
                    page_title,
                    description,
                }
            }
            (Some((ShelfKind::Genre, _)), Some(entry)) => {
                let (best, what) = if anime {
                    ("лучшее аниме", "аниме")
                } else {
                    ("лучшая манга", "манги")
                };
                Self {
                    title: format!("{}: {best}", entry.name),
                    caption: Some(count(lang, total, Noun::Title)),
                    page_title: format!("{}: {best} по оценкам", entry.name),
                    description: format!(
                        "В каталоге {} {what} с меткой «{}». Здесь лучшие по оценкам зрителей с поправкой на популярность, от каждой франшизы — {}. Выше всех {top}.",
                        entry.titles,
                        entry.name,
                        if anime {
                            "один сезон или фильм"
                        } else {
                            "одна история"
                        },
                    ),
                }
            }
            _ => {
                let genres = names(lang, known.genres.iter().map(|g| g.name.as_str()), false);
                let what = if anime {
                    "Аниме по сезонам и жанрам"
                } else {
                    "Манга, манхва и маньхуа по жанрам"
                };
                let mut intro =
                    format!("{what}: описания, оценки, порядок франшиз и что смотрят вместе.");
                if !genres.is_empty() {
                    intro.push_str(&format!(" Самые большие жанры: {genres}."));
                }
                if !top.is_empty() {
                    intro.push_str(&format!(" Популярнее всего {top}."));
                }
                let title = site.words().root(address.media);
                if lang == Lang::En {
                    return Self {
                        title: title.into(),
                        caption: None,
                        page_title: format!("{title} by genre"),
                        description: english::root(address.media, &genres, &top),
                    };
                }
                Self {
                    title: title.into(),
                    caption: None,
                    page_title: format!("{title} по жанрам"),
                    description: intro,
                }
            }
        }
    }

    fn season(
        lang: Lang,
        slug: &str,
        entry: &ShelfRef,
        items: &[ShelfTitle],
        top: &str,
        now: DateTime<Utc>,
    ) -> Self {
        let season = Season::parse(slug);
        let name_of = season.map_or_else(|| entry.name.clone(), Season::name_of);
        let past = season < Some(Season::at((now + Duration::hours(3)).date_naive()));
        let kind = |kind: &str| {
            items
                .iter()
                .filter(|i| i.title.kind.as_deref() == Some(kind))
                .count() as i64
        };
        let (tv, movies) = (kind("tv"), kind("movie"));
        let genres = names(lang, frequent(items).into_iter(), false);
        let caption = Some(count(lang, entry.titles, Noun::Premiere));
        if lang == Lang::En {
            let (title, page_title, description) =
                english::season(entry, past, (tv, movies), &genres, top);
            return Self {
                title,
                caption,
                page_title,
                description,
            };
        }
        let mut intro = format!(
            "{}: {}",
            entry.name,
            count(lang, entry.titles, Noun::Premiere)
        );
        if tv > 0 && movies > 0 {
            intro.push_str(&format!(
                ", из них {} и {}",
                count(lang, tv, Noun::Series),
                count(lang, movies, Noun::Movie)
            ));
        }
        intro.push_str(&format!(
            ". Чаще всего встречаются {genres}. {}: {top}.",
            if past {
                "Самые популярные"
            } else {
                "Больше всего ждут и смотрят"
            }
        ));
        let title = format!("Аниме {name_of}");
        Self {
            page_title: if past {
                format!("{title}: список сериалов и фильмов")
            } else {
                format!("{title}: премьеры и даты выхода")
            },
            title,
            caption,
            description: intro,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_listed_like_in_speech() {
        let list = |n: usize| names(Lang::Ru, ["А", "Б", "В", "Г"].into_iter().take(n), true);
        assert_eq!(list(4), "«А», «Б» и «В»");
        assert_eq!(list(1), "«А»");
        assert_eq!(list(0), "");
    }
}
