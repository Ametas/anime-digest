//! До какой главы дошло аниме: разбор заметок MangaUpdates вида «Vol 7, Chap 60 (S1) / Vol 9, Chap 80 (S2)» и сопоставление меток с тайтлами каталога.
//!
//! Метки пишут люди, а тайтлы называются как угодно («…√A», «Part 2», «The Final Season»), поэтому правило осторожное: нет уверенности, чей это
//! сезон, — ничего не говорим. Проверено 25.12.2026 на 36 популярных франшизах (`docs/manga/anime-link.md`).

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};

use super::arcs::Arcs;

/// Аниме по этой манге: полноценный сериал, который уже начался. Порядок в срезе — по дате выхода.
#[derive(Debug, Clone)]
pub struct Season {
    pub id: i64,
    /// Оригинальное название латиницей: по нему видны номер сезона и часть.
    pub name: String,
    pub aired_on: Option<NaiveDate>,
}

/// Место в манге.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Place {
    pub volume: Option<i32>,
    pub chapter: Option<f64>,
    /// Сезон манхвы и глава в нём, если главы считают внутри сезона; `chapter` тогда — номер в общем счёте.
    pub own: Option<(u32, f64)>,
    /// Остановились посреди главы: дальше читать с неё же.
    pub inside: bool,
    /// Аниме здесь расходится с мангой: сократили, переставили или придумали своё.
    pub differs: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Covered {
    pub from: Option<Place>,
    pub to: Place,
}

/// Метка сезона в заметке источника.
#[derive(Debug, Clone, PartialEq)]
enum Label {
    Season(u32, Option<u32>),
    Year(i32),
    Final,
}

struct Segment {
    place: Place,
    labels: Vec<Label>,
}

/// Слова, которыми источник отмечает расхождение аниме с мангой. Пропуск отдельных глав расхождением не считаем.
const DIFFERS: [&str; 7] = [
    "differ",
    "abridg",
    "original",
    "not canon",
    "out of order",
    "condens",
    "alter",
];

/// Число в начале строки и остаток.
fn leading<T: std::str::FromStr>(text: &str, dots: bool) -> Option<(T, &str)> {
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || dots && c == '.'))
        .unwrap_or(text.len());
    let (number, rest) = text.split_at(end);
    Some((number.trim_end_matches('.').parse().ok()?, rest))
}

/// «vol 7», «Chap. 60»: число после слова.
fn after<'a, T: std::str::FromStr>(text: &'a str, word: &str, dots: bool) -> Option<(T, &'a str)> {
    let rest = text.strip_prefix(word)?;
    leading(rest.trim_start_matches(['.', ' ']), dots)
}

/// `S3P2`, `S1`.
fn season_label(token: &str) -> Option<Label> {
    let (season, rest) = leading(token.strip_prefix('s')?, false)?;
    if rest.is_empty() {
        return Some(Label::Season(season, None));
    }
    let (part, rest) = leading(rest.strip_prefix('p')?, false)?;
    rest.is_empty().then_some(Label::Season(season, Some(part)))
}

fn labels(text: &str) -> Vec<Label> {
    text.split(['/', '+', '&', ','])
        .filter_map(|t| {
            let t = t.trim();
            season_label(t)
                .or_else(|| t.starts_with("final").then_some(Label::Final))
                .or_else(|| {
                    let year = t.parse().ok().filter(|y| (1950..2100).contains(y))?;
                    Some(Label::Year(year))
                })
        })
        .collect()
}

/// Кусок заметки. У манхвы нумерация бывает своя в каждом сезоне («S2, Chap 110»): такое место переводит в общий счёт список её сезонов `arcs`,
/// а без него сравнить не с чем, и ответ — `None`.
fn segment(text: &str, arcs: &Arcs) -> Option<Segment> {
    let text = text.trim().to_lowercase();
    let mut rest = text.as_str();
    let own = rest
        .strip_prefix('s')
        .and_then(|t| leading::<u32>(t, false))
        .and_then(|(n, tail)| Some((n, tail.strip_prefix(',')?.trim_start())));
    if let Some((_, tail)) = own {
        rest = tail;
    }
    let mut volume = None;
    if let Some((n, tail)) = after(rest, "vol", false) {
        volume = Some(n);
        // «Vol 7-8»: интервал томов, важен первый
        rest = tail
            .strip_prefix('-')
            .and_then(|t| leading::<i32>(t, false))
            .map_or(tail, |(_, t)| t);
    }
    rest = rest.trim_start_matches([',', ' ']);
    let mut chapter = None;
    if let Some((n, tail)) = after(rest, "chap", true) {
        chapter = Some(n);
        rest = tail;
    }
    if volume.is_none() && chapter.is_none() {
        return None;
    }
    let mut in_season = None;
    if let (Some((season, _)), Some(n)) = (own, chapter) {
        let spot = arcs.spot(season, n)?;
        (chapter, in_season) = (Some(spot.chapter), spot.own);
    }
    let inner = rest
        .split_once('(')
        .map_or("", |(_, r)| r.split(')').next().unwrap_or(""));
    Some(Segment {
        place: Place {
            volume,
            chapter,
            own: in_season,
            inside: rest.trim_start().starts_with("page"),
            differs: DIFFERS.iter().any(|w| rest.contains(w)),
        },
        labels: labels(inner),
    })
}

/// `None` — в заметке есть место, которое не разобрать: тогда не верим и остальным.
fn segments(text: &str, arcs: &Arcs) -> Option<Vec<Segment>> {
    if text.trim().is_empty() {
        return Some(Vec::new());
    }
    text.split(" / ").map(|t| segment(t, arcs)).collect()
}

/// Номер сезона и части тайтла.
struct Numbered {
    season: u32,
    part: Option<u32>,
    /// Номер назван в самом названии, а не выведен из порядка выхода.
    explicit: bool,
}

/// Номер сезона из названия: «2nd Season», «Season 2», «II», «… 3» в конце.
fn named_season(words: &[&str]) -> Option<u32> {
    let ordinal = |w: &str| {
        ["st", "nd", "rd", "th"]
            .iter()
            .find_map(|e| w.strip_suffix(e)?.parse().ok())
    };
    let pair = words.windows(2).find_map(|w| match w {
        [n, "season"] => ordinal(n),
        ["season", n] => n.parse().ok(),
        _ => None,
    });
    pair.or_else(|| {
        words.iter().skip(1).find_map(|w| match *w {
            "ii" => Some(2),
            "iii" => Some(3),
            "iv" => Some(4),
            _ => None,
        })
    })
    .or_else(|| {
        words
            .iter()
            .skip(1)
            .last()
            .filter(|w| w.len() == 1)?
            .parse()
            .ok()
    })
}

/// Номер в названии важнее порядка выхода; часть («Part 2») остаётся в своём сезоне.
fn number(seasons: &[Season]) -> Vec<Numbered> {
    let mut last = 0;
    seasons
        .iter()
        .map(|s| {
            let name = s.name.to_lowercase();
            let mut words: Vec<&str> = name.split([' ', ':']).filter(|w| !w.is_empty()).collect();
            let part: Option<u32> = match words.as_slice() {
                [.., "part" | "cour", n] => n.parse().ok(),
                _ => None,
            };
            if part.is_some() {
                words.truncate(words.len() - 2);
            }
            let named = named_season(&words);
            let continues = part.is_some_and(|p| p > 1) && last > 0;
            let season = named.unwrap_or(if continues { last } else { last + 1 });
            last = season;
            Numbered {
                season,
                part,
                explicit: named.is_some(),
            }
        })
        .collect()
}

/// Сведения для сопоставления: тайтл, его номер и можно ли этому номеру верить.
struct Candidate<'a> {
    season: &'a Season,
    number: Numbered,
    /// Метке с номером сезона можно верить.
    reliable: bool,
    /// Сезон в каталоге разделён на части; первая и последняя ли это.
    split: bool,
    first: bool,
    last: bool,
    /// Единственный тайтл со словом «final».
    is_final: bool,
}

impl Candidate<'_> {
    /// Метка всего сезона относится к началу его первой части и к концу последней.
    fn fits(&self, label: &Label, start: bool) -> bool {
        match label {
            Label::Season(n, _) if *n != self.number.season || !self.reliable => false,
            Label::Season(_, Some(part)) => self.split && *part == self.number.part.unwrap_or(1),
            Label::Season(_, None) => !self.split || if start { self.first } else { self.last },
            Label::Year(y) => self.season.aired_on.is_some_and(|d| d.year() == *y),
            Label::Final => self.is_final,
        }
    }

    fn place(&self, list: &[Segment], start: bool) -> Option<Place> {
        list.iter()
            .find(|s| s.labels.iter().any(|l| self.fits(l, start)))
            .map(|s| s.place.clone())
    }
}

fn is_final(s: &Season) -> bool {
    s.name.to_lowercase().contains("final")
}

/// `total` — сколько сезонов знает источник. Номер, угаданный по порядку выхода, верен, только если сезонов столько же и у нас; первому сезону
/// довольно того, что у нас их не меньше (более раннего просто нет).
fn candidates(seasons: &[Season], total: u32) -> Vec<Candidate<'_>> {
    let numbers = number(seasons);
    let ours = numbers.iter().map(|n| n.season).max().unwrap_or(0);
    let named = numbers.iter().any(|n| n.explicit);
    let finals = seasons.iter().filter(|s| is_final(s)).count();
    let part = |n: &Numbered| n.part.unwrap_or(1);
    let marks: Vec<(bool, bool, bool, bool)> = numbers
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let same = || {
                numbers
                    .iter()
                    .enumerate()
                    .filter(move |(j, m)| *j != i && m.season == n.season)
            };
            // тот же сезон есть у другого тайтла (ремейк): верим только названному прямо
            let twin = same().any(|(_, m)| part(m) == part(n) && (m.explicit || !n.explicit));
            let counted = if n.season == 1 {
                ours >= total || named
            } else {
                ours == total
            };
            (
                !twin && (n.explicit || counted),
                n.part.is_some() || same().any(|(_, m)| m.part.is_some()),
                same().all(|(_, m)| part(m) >= part(n)) && part(n) == 1,
                same().all(|(_, m)| part(m) <= part(n)),
            )
        })
        .collect();
    seasons
        .iter()
        .zip(numbers)
        .zip(marks)
        .map(
            |((season, number), (reliable, split, first, last))| Candidate {
                season,
                number,
                reliable,
                split,
                first,
                last,
                is_final: finals == 1 && is_final(season),
            },
        )
        .collect()
}

/// Что рассказал каждый сезон; `arcs` — сезоны самой манхвы. Тайтлов, про которые источник молчит или метка спорная, в ответе нет.
pub fn covered(seasons: &[Season], start: &str, end: &str, arcs: &Arcs) -> HashMap<i64, Covered> {
    let (Some(ends), Some(starts)) = (segments(end, arcs), segments(start, arcs)) else {
        return HashMap::new();
    };
    // заметка без меток относится к единственному сериалу
    if let ([only], [one]) = (seasons, ends.as_slice())
        && one.labels.is_empty()
    {
        let from = starts.first().map(|s| s.place.clone());
        let to = one.place.clone();
        return HashMap::from([(only.id, Covered { from, to })]);
    }
    let labelled = ends
        .iter()
        .flat_map(|s| &s.labels)
        .filter_map(|l| match l {
            Label::Season(n, _) => Some(*n),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let has_final = ends.iter().any(|s| s.labels.contains(&Label::Final));
    let mut found: Vec<(u32, u32, i64, Covered)> =
        candidates(seasons, labelled + u32::from(has_final))
            .iter()
            .filter_map(|c| {
                let to = c.place(&ends, false)?;
                let from = c.place(&starts, true);
                Some((
                    c.number.season,
                    c.number.part.unwrap_or(1),
                    c.season.id,
                    Covered { from, to },
                ))
            })
            .collect();
    // сезоны идут по манге вперёд; место раньше предыдущего сезона — ошибка в заметке или в сопоставлении
    let reached: Vec<((u32, u32), f64)> = found
        .iter()
        .filter_map(|(s, p, _, c)| Some(((*s, *p), c.to.chapter?)))
        .collect();
    found.retain(|(s, p, _, c)| {
        let before = reached.iter().filter(|(key, _)| *key < (*s, *p));
        c.to.chapter
            .is_none_or(|at| before.into_iter().all(|(_, earlier)| *earlier <= at))
    });
    found.into_iter().map(|(.., id, c)| (id, c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Сезоны в порядке выхода и глава, на которой источник остановил каждый; `None` — не говорим ничего. Заметки настоящие.
    #[track_caller]
    fn check(end: &str, seasons: &[(&str, i32, Option<f64>)]) {
        let list: Vec<Season> = seasons
            .iter()
            .zip(1..)
            .map(|((name, year, _), id)| Season {
                id,
                name: (*name).into(),
                aired_on: NaiveDate::from_ymd_opt(*year, 4, 1),
            })
            .collect();
        let got = covered(&list, "", end, &Arcs::default());
        for ((name, _, want), id) in seasons.iter().zip(1..) {
            assert_eq!(got.get(&id).and_then(|c| c.to.chapter), *want, "{name}");
        }
    }

    #[test]
    fn a_single_series_takes_an_unlabelled_note() {
        check("Vol 4, Chap 26", &[("Sakamoto desu ga?", 2016, Some(26.0))]);
        check(
            "Vol 10, Chap 54 (S1)",
            &[("Strike the Blood", 2013, Some(54.0))],
        );
        check("", &[("Cowboy Bebop", 1998, None)]);
    }

    #[test]
    fn seasons_are_found_by_name_and_by_order() {
        check(
            "Vol 7, Chap 60 (S1) / Vol 9, Chap 80 (S2)",
            &[
                ("Sousou no Frieren", 2023, Some(60.0)),
                ("Sousou no Frieren 2nd Season", 2026, Some(80.0)),
            ],
        );
        check(
            "Vol 11, Chap 94 (S1) / Vol 17, Chap 149 (S2)",
            &[
                ("Blue Lock", 2022, Some(94.0)),
                ("Blue Lock vs. U-20 Japan", 2024, Some(149.0)),
            ],
        );
        check(
            "Vol 35, Chap 298  (S1+OVA ) / Vol 49, Chap 419 (S2) / Vol 63, Chap 545 (Final Season)",
            &[
                ("Fairy Tail", 2009, Some(298.0)),
                ("Fairy Tail (2014)", 2014, Some(419.0)),
                ("Fairy Tail: Final Series", 2018, Some(545.0)),
            ],
        );
    }

    #[test]
    fn a_season_in_two_parts_ends_with_the_second() {
        check(
            "Vol 7, Chap 38 (S1P2) / Vol 9, Chap 59 (S2)",
            &[
                ("Spy x Family", 2022, None),
                ("Spy x Family Part 2", 2022, Some(38.0)),
                ("Spy x Family Season 2", 2023, Some(59.0)),
            ],
        );
        check(
            "Vol 22, Chap 90 (S3) / Vol 34, Chap 139 (S4P3)",
            &[
                ("Shingeki no Kyojin Season 3", 2018, None),
                ("Shingeki no Kyojin Season 3 Part 2", 2019, Some(90.0)),
                ("Shingeki no Kyojin: The Final Season", 2020, None),
                ("Shingeki no Kyojin: The Final Season Part 2", 2022, None),
            ],
        );
    }

    #[test]
    fn a_remake_does_not_borrow_the_chapters_of_the_old_series() {
        let end = "Vol 7, Chap 38 (2001) / Vol 6, Chap 35 (S1) / Vol 17, Chap 97 (S2 + Prelude Movie) / Vol 23, Chap 136 (S3)";
        check(
            end,
            &[
                ("Fruits Basket", 2001, Some(38.0)),
                ("Fruits Basket 1st Season", 2019, Some(35.0)),
                ("Fruits Basket 2nd Season", 2020, Some(97.0)),
                ("Fruits Basket: The Final", 2021, Some(136.0)),
            ],
        );
    }

    #[test]
    fn doubtful_notes_say_nothing() {
        // у источника на сезон меньше, чем у нас: угаданным номерам не верим
        check(
            "Vol 5, Chap 27 (S1) / Vol 10, Chap 55 (S2)",
            &[
                ("A", 2017, Some(27.0)),
                ("A××", 2019, None),
                ("A: Sequel", 2021, None),
            ],
        );
        // первого сезона в каталоге нет: второй за него не сойдёт
        check(
            "Vol 5, Chap 27 (S1) / Vol 10, Chap 55 (S2)",
            &[("A××", 2019, None)],
        );
        // своя нумерация глав в каждом сезоне манхвы, а сколько их в сезонах, неизвестно
        check(
            "S1, Chap 78 (S1) / S2, Chap 110 (S2)",
            &[("Kami no Tou", 2020, None)],
        );
        // главы идут назад
        check(
            "Vol 9, Chap 80 (S1) / Vol 3, Chap 20 (S2)",
            &[("A", 2017, Some(80.0)), ("A 2nd Season", 2019, None)],
        );
        check("Vol 4, Chap 10 / Vol 5, Chap 20", &[("A", 2017, None)]);
    }

    /// «Башня Бога»: главы считают внутри сезона. Второй сезон аниме вышел двумя тайтлами, чей из них конец, заметка не говорит.
    #[test]
    fn chapters_counted_within_a_season_are_put_on_the_common_scale() {
        let arcs =
            Arcs::read("S1: 78 Chapters + Prologue\nS2: 337 Chapters + Prologue\nS3: 235 Chapters");
        let list: Vec<Season> = [
            "Kami no Tou",
            "Kami no Tou: Ouji no Kikan",
            "Kami no Tou: Koubou-sen",
        ]
        .into_iter()
        .zip([(1, 2020), (2, 2024), (3, 2024)])
        .map(|(name, (id, year))| Season {
            id,
            name: name.into(),
            aired_on: NaiveDate::from_ymd_opt(year, 4, 1),
        })
        .collect();
        let start = "S1, Chap 0 (S1) / S2, Chap 1 (S2)";
        let end = "S1, Chap 78 (S1) Anime different throughout / S2, Chap 110 (S2)";
        let got = covered(&list, start, end, &arcs);
        assert_eq!(got.len(), 1);
        let first = &got[&1];
        assert_eq!(
            (first.to.chapter, first.to.own),
            (Some(79.0), Some((1, 78.0)))
        );
        assert_eq!(first.from.as_ref().unwrap().own, Some((1, 0.0)));
        assert!(first.to.differs);
        let two = covered(&list[..2], start, end, &arcs);
        assert_eq!(two[&2].to.chapter, Some(190.0));
    }

    #[test]
    fn a_note_keeps_the_volume_the_start_and_the_differences() {
        let one = [Season {
            id: 1,
            name: "A".into(),
            aired_on: None,
        }];
        let of = |start: &str, end: &str| {
            covered(&one, start, end, &Arcs::default())
                .remove(&1)
                .unwrap()
        };
        let got = of("Vol 1, Chap 1", "Vol 5, Chap 56 Page 8 (Including OVAs)");
        assert_eq!(got.from.unwrap().chapter, Some(1.0));
        assert_eq!(
            (got.to.volume, got.to.inside, got.to.differs),
            (Some(5), true, false)
        );
        assert!(
            of(
                "",
                "Vol 6, Chap 35 - condenses and alters the events of Vol 6 to 8"
            )
            .to
            .differs
        );
        let volume = of("Vol 1", "Vol 9");
        assert_eq!((volume.to.volume, volume.to.chapter), (Some(9), None));
    }
}
