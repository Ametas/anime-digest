//! Насколько сказанное название похоже на название из каталога. Общий поиск только находит кандидатов, а выбрать тайтл или спросить решает
//! этот уровень (`docs/voice-commands.md`, «Поиск тайтла и сезона»).

use crate::{Lang, numbers::Form};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Опечатка или ошибка распознавания: всегда спрашиваем.
    Similar,
    /// Слова фразы идут подряд внутри названия.
    Partial,
    /// Все слова фразы — все слова названия.
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Match {
    pub level: Level,
    /// Полное совпадение вместе с номером сезона и части, если они есть в названии.
    pub exact: bool,
}

/// Русские окончания, которыми могут отличаться две формы одного слова.
const ENDINGS: &str = "а я у ю ы и е о ь й ая яя ую юю ой ей ый ий ого его ому ему ым им ых их ыми ими ое ее ом ем ам ям ами ями ах ях ов ев";
/// Столько первых букв у форм одного слова общие.
const STEM: usize = 3;
/// Короче — слишком частый кусок, чтобы выбирать по нему тайтл.
const MIN_LETTERS: usize = 4;
const SIMILAR: f64 = 0.75;

/// Слова названия: без знаков, регистра и различия `ё/е`. Апостроф слово не делит: «Journey's» и «journeys» — одно.
pub fn words(text: &str) -> Vec<String> {
    let text = text
        .to_lowercase()
        .replace('ё', "е")
        .replace(['\'', '’'], "");
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

fn is_ending(rest: &str) -> bool {
    rest.is_empty() || ENDINGS.split(' ').any(|e| e == rest)
}

/// Слова совпадают или это формы одного русского слова. Беглые гласные («клинок — клинка») намеренно не покрыты: такие слова уходят в вопрос.
fn same(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let russian = |w: &str| w.chars().all(|c| matches!(c, 'а'..='я'));
    if !russian(a) || !russian(b) {
        return false;
    }
    let common = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    // русская буква занимает два байта
    (STEM..=common).any(|n| is_ending(&a[n * 2..]) && is_ending(&b[n * 2..]))
}

fn equal(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
}

fn is_number(word: &str) -> bool {
    [Lang::Ru, Lang::En]
        .into_iter()
        .any(|lang| Form::of(word, lang).is_some())
}

/// Сколько последних слов названия — номер сезона или части, год или «ТВ». Номер без слова «сезон» — только римский или одна цифра, как и в
/// нумерации каталога: «Моб Психо 100» остаётся целым.
fn suffix(words: &[String]) -> usize {
    const UNITS: [&str; 6] = ["season", "сезон", "part", "часть", "cour", "курс"];
    let unit = |w: &String| UNITS.contains(&w.as_str());
    match words {
        [_, .., a, b] if unit(a) && is_number(b) || unit(b) && is_number(a) => 2,
        [_, .., last] => {
            let digits = last.bytes().all(|b| b.is_ascii_digit());
            let year =
                digits && last.len() == 4 && (last.starts_with("19") || last.starts_with("20"));
            let number = digits && last.len() == 1;
            let roman = ["ii", "iii", "iv", "v", "vi"].contains(&last.as_str());
            usize::from(year || number || roman || last == "tv" || last == "тв")
        }
        _ => 0,
    }
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = i;
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let replaced = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = replaced.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// Сходство от 0 до 1. Слишком разную длину не считаем: порога она всё равно не пройдёт.
fn similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let longest = a.len().max(b.len()).max(1) as f64;
    if a.len().abs_diff(b.len()) as f64 > longest * (1.0 - SIMILAR) {
        return 0.0;
    }
    1.0 - levenshtein(&a, &b) as f64 / longest
}

fn is_similar(phrase: &[String], name: &[String]) -> bool {
    let (said, glued) = (phrase.join(" "), phrase.concat());
    (0..name.len()).any(|from| {
        (from + 1..=name.len()).any(|to| {
            let part = &name[from..to];
            part.concat() == glued
                || part.len().abs_diff(phrase.len()) <= 1
                    && similarity(&said, &part.join(" ")) >= SIMILAR
        })
    })
}

/// Сравнить сказанное с одним названием; `None` — не похоже.
pub fn compare(phrase: &str, name: &str) -> Option<Match> {
    let (phrase, name) = (words(phrase), words(name));
    if phrase.is_empty() || name.is_empty() {
        return None;
    }
    let found = |level, exact| Some(Match { level, exact });
    if equal(&phrase, &name) {
        return found(Level::Full, true);
    }
    // «Атака титанов 3. Часть 2» без части, потом и без сезона
    let mut rest = name.as_slice();
    while let n @ 1.. = suffix(rest) {
        rest = &rest[..rest.len() - n];
        if equal(&phrase, rest) {
            return found(Level::Full, false);
        }
    }
    let letters: usize = phrase.iter().map(|w| w.chars().count()).sum();
    if letters < MIN_LETTERS {
        return None;
    }
    if name.windows(phrase.len()).any(|part| equal(&phrase, part)) {
        return found(Level::Partial, false);
    }
    is_similar(&phrase, &name)
        .then(|| found(Level::Similar, false))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Таблица сходства из документа.
    #[test]
    fn levels_of_the_table() {
        for (said, name, want) in [
            (
                "фрирен",
                "Провожающая в последний путь Фрирен",
                Some(Level::Partial),
            ),
            (
                "фририн",
                "Провожающая в последний путь Фрирен",
                Some(Level::Similar),
            ),
            ("магическую битву", "Магическая битва", Some(Level::Full)),
            ("ковбоя бибопа", "Ковбой Бибоп", Some(Level::Full)),
            ("атаку титана", "Атака титанов", Some(Level::Full)),
            ("стального алхимика", "Стальной алхимик", Some(Level::Full)),
            ("моба психо 100", "Моб Психо 100", Some(Level::Full)),
            (
                "клинок",
                "Клинок, рассекающий демонов",
                Some(Level::Partial),
            ),
            (
                "клинка рассекающего демонов",
                "Клинок, рассекающий демонов",
                Some(Level::Similar),
            ),
            ("ванпис", "Ван-Пис", Some(Level::Similar)),
            ("ван-пис", "Ван-Пис", Some(Level::Full)),
            ("наруто", "Боруто", None),
            ("ты", "Ты и я", None),
            (
                "journeys end",
                "Frieren: Beyond Journey's End",
                Some(Level::Partial),
            ),
        ] {
            assert_eq!(
                compare(said, name).map(|m| m.level),
                want,
                "{said} — {name}"
            );
        }
    }

    #[test]
    fn the_season_of_a_name_is_set_aside() {
        for name in [
            "Магическая битва 2",
            "Магическая битва. Второй сезон",
            "Магическая битва 2 сезон, часть 2",
            "Магическая битва [ТВ-2]",
            "Магическая битва (2023)",
        ] {
            let full = Match {
                level: Level::Full,
                exact: false,
            };
            assert_eq!(compare("магическую битву", name), Some(full), "{name}");
        }
        let exact = |said, name| compare(said, name).is_some_and(|m| m.exact);
        assert!(exact("магическая битва 2", "Магическая битва 2"));
        assert!(!exact("моб психо", "Моб Психо 100"));
        assert_eq!(compare("86", "86").unwrap().level, Level::Full);
    }
}
