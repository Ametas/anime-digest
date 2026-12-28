//! Заголовок и вступление полки каталога: собственный текст страницы из данных списка, а не шаблон с одним подставленным словом.

use std::collections::HashMap;

use anime_core::text::plural;
use chrono::{DateTime, Duration, Utc};

use super::{
    super::season::Season,
    shelf::{Address, ShelfKind, ShelfRef, ShelfTitle, Shelves},
};

pub(super) struct Words {
    pub title: String,
    pub intro: String,
}

/// «A», «B» и «C».
fn names<'a>(list: impl Iterator<Item = &'a str>, quote: bool) -> String {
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
        address: &Address,
        entry: Option<&ShelfRef>,
        known: &Shelves,
        items: &[ShelfTitle],
        now: DateTime<Utc>,
    ) -> Self {
        let anime = address.media.is_anime();
        let top = names(items.iter().map(|i| i.title.name.as_str()), true);
        match (&address.shelf, entry) {
            (Some((ShelfKind::Season, slug)), Some(entry)) => {
                Self::season(slug, entry, items, &top, now)
            }
            (Some((ShelfKind::Genre, _)), Some(entry)) => {
                let (best, what) = if anime {
                    ("лучшее аниме", "аниме")
                } else {
                    ("лучшая манга", "манги")
                };
                Self {
                    title: format!("{}: {best}", entry.name),
                    intro: format!(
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
                let genres = names(known.genres.iter().map(|g| g.name.as_str()), false);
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
                Self {
                    title: if anime {
                        "Каталог аниме".into()
                    } else {
                        "Каталог манги".into()
                    },
                    intro,
                }
            }
        }
    }

    fn season(
        slug: &str,
        entry: &ShelfRef,
        items: &[ShelfTitle],
        top: &str,
        now: DateTime<Utc>,
    ) -> Self {
        let season = Season::parse(slug);
        let name_of = season.map_or_else(|| entry.name.clone(), Season::name_of);
        let past = season < Some(Season::at((now + Duration::hours(3)).date_naive()));
        let count = |kind: &str| {
            items
                .iter()
                .filter(|i| i.title.kind.as_deref() == Some(kind))
                .count() as i64
        };
        let (tv, movies) = (count("tv"), count("movie"));
        let mut intro = format!(
            "{}: {} {}",
            entry.name,
            entry.titles,
            plural(entry.titles, "премьера", "премьеры", "премьер")
        );
        if tv > 0 && movies > 0 {
            intro.push_str(&format!(
                ", из них {tv} {} и {movies} {}",
                plural(tv, "сериал", "сериала", "сериалов"),
                plural(movies, "фильм", "фильма", "фильмов")
            ));
        }
        let genres = names(frequent(items).into_iter(), false);
        intro.push_str(&format!(
            ". Чаще всего встречаются {genres}. {}: {top}.",
            if past {
                "Самые популярные"
            } else {
                "Больше всего ждут и смотрят"
            }
        ));
        Self {
            title: if past {
                format!("Аниме {name_of}: список сериалов и фильмов")
            } else {
                format!("Аниме {name_of}: премьеры и даты выхода")
            },
            intro,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_listed_like_in_speech() {
        let list = |n: usize| names(["А", "Б", "В", "Г"].into_iter().take(n), true);
        assert_eq!(list(4), "«А», «Б» и «В»");
        assert_eq!(list(1), "«А»");
        assert_eq!(list(0), "");
    }
}
