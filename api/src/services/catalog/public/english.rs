//! Английские предложения открытых страниц: те же факты, что у русских соседей (`facts`, `shelf_words`, `franchise`, `week`), своими словами.

use chrono::{DateTime, Utc};

use super::{
    super::card::TitleDetails,
    shelf::{ShelfRef, ShelfTitle},
    site::{Noun, count, day, full_date},
};
use crate::services::{catalog::language::Lang, providers::MediaType, schedule::Schedule};

fn of(n: i64, noun: Noun) -> String {
    count(Lang::En, n, noun)
}

/// “A”, “B” and “C”.
pub(super) fn names<'a>(list: impl Iterator<Item = &'a str>, quote: bool) -> String {
    let list: Vec<String> = list
        .take(3)
        .map(|n| {
            if quote {
                format!("“{n}”")
            } else {
                n.to_lowercase()
            }
        })
        .collect();
    match list.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

pub(super) fn manga_status(t: &TitleDetails) -> String {
    let state = match t.release_status.as_str() {
        "anons" => "Announced, no chapters yet",
        "ongoing" => "Publishing now",
        "paused" => "On hiatus",
        "discontinued" => "Discontinued",
        _ => "Finished",
    };
    match t.aired_on.filter(|_| t.release_status != "anons") {
        Some(date) => format!("{state}. First published: {}.", full_date(Lang::En, date)),
        None => format!("{state}."),
    }
}

/// Дни — по UTC: у читателей английских страниц нет общего пояса.
pub(super) fn anime_status(t: &TitleDetails, now: DateTime<Utc>) -> String {
    let date = |d| full_date(Lang::En, d);
    let mut text = match t.release_status.as_str() {
        "anons" => match t.aired_on {
            Some(d) => format!("Announced. Premieres: {}.", date(d)),
            None => "Announced, no premiere date yet.".into(),
        },
        "ongoing" => match (t.episodes_aired, t.episodes_total) {
            (0, _) => "Airing now.".into(),
            (n, Some(all)) if all >= n => format!("Airing now: {n} of {all} episodes are out."),
            (n, _) => format!("Airing now: {} out.", of(n.into(), Noun::Episode)),
        },
        _ => match t.aired_on {
            Some(d) => format!("Finished airing. Premiered: {}.", date(d)),
            None => "Finished airing.".into(),
        },
    };
    if let Some(at) = t
        .next_episode_at
        .filter(|at| *at > now && t.release_status == "ongoing")
    {
        text.push_str(&format!(" Next episode: {}.", date(at.date_naive())));
    }
    if let Some(min) = t.duration_min.filter(|m| *m > 0) {
        text.push_str(&format!(" Episode length: {min} min."));
    }
    text
}

/// Заголовок полки жанра и описание для выдачи.
pub(super) fn genre(media: MediaType, entry: &ShelfRef, top: &str) -> (String, String, String) {
    let (what, one) = if media.is_anime() {
        ("anime", "one season or movie")
    } else {
        ("manga", "one story")
    };
    let name = &entry.name;
    (
        format!("Best {name} {what}"),
        format!("Best {name} {what} by rating"),
        format!(
            "The catalog has {} tagged “{name}”. These are the highest rated, adjusted for popularity, with {one} per franchise. At the top: {top}.",
            of(entry.titles, Noun::Title)
        ),
    )
}

/// Описание раздела каталога.
pub(super) fn root(media: MediaType, genres: &str, top: &str) -> String {
    let what = if media.is_anime() {
        "Anime by season and genre"
    } else {
        "Manga, manhwa and manhua by genre"
    };
    let mut intro =
        format!("{what}: synopses, scores, franchise order and what people watch along with them.");
    if !genres.is_empty() {
        intro.push_str(&format!(" The biggest genres: {genres}."));
    }
    if !top.is_empty() {
        intro.push_str(&format!(" The most popular: {top}."));
    }
    intro
}

/// Сезон: заголовок страницы, заголовок для выдачи и описание. `tv` и `movies` — сколько сериалов и фильмов.
pub(super) fn season(
    entry: &ShelfRef,
    past: bool,
    (tv, movies): (i64, i64),
    genres: &str,
    top: &str,
) -> (String, String, String) {
    let title = format!("{} anime", entry.name);
    let mut intro = format!("{}: {}", entry.name, of(entry.titles, Noun::Premiere));
    if tv > 0 && movies > 0 {
        intro.push_str(&format!(
            ", including {} and {}",
            of(tv, Noun::Series),
            of(movies, Noun::Movie)
        ));
    }
    intro.push_str(&format!(
        ". The most common genres are {genres}. {}: {top}.",
        if past {
            "Most popular"
        } else {
            "Most anticipated and watched"
        }
    ));
    let page = if past {
        format!("{title}: series and movies")
    } else {
        format!("{title}: premieres and release dates")
    };
    (title, page, intro)
}

/// `first` — с чего начинать; у франшизы из нескольких историй такого нет.
pub(super) fn franchise(name: &str, parts: usize, first: Option<&ShelfTitle>) -> String {
    let start = first
        .map(|f| {
            let year = f.title.year.map(|y| format!(" ({y})")).unwrap_or_default();
            format!(" Start with “{}”{year}.", f.title.name)
        })
        .unwrap_or_default();
    format!(
        "How to watch “{name}” in order: all {} anime of the franchise by release date, with the main story kept apart from specials.{start}",
        parts
    )
}

/// Описание недели; `best` — самые заметные тайтлы. Русскую озвучку здесь не называем.
pub(super) fn week(s: &Schedule, episodes: i64, best: &str) -> String {
    let days = format!("{} to {}", day(Lang::En, s.from), day(Lang::En, s.to));
    if episodes == 0 {
        return format!("{days}: the schedule isn't ready yet, check back later.");
    }
    format!(
        "{days}: {} airing in Japan, including {best}. Times are in UTC.",
        of(episodes, Noun::Episode)
    )
}
