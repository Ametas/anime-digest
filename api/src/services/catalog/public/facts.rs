//! Факты тайтла предложениями и правило, какие страницы отдавать поисковикам. Поисковики и ИИ-ответы цитируют законченную фразу («вышло 8 из 12
//! серий, следующая — 31 декабря»), а не плитки с числами.

use anime_core::text::{day_month, plural};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};

use super::super::card::{TitleCard, TitleDetails};

/// Описание короче этого (в знаках) страницу не наполняет.
const ENOUGH_CHARS: usize = 200;

/// «31 декабря 2026»; первое января источники ставят, когда знают только год, — тогда «2026 год».
pub(super) fn full_date(day: NaiveDate) -> String {
    if day.ordinal() == 1 {
        format!("{} год", day.year())
    } else {
        format!("{} {}", day_month(day), day.year())
    }
}

fn episodes(n: i32) -> String {
    format!("{n} {}", plural(n.into(), "серия", "серии", "серий"))
}

/// Что с тайтлом сейчас: анонс, выходит или завершён, сколько вышло и когда продолжение. Даты — по московскому времени.
pub fn status(card: &TitleCard, now: DateTime<Utc>) -> String {
    let t = &card.title;
    match t.manga {
        Some(_) => manga_status(t),
        None => anime_status(t, now),
    }
}

fn manga_status(t: &TitleDetails) -> String {
    let state = match t.release_status.as_str() {
        "anons" => "Анонсирована, главы ещё не выходили",
        "ongoing" => "Выходит сейчас",
        "paused" => "Выход приостановлен",
        "discontinued" => "Выпуск прекращён",
        _ => "Выпуск завершён",
    };
    match t.aired_on.filter(|_| t.release_status != "anons") {
        Some(day) => format!("{state}. Начало публикации: {}.", full_date(day)),
        None => format!("{state}."),
    }
}

fn anime_status(t: &TitleDetails, now: DateTime<Utc>) -> String {
    let mut text = match t.release_status.as_str() {
        "anons" => match t.aired_on {
            Some(day) => format!("Анонсировано. Премьера: {}.", full_date(day)),
            None => "Анонсировано, дата премьеры пока неизвестна.".into(),
        },
        "ongoing" => match (t.episodes_aired, t.episodes_total) {
            (0, _) => "Выходит сейчас.".into(),
            (n, Some(all)) if all >= n => format!(
                "Выходит сейчас: {} {n} из {all} серий.",
                plural(n.into(), "вышла", "вышли", "вышло")
            ),
            (n, _) => format!(
                "Выходит сейчас: {} {}.",
                plural(n.into(), "вышла", "вышли", "вышло"),
                episodes(n)
            ),
        },
        _ => match t.aired_on {
            Some(day) => format!("Показ завершён. Премьера: {}.", full_date(day)),
            None => "Показ завершён.".into(),
        },
    };
    if let Some(at) = t
        .next_episode_at
        .filter(|at| *at > now && t.release_status == "ongoing")
    {
        let day = (at + Duration::hours(3)).date_naive();
        text.push_str(&format!(" Следующая серия: {}.", full_date(day)));
    }
    if let Some(min) = t.duration_min.filter(|m| *m > 0) {
        text.push_str(&format!(" Длительность серии: {min} мин."));
    }
    text
}

/// Чем страница полезна тому, кто пришёл из поиска.
pub struct Substance {
    /// Знаков в описании.
    pub about: usize,
    pub released: bool,
    /// Известна дата премьеры или следующей серии.
    pub dated: bool,
}

impl Substance {
    pub fn of(t: &TitleDetails) -> Self {
        Self {
            about: t.description.as_deref().map_or(0, |d| d.chars().count()),
            released: !matches!(t.release_status.as_str(), "anons" | "ongoing"),
            dated: t.aired_on.is_some() || t.next_episode_at.is_some(),
        }
    }
}

/// Отдавать ли страницу поисковикам и в карту сайта. Тысячи почти пустых страниц роняют оценку всего сайта, поэтому нужны описание или, пока тайтл
/// не вышел целиком, дата: «когда выйдет» — отдельный и частый вопрос.
pub fn worth_indexing(s: &Substance) -> bool {
    s.about >= ENOUGH_CHARS || (!s.released && s.dated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_needs_a_description_or_a_date_to_come() {
        let page = |about, released, dated| {
            worth_indexing(&Substance {
                about,
                released,
                dated,
            })
        };
        assert!(page(200, true, false));
        assert!(
            !page(199, true, true),
            "вышел давно, а сказать о нём нечего"
        );
        assert!(page(0, false, true));
        assert!(!page(0, false, false));
    }

    #[test]
    fn the_first_of_january_means_only_the_year_is_known() {
        let day = |y, m, d| full_date(NaiveDate::from_ymd_opt(y, m, d).unwrap());
        assert_eq!(day(2027, 1, 1), "2027 год");
        assert_eq!(day(2026, 12, 31), "31 декабря 2026");
    }
}
