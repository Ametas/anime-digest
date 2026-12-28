//! Период выхода в подборке каталога: месяцы `2020-01..2022-12`.

use chrono::{Datelike, Months, NaiveDate};

use super::super::season::Season;

/// Дни с `from` включительно по `to` не включая.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl From<Season> for Span {
    fn from(s: Season) -> Self {
        let (from, to) = s.days();
        Self { from, to }
    }
}

fn month(raw: &str) -> Option<NaiveDate> {
    let day = NaiveDate::parse_from_str(&format!("{raw}-01"), "%Y-%m-%d").ok()?;
    // «2020-1» и «+2020-01» — тоже даты для chrono, но не наша запись
    (raw.len() == 7 && (1900..2200).contains(&day.year())).then_some(day)
}

impl Span {
    /// Период из двух месяцев, оба включительно. Целые кварталы — это сезоны, и границы у них сезонные (зима — с двадцатых чисел декабря): так
    /// январь—март совпадает со страницей зимы, а зима с весной не теряют её декабрьских премьер. Целые годы и прочие месяцы — по календарю.
    pub fn parse(raw: &str) -> Option<Self> {
        let (first, last) = raw.split_once("..")?;
        let (first, last) = (month(first)?, month(last)?);
        if first > last {
            return None;
        }
        let years = first.month() == 1 && last.month() == 12;
        if !years && first.month0() % 3 == 0 && last.month0() % 3 == 2 {
            let (from, _) = Season::of_month(first).days();
            let (_, to) = Season::of_month(last).days();
            return Some(Self { from, to });
        }
        Some(Self {
            from: first,
            to: last + Months::new(1),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(raw: &str) -> (String, String) {
        let s = Span::parse(raw).unwrap();
        (s.from.to_string(), s.to.to_string())
    }

    #[test]
    fn whole_quarters_are_seasons_and_years_and_months_follow_the_calendar() {
        let same = |raw, from: &str, to: &str| assert_eq!(span(raw), (from.into(), to.into()));
        same("2027-01..2027-03", "2026-12-22", "2027-03-22");
        same("2027-01..2027-06", "2026-12-22", "2027-06-21");
        same("2020-01..2020-12", "2020-01-01", "2021-01-01");
        same("2020-01..2022-12", "2020-01-01", "2023-01-01");
        same("2020-02..2020-02", "2020-02-01", "2020-03-01");
        same("2019-11..2020-02", "2019-11-01", "2020-03-01");
        assert_eq!(
            Span::parse("2027-01..2027-03"),
            Season::parse("winter-2027").map(Span::from)
        );
    }

    #[test]
    fn anything_else_is_not_a_period() {
        for raw in [
            "",
            "2020-01",
            "2020-1..2020-2",
            "2020-05..2020-04",
            "2020-13..2021-01",
            "0001-01..9999-12",
            "2020-01..2020-02..2020-03",
        ] {
            assert_eq!(Span::parse(raw), None, "{raw}");
        }
    }
}
