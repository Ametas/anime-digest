//! Номера сезонов и частей внутри франшизы по названиям: общее правило для «до какой главы дошло аниме» ([`super::adaptation`])
//! и команд дневника (`docs/voice-commands.md`). Догадку по порядку выхода отличает от названного номера [`Numbered::explicit`],
//! верить ли ей, решает вызывающий.

/// Номер сезона и части тайтла.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Numbered {
    pub season: u32,
    pub part: Option<u32>,
    /// Номер назван в самом названии, а не выведен из порядка выхода.
    pub explicit: bool,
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

/// Номера тайтлов одной сериальной линии. На входе оригинальные названия латиницей по дате выхода: номер в названии важнее порядка,
/// а часть («Part 2») остаётся в своём сезоне.
pub fn number<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<Numbered> {
    let mut last = 0;
    names
        .into_iter()
        .map(|name| {
            let name = name.to_lowercase();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Название и ожидаемые сезон, часть, «номер назван прямо».
    #[track_caller]
    fn check(line: &[(&str, u32, Option<u32>, bool)]) {
        let got = number(line.iter().map(|(name, ..)| *name));
        for ((name, season, part, explicit), got) in line.iter().zip(got) {
            let want = Numbered {
                season: *season,
                part: *part,
                explicit: *explicit,
            };
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn a_number_in_the_name_beats_the_order() {
        check(&[
            ("Jujutsu Kaisen", 1, None, false),
            ("Jujutsu Kaisen 2nd Season", 2, None, true),
        ]);
        check(&[
            ("Overlord II", 2, None, true),
            ("Overlord IV", 4, None, true),
        ]);
        check(&[
            ("Mob Psycho 100", 1, None, false),
            ("Mob Psycho 100 III", 3, None, true),
        ]);
        check(&[
            ("Kaguya-sama 3", 3, None, true),
            ("Kaguya-sama: Final", 4, None, false),
        ]);
    }

    #[test]
    fn a_part_stays_in_its_season() {
        check(&[
            ("Spy x Family", 1, None, false),
            ("Spy x Family Part 2", 1, Some(2), false),
            ("Spy x Family Season 2", 2, None, true),
            ("Spy x Family Season 2 Part 2", 2, Some(2), true),
            ("Spy x Family Cour 2", 2, Some(2), false),
        ]);
    }
}
