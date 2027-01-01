//! Числа словами и цифрами, количественные и порядковые, до 9999.

use crate::{Lang, Number, tokens::Token};

pub const MAX: i32 = 9999;

/// Место слова в составном числе: «тысяча сто двадцать пять» идёт от старших разрядов к младшим.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rank {
    Unit,
    /// 0, 10–19 и числа цифрами: к ним ничего не прибавляется.
    Whole,
    Ten,
    Hundred,
    Thousand,
}

/// Числовое значение одного слова.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form {
    value: i32,
    ordinal: bool,
    rank: Rank,
    /// «девятка»: так называют только оценку.
    pub grade: bool,
    pub digits: bool,
}

const RU: &[(&str, i32)] = &[
    ("ноль нуль", 0),
    ("один одна одно одну одной одного", 1),
    ("два две двух", 2),
    ("три трех", 3),
    ("четыре четырех", 4),
    ("пять пяти", 5),
    ("шесть шести", 6),
    ("семь семи", 7),
    ("восемь восьми", 8),
    ("девять девяти", 9),
    ("десять десяти", 10),
    ("одиннадцать одиннадцати", 11),
    ("двенадцать двенадцати", 12),
    ("тринадцать тринадцати", 13),
    ("четырнадцать четырнадцати", 14),
    ("пятнадцать пятнадцати", 15),
    ("шестнадцать шестнадцати", 16),
    ("семнадцать семнадцати", 17),
    ("восемнадцать восемнадцати", 18),
    ("девятнадцать девятнадцати", 19),
    ("двадцать двадцати", 20),
    ("тридцать тридцати", 30),
    ("сорок сорока", 40),
    ("пятьдесят пятидесяти", 50),
    ("шестьдесят шестидесяти", 60),
    ("семьдесят семидесяти", 70),
    ("восемьдесят восьмидесяти", 80),
    ("девяносто девяноста", 90),
    ("сто ста", 100),
    ("двести двухсот", 200),
    ("триста трехсот", 300),
    ("четыреста четырехсот", 400),
    ("пятьсот пятисот", 500),
    ("шестьсот шестисот", 600),
    ("семьсот семисот", 700),
    ("восемьсот восьмисот", 800),
    ("девятьсот девятисот", 900),
    ("тысяча тысячи тысяч тысячу", 1000),
];

/// Основы порядковых: к ним приставляется окончание прилагательного.
const RU_ORDINAL: &[(&str, i32)] = &[
    ("нулев", 0),
    ("перв", 1),
    ("втор", 2),
    ("трет", 3),
    ("четверт", 4),
    ("пят", 5),
    ("шест", 6),
    ("седьм", 7),
    ("восьм", 8),
    ("девят", 9),
    ("десят", 10),
    ("одиннадцат", 11),
    ("двенадцат", 12),
    ("тринадцат", 13),
    ("четырнадцат", 14),
    ("пятнадцат", 15),
    ("шестнадцат", 16),
    ("семнадцат", 17),
    ("восемнадцат", 18),
    ("девятнадцат", 19),
    ("двадцат", 20),
    ("тридцат", 30),
    ("сороков", 40),
    ("пятидесят", 50),
    ("шестидесят", 60),
    ("семидесят", 70),
    ("восьмидесят", 80),
    ("девяност", 90),
    ("сот", 100),
    ("двухсот", 200),
    ("трехсот", 300),
    ("четырехсот", 400),
    ("пятисот", 500),
    ("шестисот", 600),
    ("семисот", 700),
    ("восьмисот", 800),
    ("девятисот", 900),
    ("тысячн", 1000),
    ("двухтысячн", 2000),
];

const RU_ENDINGS: [&str; 20] = [
    "ый", "ий", "ой", "ая", "ую", "ое", "ого", "ом", "ому", "ым", "ья", "ью", "ьей", "ье", "ьего",
    "ьем", "ьему", "ьим", "ые", "ых",
];

/// Оценка существительным: «поставь девятку».
const RU_GRADE: &[(&str, i32)] = &[
    ("единиц", 1),
    ("двойк", 2),
    ("тройк", 3),
    ("четверк", 4),
    ("пятерк", 5),
    ("шестерк", 6),
    ("семерк", 7),
    ("восьмерк", 8),
    ("девятк", 9),
    ("десятк", 10),
];

const EN: &[(&str, i32)] = &[
    ("zero", 0),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("thirteen", 13),
    ("fourteen", 14),
    ("fifteen", 15),
    ("sixteen", 16),
    ("seventeen", 17),
    ("eighteen", 18),
    ("nineteen", 19),
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("sixty", 60),
    ("seventy", 70),
    ("eighty", 80),
    ("ninety", 90),
    ("hundred", 100),
    ("thousand", 1000),
];

const EN_ORDINAL: &[(&str, i32)] = &[
    ("first", 1),
    ("second", 2),
    ("third", 3),
    ("fifth", 5),
    ("eighth", 8),
    ("ninth", 9),
    ("twelfth", 12),
    ("twentieth", 20),
    ("thirtieth", 30),
    ("fortieth", 40),
    ("fiftieth", 50),
    ("sixtieth", 60),
    ("seventieth", 70),
    ("eightieth", 80),
    ("ninetieth", 90),
];

fn rank(value: i32) -> Rank {
    match value {
        1..=9 => Rank::Unit,
        20..=90 => Rank::Ten,
        100..=900 => Rank::Hundred,
        1000.. => Rank::Thousand,
        _ => Rank::Whole,
    }
}

fn stem(word: &str, table: &[(&str, i32)], endings: &[&str]) -> Option<i32> {
    table
        .iter()
        .find(|(s, _)| {
            word.strip_prefix(s)
                .is_some_and(|rest| endings.contains(&rest))
        })
        .map(|(_, v)| *v)
}

fn exact(word: &str, table: &[(&str, i32)]) -> Option<i32> {
    table
        .iter()
        .find(|(forms, _)| forms.split(' ').any(|f| f == word))
        .map(|(_, v)| *v)
}

/// «15», «15-й», «15ю», «15th».
fn digits(word: &str) -> Option<(i32, bool)> {
    let end = word
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(word.len());
    let (number, tail) = word.split_at(end);
    let value = number.parse().ok().filter(|v| *v <= MAX)?;
    let ordinal = match tail.trim_start_matches('-') {
        "" if tail.is_empty() => false,
        "й" | "ый" | "ой" | "ий" | "я" | "ая" | "ю" | "ую" | "е" | "ое" | "го" | "ого" | "м"
        | "ом" | "му" | "х" | "st" | "nd" | "rd" | "th" => true,
        _ => return None,
    };
    Some((value, ordinal))
}

impl Form {
    pub fn of(word: &str, lang: Lang) -> Option<Form> {
        let form = |value, ordinal| Form {
            value,
            ordinal,
            rank: rank(value),
            grade: false,
            digits: false,
        };
        if let Some((value, ordinal)) = digits(word) {
            return Some(Form {
                rank: Rank::Whole,
                digits: true,
                ..form(value, ordinal)
            });
        }
        match lang {
            Lang::Ru => exact(word, RU)
                .map(|v| form(v, false))
                .or_else(|| stem(word, RU_ORDINAL, &RU_ENDINGS).map(|v| form(v, true)))
                .or_else(|| {
                    let value = stem(word, RU_GRADE, &["а", "у", "ой", "и"])?;
                    Some(Form {
                        rank: Rank::Whole,
                        grade: true,
                        ..form(value, false)
                    })
                }),
            Lang::En => english(word).or_else(|| {
                // «twenty-five», «twenty-fifth»
                let (tens, unit) = word.split_once('-')?;
                let (tens, unit) = (english(tens)?, english(unit)?);
                let fits = tens.rank == Rank::Ten && !tens.ordinal && unit.rank == Rank::Unit;
                fits.then(|| Form {
                    rank: Rank::Whole,
                    ..form(tens.value + unit.value, unit.ordinal)
                })
            }),
        }
    }
}

fn english(word: &str) -> Option<Form> {
    let (value, ordinal) = exact(word, EN)
        .map(|v| (v, false))
        .or_else(|| exact(word, EN_ORDINAL).map(|v| (v, true)))
        .or_else(|| Some((exact(word.strip_suffix("th")?, EN)?, true)))?;
    Some(Form {
        value,
        ordinal,
        rank: rank(value),
        grade: false,
        digits: false,
    })
}

/// Сумма, накопленная по словам.
#[derive(Default)]
struct Sum {
    /// Тысячи уже сказаны.
    thousands: Option<i32>,
    hundreds: Option<i32>,
    tens: Option<i32>,
    unit: Option<i32>,
}

impl Sum {
    fn rest(&self) -> Option<i32> {
        let parts = [self.hundreds, self.tens, self.unit];
        parts
            .iter()
            .any(Option::is_some)
            .then(|| parts.iter().flatten().sum())
    }

    /// Добавить слово; `false` — оно начинает новое число.
    fn add(&mut self, form: Form) -> bool {
        let v = form.value;
        match form.rank {
            Rank::Thousand if self.thousands.is_none() => {
                let times = self.rest().unwrap_or(1);
                if v != 1000 && self.rest().is_some() || times > 9 {
                    return false;
                }
                *self = Sum {
                    thousands: Some(times * v),
                    ..Sum::default()
                };
            }
            // «two hundred»
            Rank::Hundred if v == 100 && self.hundreds.is_none() && self.tens.is_none() => {
                self.hundreds = Some(self.unit.take().unwrap_or(1) * 100);
            }
            Rank::Hundred if self.rest().is_none() => self.hundreds = Some(v),
            Rank::Ten if self.tens.is_none() && self.unit.is_none() => self.tens = Some(v),
            Rank::Unit if self.unit.is_none() => self.unit = Some(v),
            // 10–19 закрывают и десятки, и единицы
            Rank::Whole if self.tens.is_none() && self.unit.is_none() && v >= 10 => {
                (self.tens, self.unit) = (Some(0), Some(v));
            }
            _ => return false,
        }
        true
    }

    fn total(&self) -> i32 {
        self.thousands.unwrap_or(0) + self.rest().unwrap_or(0)
    }
}

/// Число с этого слова: значение, длина в словах. Знаки препинания внутри числа его прерывают.
pub fn read(tokens: &[Token], at: usize) -> Option<(Number, usize)> {
    let first = tokens.get(at)?.number?;
    let number = |value, ordinal| Number { value, ordinal };
    if first.digits || first.grade || first.value == 0 {
        return Some((number(first.value, first.ordinal), 1));
    }
    let mut sum = Sum::default();
    sum.add(first);
    let mut ordinal = first.ordinal;
    let mut len = 1;
    while !ordinal {
        // «one hundred and five»
        let and = usize::from(
            sum.hundreds.is_some() && tokens.get(at + len).is_some_and(|t| t.word == "and"),
        );
        let Some(token) = tokens.get(at + len + and) else {
            break;
        };
        let Some(form) = token.number.filter(|f| !f.digits && !f.grade) else {
            break;
        };
        if token.gap != crate::tokens::Gap::Space || !sum.add(form) {
            break;
        }
        ordinal = form.ordinal;
        len += 1 + and;
    }
    Some((number(sum.total(), ordinal), len))
}

/// Число, которым заканчивается кусок: самое длинное. Возвращает его и место, где оно начинается.
pub fn trailing(tokens: &[Token], start: usize, end: usize) -> Option<(Number, usize)> {
    (start..end).find_map(|at| {
        let (number, len) = read(&tokens[..end], at)?;
        // слово в середине составного числа само числом не начинается
        (at + len == end).then_some((number, at))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::split;

    #[track_caller]
    fn check(lang: Lang, cases: &[(&str, i32, bool)]) {
        for (text, value, ordinal) in cases {
            let tokens = split(text, lang);
            let want = Number {
                value: *value,
                ordinal: *ordinal,
            };
            assert_eq!(read(&tokens, 0), Some((want, tokens.len())), "{text}");
        }
    }

    #[test]
    fn russian_numbers() {
        check(
            Lang::Ru,
            &[
                ("2", 2, false),
                ("две", 2, false),
                ("второй", 2, true),
                ("третьей", 3, true),
                ("15-й", 15, true),
                ("пятнадцатую", 15, true),
                ("двадцать пять", 25, false),
                ("двадцать пятой", 25, true),
                ("сто девять", 109, false),
                ("сто двенадцать", 112, false),
                ("тысяча сто", 1100, false),
                ("тысяча сто двадцать третью", 1123, true),
                ("две тысячи девятнадцатый", 2019, true),
                ("девять тысяч девятьсот девяносто девять", 9999, false),
                ("ноль", 0, false),
                ("девятку", 9, false),
            ],
        );
    }

    #[test]
    fn english_numbers() {
        check(
            Lang::En,
            &[
                ("two", 2, false),
                ("second", 2, true),
                ("2nd", 2, true),
                ("twenty-five", 25, false),
                ("twenty fifth", 25, true),
                ("one hundred and five", 105, false),
                ("two thousand nineteen", 2019, false),
                ("fourteenth", 14, true),
            ],
        );
    }

    #[test]
    fn separate_numbers_do_not_merge() {
        for text in [
            "пять два",
            "10000",
            "100 девять",
            "три, пять",
            "7,5",
            "десять пять",
        ] {
            let tokens = split(text, Lang::Ru);
            assert_ne!(read(&tokens, 0).map(|(_, len)| len), Some(2), "{text}");
        }
        assert_eq!(read(&split("10000", Lang::Ru), 0), None);
        assert_eq!(read(&split("7,5", Lang::Ru), 0), None);
    }
}
