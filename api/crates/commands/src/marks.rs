//! Поиск выражений грамматики по словарю языка.
//!
//! Образец — слова через пробел. `а|б` — любое из слов, `?` в конце — необязательное, `смотрел~` — с окончаниями «а» и «и», `@имя` — слова
//! класса из [`Words::classes`], `#` — число, `#c` — только количественное, `#o` — только порядковое. Из подошедших образцов
//! берётся самый длинный, при равенстве — первый в словаре.

use anime_core::diary::Status;

use crate::{
    Control, Lang, Number, Reason, Steps, en, numbers,
    numbers::read,
    ru,
    tokens::{Gap, Token},
};

/// Смысл выражения. Намерение из набора выражений собирает [`crate::resolve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Steps(Steps),
    /// «Серия» без числа.
    Series,
    /// «Ещё».
    More,
    /// Статус назван прямо.
    Hard(Status),
    /// Статус следует из глагола и уступает серии: «досмотрел до пятой» не завершает сезон.
    Soft(Status),
    /// «Смотрел», «видел»: само по себе не отмечает ничего.
    Seen,
    /// `named` — рядом сказано «оценка», такая относится к ближайшему тайтлу при любой связке.
    Rating {
        value: i32,
        named: bool,
    },
    RatingNoun,
    /// «Поставь»: оценка или номер серии.
    Set,
    Add,
    Clear,
    Delete,
    Restore,
    FromDiary,
    Season(i32),
    Part(i32),
    Year(i32),
    Number(Number),
    /// Служебные слова без своего действия: «отметь», «дошёл», «в дневник».
    Verb,
    Negation,
    Refuse(Reason),
}

impl Mark {
    /// Глагол, при котором «я» — подлежащее, а не часть названия.
    fn takes_subject(self) -> bool {
        !matches!(self, Mark::Hard(Status::Planned) | Mark::Rating { .. })
    }

    /// После такого слова название может идти с предлогом: «серию из Фрирен», “episode of Frieren”.
    fn takes_preposition(self) -> bool {
        matches!(
            self,
            Mark::Steps(_)
                | Mark::Series
                | Mark::Rating { .. }
                | Mark::RatingNoun
                | Mark::Season(_)
                | Mark::Part(_)
        )
    }
}

/// Что делать с числом образца.
#[derive(Debug, Clone, Copy)]
pub enum Rule {
    /// Прибавка со знаком.
    Delta(i32),
    Progress,
    Count,
    Rating,
    /// Рядом сказано «оценка».
    RatingOf,
    /// «Поставь девять».
    SetRating,
    Season,
    Part,
    Year,
    /// Номер цифрами при существительном («2 сезон»); количество («два сезона») командой не считаем.
    CountOf(&'static Rule),
    /// Число без единицы.
    Loose,
    Fixed(&'static [Mark]),
}

/// Словарь языка.
pub struct Words {
    pub classes: &'static [(&'static str, &'static str)],
    /// Классы слов, к которым относится стоящее перед ними число: чужое число образец не забирает.
    pub units: &'static [&'static str],
    pub patterns: &'static [(&'static str, Rule)],
    /// Отрицания: действуют перед выражением или числом.
    pub not: &'static [&'static str],
    /// Слова между частями фразы.
    pub links: &'static [&'static str],
    /// «Всё» вместо названия.
    pub all: &'static [&'static str],
    /// Снимаются с краёв названия.
    pub filler: &'static [&'static str],
    /// Вместе с `filler` названием не считаются.
    pub pronouns: &'static [&'static str],
    pub first_person: &'static [&'static str],
    pub of: &'static [&'static str],
    pub kind: &'static [&'static str],
    pub cancel: &'static [&'static str],
    pub save: &'static [&'static str],
    pub no: &'static [&'static str],
}

pub fn words(lang: Lang) -> &'static Words {
    match lang {
        Lang::Ru => &ru::WORDS,
        Lang::En => &en::WORDS,
    }
}

/// Найденное выражение.
pub struct Found {
    pub marks: Vec<Mark>,
    pub len: usize,
}

struct Hit {
    len: usize,
    number: Option<(Number, usize)>,
}

fn same(word: &str, form: &str) -> bool {
    match form.strip_suffix('~') {
        Some(stem) => word
            .strip_prefix(stem)
            .is_some_and(|rest| matches!(rest, "" | "а" | "и")),
        None => word == form,
    }
}

impl Words {
    fn in_class(&self, word: &str, class: &str) -> bool {
        self.classes
            .iter()
            .find(|(name, _)| *name == class)
            .is_some_and(|(_, forms)| forms.split('|').any(|f| f == word))
    }

    /// Это слово — единица для числа перед ним.
    fn is_unit(&self, token: &Token) -> bool {
        token.gap == Gap::Space && self.units.iter().any(|c| self.in_class(&token.word, c))
    }

    fn matches(&self, pattern: &[&str], tokens: &[Token], at: usize, from: usize) -> Option<Hit> {
        let Some((head, rest)) = pattern.split_first() else {
            return Some(Hit {
                len: at - from,
                number: None,
            });
        };
        let (head, optional) = head
            .strip_suffix('?')
            .map_or((*head, false), |head| (head, true));
        let skip = || {
            optional
                .then(|| self.matches(rest, tokens, at, from))
                .flatten()
        };
        let Some(token) = tokens.get(at).filter(|t| at == from || t.gap == Gap::Space) else {
            return skip();
        };
        let taken = if let Some(kind) = head.strip_prefix('#') {
            read(tokens, at)
                .filter(|(n, _)| match kind {
                    "c" => !n.ordinal,
                    "o" => n.ordinal,
                    _ => true,
                })
                .filter(|(_, len)| {
                    !rest.is_empty() || !tokens.get(at + len).is_some_and(|t| self.is_unit(t))
                })
                .and_then(|(n, len)| {
                    let hit = self.matches(rest, tokens, at + len, from)?;
                    Some(Hit {
                        number: Some((n, at)),
                        ..hit
                    })
                })
        } else {
            let fits = match head.strip_prefix('@') {
                Some(class) => self.in_class(&token.word, class),
                None => head.split('|').any(|form| same(&token.word, form)),
            };
            fits.then(|| self.matches(rest, tokens, at + 1, from))
                .flatten()
        };
        taken.or_else(skip)
    }

    /// Самое длинное выражение с этого слова.
    fn longest(&self, tokens: &[Token], at: usize) -> Option<Found> {
        let mut best: Option<Found> = None;
        for (pattern, rule) in self.patterns {
            let parts: Vec<&str> = pattern.split(' ').collect();
            let Some(hit) = self.matches(&parts, tokens, at, at).filter(|h| h.len > 0) else {
                continue;
            };
            if best.as_ref().is_some_and(|b| b.len >= hit.len) {
                continue;
            }
            if let Some(marks) = apply(*rule, hit.number, &tokens[at..at + hit.len]) {
                best = Some(Found {
                    marks,
                    len: hit.len,
                });
            }
        }
        best
    }

    /// Выражение, дробь «9/10», «S2» или отрицание с этого слова.
    pub fn find(&self, tokens: &[Token], at: usize) -> Option<Found> {
        let word = tokens[at].word.as_str();
        let one = |mark| {
            Some(Found {
                marks: vec![mark],
                len: 1,
            })
        };
        if let Some(value) = word.strip_suffix("/10").and_then(|n| n.parse().ok()) {
            return one(Mark::Rating {
                value,
                named: false,
            });
        }
        if let Some(season) = word.strip_prefix('s').and_then(|n| n.parse().ok()) {
            return one(Mark::Season(season));
        }
        // «7,5 балла», «3-4 серии», «10000 серий»: такого числа не бывает, а взять его кусок было бы догадкой
        let odd = word.starts_with(|c: char| c.is_ascii_digit()) && tokens[at].number.is_none();
        if odd && tokens.get(at + 1).is_some_and(|t| self.is_unit(t)) {
            return one(Mark::Refuse(Reason::Unknown));
        }
        let found = self.longest(tokens, at);
        if found.is_none() && self.not.contains(&word) {
            let next = tokens.get(at + 1).filter(|t| t.gap == Gap::Space)?;
            if next.number.is_some() || self.longest(tokens, at + 1).is_some() {
                return one(Mark::Negation);
            }
        }
        found
    }

    /// Убрать из куска слова, которые названием быть не могут; `None` — кроме них ничего нет.
    pub fn name(
        &self,
        tokens: &[Token],
        (mut start, mut end): (usize, usize),
        before: Option<Mark>,
        after: Option<Mark>,
    ) -> Option<(usize, usize)> {
        let word = |i: usize| tokens[i].word.as_str();
        let subject = after.is_some_and(Mark::takes_subject);
        let neighbours = before.is_some() || after.is_some();
        let empty = (start..end).all(|i| {
            let w = word(i);
            self.filler.contains(&w)
                || neighbours
                    && self.pronouns.contains(&w)
                    && (subject || !self.first_person.contains(&w))
        });
        if empty {
            return None;
        }
        while end - start > 1
            && (self.filler.contains(&word(end - 1))
                || subject && self.first_person.contains(&word(end - 1)))
        {
            end -= 1;
        }
        let preposition = before.is_none_or(Mark::takes_preposition);
        while end - start > 1
            && (self.filler.contains(&word(start))
                || self.kind.contains(&word(start))
                || preposition && self.of.contains(&word(start)))
        {
            start += 1;
        }
        Some((start, end))
    }
}

/// «15 серия», «15 серию», «до 15 серии» — номер, «3 серии», «21 серию» — количество.
fn is_number_of(value: i32, noun: &str) -> bool {
    let teens = (11..=14).contains(&(value % 100));
    match noun {
        "серия" | "серию" | "эпизод" => teens || value % 10 != 1,
        "серии" | "эпизода" => teens || !(2..=4).contains(&(value % 10)),
        _ => false,
    }
}

fn apply(rule: Rule, number: Option<(Number, usize)>, tokens: &[Token]) -> Option<Vec<Mark>> {
    let value = number.map(|(n, _)| n.value);
    let last = tokens.last()?;
    let one = |mark| Some(vec![mark]);
    match rule {
        Rule::Fixed(marks) => Some(marks.to_vec()),
        Rule::Delta(sign) => one(Mark::Steps(Steps::Delta(sign * value?))),
        Rule::Progress => one(Mark::Steps(Steps::Progress(value?))),
        Rule::Count => {
            let digits = tokens[0].number.is_some_and(|f| f.digits);
            one(Mark::Steps(if digits && is_number_of(value?, &last.word) {
                Steps::Progress(value?)
            } else {
                Steps::Count(value?)
            }))
        }
        Rule::Rating => one(Mark::Rating {
            value: value?,
            named: false,
        }),
        Rule::SetRating => Some(vec![
            Mark::Set,
            Mark::Rating {
                value: value?,
                named: false,
            },
        ]),
        Rule::RatingOf => one(Mark::Rating {
            value: value?,
            named: true,
        }),
        Rule::Season => one(Mark::Season(value?)),
        Rule::Part => one(Mark::Part(value?)),
        Rule::Year => (1900..2100)
            .contains(&value?)
            .then(|| vec![Mark::Year(value.unwrap_or_default())]),
        Rule::CountOf(rule) => {
            let digits = tokens.iter().any(|t| t.number.is_some_and(|f| f.digits));
            let many = matches!(last.word.as_str(), "сезона" | "части");
            if digits && !(many && (2..=4).contains(&value?)) {
                apply(*rule, number, tokens)
            } else {
                one(Mark::Refuse(Reason::Unknown))
            }
        }
        Rule::Loose => one(Mark::Number(number?.0)),
    }
}

/// Слова куска подряд, без знаков.
fn joined(tokens: &[Token]) -> String {
    let words: Vec<&str> = tokens.iter().map(|t| t.word.as_str()).collect();
    words.join(" ")
}

/// Вся фраза — слово об окне.
pub fn control(tokens: &[Token], lang: Lang) -> Option<Control> {
    let words = words(lang);
    let text = joined(tokens);
    let text = words
        .no
        .iter()
        .find_map(|no| text.strip_prefix(no)?.strip_prefix(' '))
        .filter(|rest| words.cancel.contains(rest))
        .unwrap_or(&text);
    [
        (words.cancel, Control::Cancel),
        (words.save, Control::Save),
        (words.no, Control::No),
    ]
    .into_iter()
    .find(|(list, _)| list.contains(&text))
    .map(|(_, control)| control)
}

/// Часть фразы просит записать.
pub fn is_save(tokens: &[Token], lang: Lang) -> bool {
    words(lang).save.contains(&joined(tokens).as_str())
}

/// Фраза-поправка и сколько слов занимает «нет». Английское “no” бывает началом названия, поэтому после него нужны знак, число или команда.
pub fn correction(tokens: &[Token], lang: Lang) -> (bool, usize) {
    let words = words(lang);
    let found = tokens.len() > 1
        && words.no.contains(&tokens[0].word.as_str())
        && (lang == Lang::Ru
            || tokens[1].gap != Gap::Space
            || tokens[1].number.is_some()
            || words.find(tokens, 1).is_some());
    (found, usize::from(found))
}

/// Кроме числа в куске только местоимения: «три», «(поставь) ему девять».
pub fn whole_number(
    words: &Words,
    tokens: &[Token],
    (start, end): (usize, usize),
) -> Option<Number> {
    numbers::trailing(tokens, start, end)
        .filter(|(_, at)| (start..*at).all(|i| words.pronouns.contains(&tokens[i].word.as_str())))
        .map(|(number, _)| number)
}
