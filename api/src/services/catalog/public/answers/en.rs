//! Ответы по-английски.

use chrono::NaiveDate;

use super::{
    super::{
        super::language::Lang,
        shelf::ShelfTitle,
        site::{self, Noun},
    },
    Episodes, Fact, NAMED, Next, Place, Whole,
    order::{Order, Start},
};
use crate::services::providers::MediaType;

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

const PROVISIONAL: &str =
    " This order is provisional: how the parts connect is still being checked.";

/// Первые части списка и сколько осталось.
fn following(list: &[&ShelfTitle]) -> String {
    let named: Vec<String> = list.iter().take(NAMED).map(|t| part(t)).collect();
    let more = match list.len().saturating_sub(NAMED) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!("{}{more}", named.join(", "))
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

fn sequel(next: Option<Next>, fresh: Option<Next>) -> String {
    let Some(next) = next else {
        return "No sequel is listed in the catalog, and there is no date.".into();
    };
    let mut text = match next.part.title.release_status.as_str() {
        "anons" => {
            return format!(
                "A sequel has been announced: “{}”. {}",
                next.part.title.name,
                premiere(next.premiere)
            );
        }
        "ongoing" => return format!("Yes, it is airing now: {}.", part(next.part)),
        _ => format!("Yes, it is already out: {}.", part(next.part)),
    };
    if let Some(f) = fresh {
        text.push(' ');
        if f.part.title.release_status == "anons" {
            text.push_str(&format!(
                "A new part has been announced too: “{}”. {}",
                f.part.title.name,
                premiere(f.premiere)
            ));
        } else {
            text.push_str(&format!("A new part is airing now: {}.", part(f.part)));
        }
    }
    text
}

fn start(name: &str, place: &Place, first: &ShelfTitle, rest: &[&ShelfTitle]) -> String {
    match place {
        Place::First => {
            format!(
                "Right here: it is the first part of the main story. Then watch {}.",
                following(rest)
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

/// “34 hours”; меньше полутора часов — “24 minutes”.
fn time(minutes: i64) -> String {
    match minutes {
        ..90 => format!("{minutes} minutes"),
        _ => count((minutes + 30) / 60, Noun::Hour),
    }
}

/// Вопросы и ответы о порядке просмотра франшизы `name`.
pub(super) fn order(name: &str, o: &Order) -> Vec<(String, String)> {
    let begin = match &o.start {
        Start::Story {
            first,
            rest,
            approximate,
        } => {
            let mut text = format!("Start with {}", part(first));
            if !rest.is_empty() {
                text.push_str(&format!(", then watch {}", following(rest)));
            }
            text.push('.');
            if *approximate {
                text.push_str(PROVISIONAL);
            }
            text
        }
        Start::Many(known) => format!(
            "The franchise tells several separate stories, so there is no single order. The best known part is {}.",
            part(known)
        ),
    };
    let mut all = vec![(
        format!("What order should I watch “{name}” in, and where do I start?"),
        begin,
    )];
    if let Some(extras) = &o.extras {
        all.push((
            format!("What can I skip in “{name}”?"),
            if extras.is_empty() {
                "Nothing: every part belongs to the main story.".into()
            } else {
                format!(
                    "Specials and side stories, the plot is clear without them: {}.",
                    following(extras)
                )
            },
        ));
    }
    if let Some(main) = o.main_minutes {
        let mut text = match o.start {
            Start::Story { .. } => {
                format!("The main story released so far takes about {}.", time(main))
            }
            Start::Many(_) => {
                format!(
                    "The series and movies released so far take about {}.",
                    time(main)
                )
            }
        };
        if let Some(whole) = o.all_minutes.filter(|m| time(*m) != time(main)) {
            text.push_str(&format!(" With all the extras, about {}.", time(whole)));
        }
        all.push((format!("How long does it take to watch “{name}”?"), text));
    }
    let more = match &o.coming {
        None => "No new part is listed in the catalog, and there is no date.".into(),
        Some(n) if n.part.title.release_status == "ongoing" => {
            format!("A new part is airing now: {}.", part(n.part))
        }
        Some(n) => format!(
            "A new part has been announced: “{}”. {}",
            n.part.title.name,
            premiere(n.premiere)
        ),
    };
    all.push((format!("Will there be more “{name}”?"), more));
    all
}

/// Вопросы и ответы о похожем на `name`.
pub(super) fn like(
    media: MediaType,
    name: &str,
    first: &[&ShelfTitle],
    genres: &[&str],
) -> Vec<(String, String)> {
    let verb = if media.is_anime() { "watch" } else { "read" };
    let mut all = vec![(
        format!("What should I {verb} if I liked “{name}”?"),
        format!(
            "Start with these, they are the closest: {}.",
            following(first)
        ),
    )];
    if !genres.is_empty() {
        all.push((
            format!("What do they have in common with “{name}”?"),
            format!("The genres they share most often: {}.", genres.join(", ")),
        ));
    }
    all
}
