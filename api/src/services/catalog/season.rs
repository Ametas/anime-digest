//! Аниме-сезоны: зима, весна, лето, осень. Одно правило на страницы сезонов, ссылки и карточку тайтла.

use chrono::{Datelike, Duration, NaiveDate};
use serde::Serialize;
use utoipa::ToSchema;

/// Премьеры последних дней квартала относятся уже к следующему сезону: зимний сезон начинается в двадцатых числах декабря, а не первого января.
const LEAD_DAYS: i64 = 10;

/// (слово в адресе, название, родительный падеж)
const PARTS: [(&str, &str, &str); 4] = [
    ("winter", "Зима", "зимы"),
    ("spring", "Весна", "весны"),
    ("summer", "Лето", "лета"),
    ("fall", "Осень", "осени"),
];

/// Порядок — по времени.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Season {
    year: i32,
    /// 0 — зима.
    part: u32,
}

/// Сезон премьеры в карточке: слово адреса `/anime/season/{slug}` и название.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct TitleSeason {
    pub slug: String,
    pub name: String,
}

impl Season {
    /// Сезон премьеры. Первое января источники ставят, когда знают только год: сезона у такой даты нет.
    pub fn of(day: NaiveDate) -> Option<Self> {
        (day.ordinal() != 1).then(|| Self::at(day))
    }

    /// Какой сезон идёт в этот день.
    pub fn at(day: NaiveDate) -> Self {
        let d = day + Duration::days(LEAD_DAYS);
        Self {
            year: d.year(),
            part: d.month0() / 3,
        }
    }

    /// Сезон, на который приходится календарный месяц: январь, февраль и март — зима.
    pub fn of_month(day: NaiveDate) -> Self {
        Self {
            year: day.year(),
            part: day.month0() / 3,
        }
    }

    pub fn parse(slug: &str) -> Option<Self> {
        let (word, year) = slug.split_once('-')?;
        let part = PARTS.iter().position(|p| p.0 == word)?;
        let season = Self {
            year: year.parse().ok().filter(|y| (1900..2200).contains(y))?,
            part: part as u32,
        };
        // «winter-02027» и «winter-+2027» — не адреса
        (season.slug() == slug).then_some(season)
    }

    /// Дни премьер сезона: с первого включительно по второй не включая.
    pub fn days(self) -> (NaiveDate, NaiveDate) {
        let next = if self.part == 3 {
            Self {
                year: self.year + 1,
                part: 0,
            }
        } else {
            Self {
                part: self.part + 1,
                ..self
            }
        };
        (self.first_day(), next.first_day())
    }

    fn first_day(self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.year, self.part * 3 + 1, 1).expect("quarter start")
            - Duration::days(LEAD_DAYS)
    }

    pub fn slug(self) -> String {
        format!("{}-{}", PARTS[self.part as usize].0, self.year)
    }

    /// «Зима 2027».
    pub fn name(self) -> String {
        format!("{} {}", PARTS[self.part as usize].1, self.year)
    }

    /// «Winter 2027».
    pub fn english_name(self) -> String {
        let word = PARTS[self.part as usize].0;
        format!("{}{} {}", word[..1].to_uppercase(), &word[1..], self.year)
    }

    /// «зимы 2027».
    pub fn name_of(self) -> String {
        format!("{} {}", PARTS[self.part as usize].2, self.year)
    }
}

impl TitleSeason {
    /// «Spring 2027»: так называем сезон всем, у кого язык не русский. Слова те же, что в адресе.
    pub fn in_english(&mut self) {
        if let Some(s) = Season::parse(&self.slug) {
            self.name = s.english_name();
        }
    }
}

impl From<Season> for TitleSeason {
    fn from(s: Season) -> Self {
        Self {
            slug: s.slug(),
            name: s.name(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn a_premiere_at_the_end_of_a_quarter_belongs_to_the_next_season() {
        let name = |d| Season::of(d).unwrap().name();
        assert_eq!(name(day(2026, 12, 21)), "Осень 2026");
        assert_eq!(name(day(2026, 12, 22)), "Зима 2027");
        assert_eq!(name(day(2027, 3, 30)), "Весна 2027");
        assert_eq!(name(day(2027, 7, 5)), "Лето 2027");
        assert_eq!(Season::of(day(2027, 1, 1)), None, "известен только год");
    }

    #[test]
    fn the_season_has_an_english_name() {
        let mut s = TitleSeason::from(Season::parse("fall-2026").unwrap());
        assert_eq!(s.name, "Осень 2026");
        s.in_english();
        assert_eq!(s.name, "Fall 2026");
    }

    #[test]
    fn the_address_gives_back_the_same_season_and_its_days() {
        for word in ["winter-2027", "spring-2027", "summer-2027", "fall-2026"] {
            let s = Season::parse(word).unwrap();
            assert_eq!(s.slug(), word);
            let (from, to) = s.days();
            assert_eq!(Season::at(from), s);
            assert_eq!(Season::at(to - Duration::days(1)), s);
            assert!(Season::at(to) > s);
        }
        for bad in [
            "",
            "winter",
            "winter-",
            "autumn-2026",
            "winter-02027",
            "winter-99999",
        ] {
            assert_eq!(Season::parse(bad), None, "{bad}");
        }
    }
}
