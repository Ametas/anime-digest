//! Ответы по-русски.

use anime_core::text::plural;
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

const PROVISIONAL: &str = " Порядок предварительный: связи между частями ещё уточняются.";

/// Первые части списка и сколько осталось.
fn following(list: &[&ShelfTitle]) -> String {
    let named: Vec<String> = list.iter().take(NAMED).map(|t| part(t)).collect();
    let more = match list.len().saturating_sub(NAMED) {
        0 => String::new(),
        n => format!(" и ещё {}", count(n as i64, Noun::Part)),
    };
    format!("{}{more}", named.join(", "))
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
                text.push_str(PROVISIONAL);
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

fn sequel(next: Option<Next>, fresh: Option<Next>) -> String {
    let Some(next) = next else {
        return "Анонса продолжения в каталоге нет, дата неизвестна.".into();
    };
    let mut text = match next.part.title.release_status.as_str() {
        "anons" => {
            return format!(
                "Продолжение анонсировано: «{}». {}",
                next.part.title.name,
                premiere(next.premiere)
            );
        }
        "ongoing" => return format!("Продолжение выходит сейчас: {}.", part(next.part)),
        _ => format!("Продолжение уже вышло: {}.", part(next.part)),
    };
    if let Some(f) = fresh {
        text.push(' ');
        if f.part.title.release_status == "anons" {
            text.push_str(&format!(
                "Анонсирована и новая часть: «{}». {}",
                f.part.title.name,
                premiere(f.premiere)
            ));
        } else {
            text.push_str(&format!("Сейчас выходит новая часть: {}.", part(f.part)));
        }
    }
    text
}

fn start(name: &str, place: &Place, first: &ShelfTitle, rest: &[&ShelfTitle]) -> String {
    match place {
        Place::First => {
            format!(
                "С него и начинать: это первая часть основной истории. Дальше по порядку: {}.",
                following(rest)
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

/// Минуты часами после слова «около»: «34 часов», «21 часа»; меньше полутора часов — «24 минут».
fn time(minutes: i64) -> String {
    match minutes {
        ..90 => format!("{minutes} {}", plural(minutes, "минуты", "минут", "минут")),
        _ => {
            let hours = (minutes + 30) / 60;
            format!("{hours} {}", plural(hours, "часа", "часов", "часов"))
        }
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
            let mut text = format!("Начните с части {}", part(first));
            if !rest.is_empty() {
                text.push_str(&format!(", дальше {}", following(rest)));
            }
            text.push('.');
            if *approximate {
                text.push_str(PROVISIONAL);
            }
            text
        }
        Start::Many(known) => format!(
            "Во франшизе несколько отдельных историй, единого порядка у них нет. Самая известная часть: {}.",
            part(known)
        ),
    };
    let mut all = vec![(
        format!("В каком порядке смотреть «{name}» и с чего начать?"),
        begin,
    )];
    if let Some(extras) = &o.extras {
        all.push((
            format!("«{name}»: что можно пропустить?"),
            if extras.is_empty() {
                "Ничего: все части относятся к основной истории.".into()
            } else {
                format!(
                    "Спецвыпуски и побочные истории, сюжет понятен и без них: {}.",
                    following(extras)
                )
            },
        ));
    }
    if let Some(main) = o.main_minutes {
        let mut text = match o.start {
            Start::Story { .. } => {
                format!("На вышедшую основную историю уйдёт около {}.", time(main))
            }
            Start::Many(_) => format!("На вышедшие сериалы и фильмы уйдёт около {}.", time(main)),
        };
        if let Some(whole) = o.all_minutes.filter(|m| time(*m) != time(main)) {
            text.push_str(&format!(" Со всем дополнительным около {}.", time(whole)));
        }
        all.push((format!("«{name}»: сколько времени займёт просмотр?"), text));
    }
    let more = match &o.coming {
        None => "Анонса в каталоге нет, дата неизвестна.".into(),
        Some(n) if n.part.title.release_status == "ongoing" => {
            format!("Новая часть выходит сейчас: {}.", part(n.part))
        }
        Some(n) => format!(
            "Анонсирована новая часть: «{}». {}",
            n.part.title.name,
            premiere(n.premiere)
        ),
    };
    all.push((format!("«{name}»: будет ли продолжение?"), more));
    all
}

/// Вопросы и ответы о похожем на `name`.
pub(super) fn like(
    media: MediaType,
    name: &str,
    first: &[&ShelfTitle],
    genres: &[&str],
) -> Vec<(String, String)> {
    let question = if media.is_anime() {
        format!("Что посмотреть, если понравилось «{name}»?")
    } else {
        format!("Что почитать, если понравилось «{name}»?")
    };
    let mut all = vec![(
        question,
        format!(
            "Начните с этих, они похожи больше всего: {}.",
            following(first)
        ),
    )];
    if !genres.is_empty() {
        all.push((
            format!("«{name}» и похожие: что у них общего?"),
            format!("Чаще всего совпадают жанры: {}.", genres.join(", ")),
        ));
    }
    all
}
