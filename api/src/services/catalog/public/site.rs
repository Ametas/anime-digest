//! Открытый сайт на одном из языков: адреса, слова и даты. Русские страницы живут в корне, английские — под `/en` (`docs/i18n-design.md`).
//! Предложения целиком пишут `facts`, `shelf_words` и соседи: у языков разный порядок слов, и собирать фразы из общих кусков нельзя.

use anime_core::text::{day_month, plural};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};

use crate::services::{catalog::language::Lang, providers::MediaType};

/// Адрес сайта (`https://host`, пустой — не задан) и язык страницы.
#[derive(Debug, Clone, Copy)]
pub struct Site<'a> {
    pub origin: &'a str,
    pub lang: Lang,
}

impl Site<'_> {
    /// Путь страницы на этом языке: `/anime` → `/en/anime`. Английская главная — `/en`, без черты на конце.
    pub fn href(self, path: &str) -> String {
        match (self.lang, path) {
            (Lang::Ru, _) => path.to_owned(),
            (Lang::En, "/") => "/en".into(),
            (Lang::En, _) => format!("/en{path}"),
        }
    }

    /// Абсолютный адрес; сайт не задан — путь.
    pub fn url(self, path: &str) -> String {
        format!("{}{}", self.origin, self.href(path))
    }

    pub fn words(self) -> &'static Labels {
        match self.lang {
            Lang::Ru => &RU,
            Lang::En => &EN,
        }
    }
}

/// Подписи страниц.
pub struct Labels {
    pub locale: &'static str,
    pub anime: &'static str,
    pub manga: &'static str,
    pub other_names: &'static str,
    pub answers: &'static str,
    pub score: &'static str,
    pub year: &'static str,
    pub episodes: &'static str,
    pub chapters: &'static str,
    pub volumes: &'static str,
    pub latest_chapter: &'static str,
    pub genres: &'static str,
    pub season: &'static str,
    pub franchise: &'static str,
    pub similar_anime: &'static str,
    pub similar_manga: &'static str,
    pub catalog_data: &'static str,
    pub released_chapters: &'static str,
    pub popular: &'static str,
    pub catalog: &'static str,
    pub anime_catalog: &'static str,
    pub manga_catalog: &'static str,
    pub week: &'static str,
    pub anime_genres: &'static str,
    pub manga_genres: &'static str,
    pub main_story: &'static str,
    pub side_stories: &'static str,
    pub seasons: &'static str,
    pub genres_and_themes: &'static str,
}

const RU: Labels = Labels {
    locale: "ru_RU",
    anime: "Аниме",
    manga: "Манга",
    other_names: "Другие названия",
    answers: "Коротко о главном",
    score: "Оценка",
    year: "Год",
    episodes: "Серий",
    chapters: "Глав",
    volumes: "Томов",
    latest_chapter: "Последняя глава на английском",
    genres: "Жанры",
    season: "Сезон",
    franchise: "Франшиза по порядку выхода",
    similar_anime: "С этим смотрят",
    similar_manga: "Нравится тем же читателям",
    catalog_data: "Данные каталога",
    released_chapters: "Вышедшие главы",
    popular: "Популярное аниме",
    catalog: "Каталог",
    anime_catalog: "Каталог аниме",
    manga_catalog: "Каталог манги",
    week: "Расписание аниме на неделю",
    anime_genres: "Аниме по жанрам",
    manga_genres: "Манга по жанрам",
    main_story: "Основная история",
    side_stories: "Спецвыпуски и побочные истории",
    seasons: "Сезоны",
    genres_and_themes: "Жанры и темы",
};

const EN: Labels = Labels {
    locale: "en_US",
    anime: "Anime",
    manga: "Manga",
    other_names: "Also known as",
    answers: "Quick answers",
    score: "Score",
    year: "Year",
    episodes: "Episodes",
    chapters: "Chapters",
    volumes: "Volumes",
    latest_chapter: "Latest chapter in English",
    genres: "Genres",
    season: "Season",
    franchise: "The franchise in release order",
    similar_anime: "People also watch",
    similar_manga: "Readers also enjoy",
    catalog_data: "Catalog data",
    released_chapters: "Released chapters",
    popular: "Popular anime",
    catalog: "Catalog",
    anime_catalog: "Anime catalog",
    manga_catalog: "Manga catalog",
    week: "Weekly anime schedule",
    anime_genres: "Anime by genre",
    manga_genres: "Manga by genre",
    main_story: "Main story",
    side_stories: "Specials and side stories",
    seasons: "Seasons",
    genres_and_themes: "Genres and themes",
};

impl Labels {
    /// Раздел: «Аниме» или «Манга».
    pub fn section(&self, media: MediaType) -> &'static str {
        if media.is_anime() {
            self.anime
        } else {
            self.manga
        }
    }

    pub fn root(&self, media: MediaType) -> &'static str {
        if media.is_anime() {
            self.anime_catalog
        } else {
            self.manga_catalog
        }
    }
}

/// Что считаем.
#[derive(Debug, Clone, Copy)]
pub enum Noun {
    Episode,
    Chapter,
    Volume,
    Season,
    Title,
    Premiere,
    Series,
    Movie,
    Part,
    Hour,
}

/// «12 серий», «12 episodes».
pub fn count(lang: Lang, n: i64, noun: Noun) -> String {
    let (ru, en) = match noun {
        Noun::Episode => (["серия", "серии", "серий"], ["episode", "episodes"]),
        Noun::Chapter => (["глава", "главы", "глав"], ["chapter", "chapters"]),
        Noun::Volume => (["том", "тома", "томов"], ["volume", "volumes"]),
        Noun::Season => (["сезон", "сезона", "сезонов"], ["season", "seasons"]),
        Noun::Title => (["тайтл", "тайтла", "тайтлов"], ["title", "titles"]),
        Noun::Premiere => (
            ["премьера", "премьеры", "премьер"],
            ["premiere", "premieres"],
        ),
        Noun::Series => (
            ["сериал", "сериала", "сериалов"],
            ["TV series", "TV series"],
        ),
        Noun::Movie => (["фильм", "фильма", "фильмов"], ["movie", "movies"]),
        Noun::Part => (["часть", "части", "частей"], ["part", "parts"]),
        Noun::Hour => (["час", "часа", "часов"], ["hour", "hours"]),
    };
    let word = match lang {
        Lang::Ru => plural(n, ru[0], ru[1], ru[2]),
        Lang::En => en[usize::from(n != 1)],
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// «31 декабря», «December 31».
pub fn day(lang: Lang, day: NaiveDate) -> String {
    match lang {
        Lang::Ru => day_month(day),
        Lang::En => format!("{} {}", MONTHS[day.month0() as usize], day.day()),
    }
}

/// День события для читателя страницы: русской — по московскому времени, английской — по UTC (общего пояса у её читателей нет).
pub fn local_day(lang: Lang, at: DateTime<Utc>) -> NaiveDate {
    match lang {
        Lang::Ru => at + Duration::hours(3),
        Lang::En => at,
    }
    .date_naive()
}

/// «31 декабря 2026»; первое января источники ставят, когда знают только год, — тогда «2026 год».
pub fn full_date(lang: Lang, date: NaiveDate) -> String {
    match (lang, date.ordinal() == 1) {
        (Lang::Ru, true) => format!("{} год", date.year()),
        (Lang::Ru, false) => format!("{} {}", day_month(date), date.year()),
        (Lang::En, true) => date.year().to_string(),
        (Lang::En, false) => format!("{}, {}", day(lang, date), date.year()),
    }
}

pub fn kind_word(lang: Lang, kind: Option<&str>) -> &'static str {
    let (ru, en) = match kind {
        Some("tv") => ("аниме-сериал", "TV anime"),
        Some("movie") => ("аниме-фильм", "anime movie"),
        Some("ova") => ("OVA", "OVA"),
        Some("ona") => ("ONA", "ONA"),
        Some("special" | "tv_special") => ("спецвыпуск", "anime special"),
        Some("music" | "pv" | "cm") => ("клип", "music video"),
        Some("manga") => ("манга", "manga"),
        Some("manhwa") => ("манхва", "manhwa"),
        Some("manhua") => ("маньхуа", "manhua"),
        Some("light_novel") => ("ранобэ", "light novel"),
        Some("novel") => ("роман", "novel"),
        Some("one_shot") => ("манга, ваншот", "one-shot manga"),
        Some("doujin") => ("додзинси", "doujinshi"),
        _ => ("аниме", "anime"),
    };
    match lang {
        Lang::Ru => ru,
        Lang::En => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_pages_live_under_their_own_prefix() {
        let site = |lang| Site {
            origin: "https://neksa.example",
            lang,
        };
        assert_eq!(site(Lang::Ru).href("/anime"), "/anime");
        assert_eq!(site(Lang::En).href("/anime"), "/en/anime");
        assert_eq!(site(Lang::Ru).url("/"), "https://neksa.example/");
        assert_eq!(site(Lang::En).url("/"), "https://neksa.example/en");
    }

    #[test]
    fn counts_and_dates_read_naturally_in_both_languages() {
        assert_eq!(count(Lang::Ru, 22, Noun::Episode), "22 серии");
        assert_eq!(count(Lang::En, 1, Noun::Episode), "1 episode");
        assert_eq!(count(Lang::En, 21, Noun::Episode), "21 episodes");
        let date = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        // первого января источник знает только год
        assert_eq!(full_date(Lang::Ru, date(2027, 1, 1)), "2027 год");
        assert_eq!(full_date(Lang::En, date(2027, 1, 1)), "2027");
        assert_eq!(full_date(Lang::Ru, date(2026, 12, 31)), "31 декабря 2026");
        assert_eq!(full_date(Lang::En, date(2026, 12, 31)), "December 31, 2026");
    }
}
