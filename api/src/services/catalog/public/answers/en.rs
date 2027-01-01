//! Ответы по-английски.

use chrono::NaiveDate;

use super::{
    super::{
        super::language::Lang,
        shelf::ShelfTitle,
        site::{self, Noun},
    },
    Episodes, Fact, Place, Whole,
};

fn count(n: i64, noun: Noun) -> String {
    site::count(Lang::En, n, noun)
}

fn day(d: NaiveDate) -> String {
    site::full_date(Lang::En, d)
}

/// “Title” (2013).
fn part(t: &ShelfTitle) -> String {
    let year = t.title.year.map(|y| format!(" ({y})")).unwrap_or_default();
    format!("“{}”{year}", t.title.name)
}

fn premiere(d: Option<NaiveDate>) -> String {
    match d {
        Some(d) => format!("Premieres: {}.", day(d)),
        None => "No premiere date yet.".into(),
    }
}

/// Вопрос и ответ о тайтле `name`.
pub(super) fn say(name: &str, fact: &Fact) -> (String, String) {
    match fact {
        Fact::Size { episodes, whole } => (
            match whole {
                Some(_) => format!("How many episodes and seasons does “{name}” have?"),
                None => format!("How many episodes does “{name}” have?"),
            },
            size(episodes, whole.as_ref()),
        ),
        Fact::Premiere(at) => (format!("When does “{name}” come out?"), premiere(*at)),
        Fact::NextEpisode(at) => (
            format!("When is the next episode of “{name}”?"),
            match at {
                Some(d) => format!("The next episode airs: {}.", day(*d)),
                None => "The date of the next episode isn't known yet.".into(),
            },
        ),
        Fact::Sequel { next, fresh } => (
            format!("Is there a sequel to “{name}”, and when is it out?"),
            sequel(*next, *fresh),
        ),
        Fact::Start {
            place,
            first,
            rest,
            approximate,
        } => {
            let mut text = start(name, place, first, rest);
            if *approximate {
                text.push_str(
                    " This order is provisional: how the parts connect is still being checked.",
                );
            }
            (format!("Where do I start with “{name}”?"), text)
        }
        Fact::Chapters {
            chapters,
            volumes,
            latest,
        } => (
            format!("How many chapters and volumes does “{name}” have?"),
            self::chapters(*chapters, *volumes, *latest),
        ),
        Fact::Finished(status) => (
            format!("Is “{name}” finished?"),
            match *status {
                "anons" => "No, no chapters are out yet.",
                "ongoing" => "No, new chapters are still coming out.",
                "paused" => "No, it is on hiatus, and no return date is known.",
                "discontinued" => "It was discontinued, so the story has no ending.",
                _ => "Yes, it is finished.",
            }
            .into(),
        ),
    }
}

fn size(episodes: &Episodes, whole: Option<&Whole>) -> String {
    let mut text = match *episodes {
        Episodes::All(n) => format!("{}.", count(n.into(), Noun::Episode)),
        Episodes::Out(n, Some(all)) => format!("{n} of {all} episodes are out."),
        Episodes::Out(n, None) => format!(
            "{} out so far, the total hasn't been announced.",
            count(n.into(), Noun::Episode)
        ),
        Episodes::Planned(Some(n)) => format!("Planned: {}.", count(n.into(), Noun::Episode)),
        Episodes::Planned(None) => "The number of episodes hasn't been announced yet.".into(),
    };
    match whole {
        Some(w) if w.seasons > 1 || w.movies > 0 => {
            let mut all = Vec::new();
            if w.seasons > 1 {
                all.push(format!(
                    "{} (split seasons counted separately)",
                    count(w.seasons, Noun::Season)
                ));
            } else if w.seasons == 1 {
                all.push(count(1, Noun::Season));
            }
            if let Some(n) = w.episodes.filter(|n| *n > 0) {
                all.push(count(n, Noun::Episode));
            }
            if w.movies > 0 {
                all.push(count(w.movies, Noun::Movie));
            }
            text.push_str(&format!(" The whole main story: {}.", all.join(", ")));
        }
        Some(w) if w.seasons == 1 && w.alone => text.push_str(" There are no other seasons yet."),
        _ => {}
    }
    text
}

fn sequel(next: Option<&ShelfTitle>, fresh: Option<&ShelfTitle>) -> String {
    let Some(next) = next else {
        return "No sequel is listed in the catalog, and there is no date.".into();
    };
    let mut text = match next.title.release_status.as_str() {
        "anons" => {
            return format!(
                "A sequel has been announced: “{}”. {}",
                next.title.name,
                premiere(next.aired_on)
            );
        }
        "ongoing" => return format!("Yes, it is airing now: {}.", part(next)),
        _ => format!("Yes, it is already out: {}.", part(next)),
    };
    if let Some(f) = fresh {
        text.push(' ');
        if f.title.release_status == "anons" {
            text.push_str(&format!(
                "A new part has been announced too: “{}”. {}",
                f.title.name,
                premiere(f.aired_on)
            ));
        } else {
            text.push_str(&format!("A new part is airing now: {}.", part(f)));
        }
    }
    text
}

fn start(name: &str, place: &Place, first: &ShelfTitle, rest: &[&ShelfTitle]) -> String {
    match place {
        Place::First => {
            let next: Vec<String> = rest.iter().take(3).map(|t| part(t)).collect();
            let more = match rest.len().saturating_sub(3) {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            format!(
                "Right here: it is the first part of the main story. Then watch {}{more}.",
                next.join(", ")
            )
        }
        Place::Later(n) => format!(
            "With {}. “{name}” is part {n} of the main story.",
            part(first)
        ),
        Place::Side => format!(
            "The main story starts with {}. “{name}” is an extra outside of it.",
            part(first)
        ),
    }
}

fn chapters(chapters: Option<i32>, volumes: Option<i32>, latest: Option<f64>) -> String {
    let all: Vec<String> = [
        chapters.map(|n| count(n.into(), Noun::Chapter)),
        volumes.map(|n| count(n.into(), Noun::Volume)),
    ]
    .into_iter()
    .flatten()
    .collect();
    match (all.is_empty(), latest) {
        (false, _) => format!("{}.", all.join(", ")),
        (true, Some(n)) => {
            format!("The total isn't known. The latest chapter in English is {n}.")
        }
        (true, None) => "The number of chapters isn't known.".into(),
    }
}
