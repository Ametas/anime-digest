//! Факты тайтла предложениями и правило, какие страницы отдавать поисковикам. Поисковики и ИИ-ответы цитируют законченную фразу («вышло 8 из 12
//! серий, следующая — 31 декабря»), а не плитки с числами.

use anime_core::text::plural;
use chrono::{DateTime, Duration, NaiveDate, Utc};

use super::{
    super::{
        card::{TitleCard, TitleDetails},
        language::Lang,
    },
    english,
    site::{self, Noun, count},
};

/// Описание короче этого (в знаках) страницу не наполняет.
const ENOUGH_CHARS: usize = 200;

fn full_date(day: NaiveDate) -> String {
    site::full_date(Lang::Ru, day)
}

/// Что с тайтлом сейчас: анонс, выходит или завершён, сколько вышло и когда продолжение. Даты русской страницы — по московскому времени.
pub fn status(card: &TitleCard, now: DateTime<Utc>, lang: Lang) -> String {
    let t = &card.title;
    match (lang, t.manga.is_some()) {
        (Lang::Ru, true) => manga_status(t),
        (Lang::Ru, false) => anime_status(t, now),
        (Lang::En, true) => english::manga_status(t),
        (Lang::En, false) => english::anime_status(t, now),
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
                count(Lang::Ru, n.into(), Noun::Episode)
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
    /// Из самых популярных своего раздела (`pages::popular_floor`): такое ищут, даже когда сказать о нём почти нечего.
    pub popular: bool,
}

impl Substance {
    /// Всё, что видно по самому тайтлу; популярность знает только каталог, вызывающий добавляет её сам.
    pub fn of(t: &TitleDetails) -> Self {
        Self {
            about: t.description.as_deref().map_or(0, |d| d.chars().count()),
            released: !matches!(t.release_status.as_str(), "anons" | "ongoing"),
            dated: t.aired_on.is_some() || t.next_episode_at.is_some(),
            popular: false,
        }
    }
}

/// Отдавать ли страницу поисковикам и в карту сайта. Тысячи почти пустых страниц роняют оценку всего сайта, поэтому нужны описание или, пока тайтл
/// не вышел целиком, дата: «когда выйдет» — отдельный и частый вопрос. Самые популярные открыты всегда (решение владельца, 01.01.2027).
pub fn worth_indexing(s: &Substance) -> bool {
    s.popular || s.about >= ENOUGH_CHARS || (!s.released && s.dated)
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
                popular: false,
            })
        };
        assert!(page(200, true, false));
        assert!(worth_indexing(&Substance {
            about: 0,
            released: true,
            dated: false,
            popular: true,
        }));
        assert!(
            !page(199, true, true),
            "вышел давно, а сказать о нём нечего"
        );
        assert!(page(0, false, true));
        assert!(!page(0, false, false));
    }
}
