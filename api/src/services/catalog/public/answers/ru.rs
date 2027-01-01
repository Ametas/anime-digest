//! Ответы по-русски.

use anime_core::text::plural;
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
    site::count(Lang::Ru, n, noun)
}

fn day(d: NaiveDate) -> String {
    site::full_date(Lang::Ru, d)
}

/// «Название» (2013).
fn part(t: &ShelfTitle) -> String {
    let year = t.title.year.map(|y| format!(" ({y})")).unwrap_or_default();
    format!("«{}»{year}", t.title.name)
}

fn premiere(d: Option<NaiveDate>) -> String {
    match d {
        Some(d) => format!("Премьера: {}.", day(d)),
        None => "Дата премьеры пока неизвестна.".into(),
    }
}

/// Вопрос и ответ о тайтле `name`.
pub(super) fn say(name: &str, fact: &Fact) -> (String, String) {
    match fact {
        Fact::Size { episodes, whole } => (
            match whole {
                Some(_) => format!("«{name}»: сколько серий и сезонов?"),
                None => format!("«{name}»: сколько серий?"),
            },
            size(episodes, whole.as_ref()),
        ),
        Fact::Premiere(at) => (format!("Когда выйдет «{name}»?"), premiere(*at)),
        Fact::NextEpisode(at) => (
            format!("«{name}»: когда следующая серия?"),
            match at {
                Some(d) => format!("Следующая серия: {}.", day(*d)),
                None => "Дата следующей серии пока неизвестна.".into(),
            },
        ),
        Fact::Sequel { next, fresh } => (
            format!("«{name}»: будет ли продолжение и когда?"),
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
                text.push_str(" Порядок предварительный: связи между частями ещё уточняются.");
            }
            (format!("С чего начать смотреть «{name}»?"), text)
        }
        Fact::Chapters {
            chapters,
            volumes,
            latest,
        } => (
            format!("«{name}»: сколько глав и томов?"),
            self::chapters(*chapters, *volumes, *latest),
        ),
        Fact::Finished(status) => (
            format!("«{name}»: закончен ли выпуск?"),
            match *status {
                "anons" => "Нет, главы ещё не выходили.",
                "ongoing" => "Нет, новые главы ещё выходят.",
                "paused" => "Нет, выход приостановлен, когда он возобновится, неизвестно.",
                "discontinued" => "Выпуск прекращён, история не закончена.",
                _ => "Да, выпуск завершён.",
            }
            .into(),
        ),
    }
}

fn size(episodes: &Episodes, whole: Option<&Whole>) -> String {
    let mut text = match *episodes {
        Episodes::All(n) => format!("{}.", count(n.into(), Noun::Episode)),
        Episodes::Out(n, all) => {
            let out = plural(n.into(), "Вышла", "Вышли", "Вышло");
            match all {
                Some(all) => format!("{out} {n} из {all} серий."),
                None => format!(
                    "{out} {}, сколько будет всего, не объявлено.",
                    count(n.into(), Noun::Episode)
                ),
            }
        }
        Episodes::Planned(Some(n)) => format!("Запланировано: {}.", count(n.into(), Noun::Episode)),
        Episodes::Planned(None) => "Число серий ещё не объявлено.".into(),
    };
    match whole {
        Some(w) if w.seasons > 1 || w.movies > 0 => {
            let mut all = Vec::new();
            if w.seasons > 1 {
                all.push(format!(
                    "{} (части одного сезона считаем отдельно)",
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
            text.push_str(&format!(" Вся основная история: {}.", all.join(", ")));
        }
        Some(w) if w.seasons == 1 && w.alone => text.push_str(" Других сезонов пока нет."),
        _ => {}
    }
    text
}

fn sequel(next: Option<&ShelfTitle>, fresh: Option<&ShelfTitle>) -> String {
    let Some(next) = next else {
        return "Анонса продолжения в каталоге нет, дата неизвестна.".into();
    };
    let mut text = match next.title.release_status.as_str() {
        "anons" => {
            return format!(
                "Продолжение анонсировано: «{}». {}",
                next.title.name,
                premiere(next.aired_on)
            );
        }
        "ongoing" => return format!("Продолжение выходит сейчас: {}.", part(next)),
        _ => format!("Продолжение уже вышло: {}.", part(next)),
    };
    if let Some(f) = fresh {
        text.push(' ');
        if f.title.release_status == "anons" {
            text.push_str(&format!(
                "Анонсирована и новая часть: «{}». {}",
                f.title.name,
                premiere(f.aired_on)
            ));
        } else {
            text.push_str(&format!("Сейчас выходит новая часть: {}.", part(f)));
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
                n => format!(" и ещё {}", count(n as i64, Noun::Part)),
            };
            format!(
                "С него и начинать: это первая часть основной истории. Дальше по порядку: {}{more}.",
                next.join(", ")
            )
        }
        Place::Later(n) => format!(
            "С части {}. «{name}» по порядку {n}-я часть основной истории.",
            part(first)
        ),
        Place::Side => format!(
            "Основная история начинается с части {}. «{name}» в неё не входит, это дополнение.",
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
            format!("Общее число глав неизвестно. Последняя глава на английском: {n}.")
        }
        (true, None) => "Число глав неизвестно.".into(),
    }
}
