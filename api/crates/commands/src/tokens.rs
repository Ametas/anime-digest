//! Слова фразы с позициями. Знаки между словами сводятся к разделителю перед словом: от него зависит, где кончается часть фразы.

use crate::{Lang, Span, numbers::Form};

/// Что стоит перед словом.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gap {
    Space,
    Comma,
    /// Точка или точка с запятой: новая мысль.
    Stop,
}

#[derive(Debug, Clone)]
pub struct Token {
    /// Нижний регистр, `ё → е`, единый апостроф.
    pub word: String,
    pub span: Span,
    pub gap: Gap,
    pub number: Option<Form>,
}

fn inner(c: char) -> bool {
    matches!(c, '\'' | '’' | '-' | '‑' | '.' | ',' | '/')
}

/// Знак внутри слова: дефис и апостроф между буквами («ван-пис»), точка, запятая и дробь между цифрами («7,5» — не «семь» и «пять»).
fn joins(c: char, before: char, after: char) -> bool {
    match c {
        '\'' | '’' | '-' | '‑' => before.is_alphanumeric() && after.is_alphanumeric(),
        _ => inner(c) && before.is_ascii_digit() && after.is_ascii_digit(),
    }
}

fn clean(c: char) -> char {
    match c {
        'ё' => 'е',
        '’' => '\'',
        '‑' => '-',
        c => c,
    }
}

/// Точка после короткого латинского слова — сокращение («Dr. Stone», «No. 6»), а не конец мысли.
fn abbreviation(tokens: &[Token]) -> bool {
    tokens
        .last()
        .is_some_and(|t| t.word.len() <= 3 && t.word.bytes().all(|b| b.is_ascii_lowercase()))
}

pub fn split(text: &str, lang: Lang) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let at = |i: usize| chars.get(i).copied().unwrap_or(' ');
    let mut tokens: Vec<Token> = Vec::new();
    let mut gap = Gap::Space;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        if c.is_alphanumeric() {
            while i < chars.len()
                && (chars[i].is_alphanumeric() || joins(chars[i], at(i - 1), at(i + 1)))
            {
                i += 1;
            }
        } else if matches!(c, '+' | '-' | '−' | '–') && at(i + 1).is_ascii_digit() {
            // знак перед числом: «+2», «-1»
            i += 1;
        } else {
            let next = match c {
                '.' if !abbreviation(&tokens) => Gap::Stop,
                ';' | '\n' => Gap::Stop,
                ',' | '!' | '?' => Gap::Comma,
                _ => Gap::Space,
            };
            gap = gap.max(next);
            i += 1;
            continue;
        }
        let word: String = match c {
            '+' => "+".into(),
            _ if !c.is_alphanumeric() => "-".into(),
            _ => chars[start..i]
                .iter()
                .flat_map(|c| c.to_lowercase())
                .map(clean)
                .collect(),
        };
        tokens.push(Token {
            number: Form::of(&word, lang),
            word,
            span: Span { start, end: i },
            gap,
        });
        gap = Gap::Space;
    }
    tokens
}

/// Кусок исходной фразы.
pub fn slice(text: &str, span: Span) -> String {
    text.chars()
        .skip(span.start)
        .take(span.end - span.start)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        split(text, Lang::Ru).into_iter().map(|t| t.word).collect()
    }

    #[test]
    fn positions_are_counted_in_code_points() {
        let text = "Ёжик 🦔, плюс";
        let tokens = split(text, Lang::Ru);
        assert_eq!(words(text), ["ежик", "плюс"]);
        assert_eq!(tokens[1].span, Span { start: 8, end: 12 });
        assert_eq!(tokens[1].gap, Gap::Comma);
        assert_eq!(slice(text, tokens[0].span), "Ёжик");
    }

    #[test]
    fn signs_inside_words_and_numbers_stay() {
        assert_eq!(
            words("Ван-Пис 7,5 9/10 −1"),
            ["ван-пис", "7,5", "9/10", "-", "1"]
        );
        assert_eq!(words("Dr. Stone. Потом")[2], "потом");
        let gaps: Vec<Gap> = split("Dr. Stone. Потом", Lang::En)
            .iter()
            .map(|t| t.gap)
            .collect();
        assert_eq!(gaps, [Gap::Space, Gap::Space, Gap::Stop]);
    }
}
