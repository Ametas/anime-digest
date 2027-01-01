//! Части фразы между запятыми, точками и союзами: выражения грамматики и то, что может быть названием.

use crate::{
    Lang, Reason, Span,
    marks::{self, Mark, Words, whole_number},
    resolve::resolve,
    tokens::{Gap, Token},
};

/// Слова с `start` по `end`, не включая `end`.
pub type Range = (usize, usize);

/// Чем часть связана с предыдущей.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// Запятая или ничего: вторая команда без знаков («Фрирен до конца Бибоп в планы»).
    Comma,
    And,
    /// Новая мысль.
    Stop,
}

#[derive(Debug, Clone)]
pub struct Clause {
    pub link: Link,
    /// Вместе с союзом впереди.
    pub range: Range,
    pub marks: Vec<Mark>,
    /// Сколько выражений стоит перед названием.
    pub lead: usize,
    pub name: Option<Range>,
    /// Название стоит в самом конце части: следующее может продолжить список.
    pub name_last: bool,
    pub refused: Option<Reason>,
    /// Куски, где название могло захватить слова команды.
    pub wider: Vec<Range>,
}

#[derive(Debug)]
enum Piece {
    Marks(Vec<Mark>, Range),
    Words(Range),
}

impl Piece {
    fn range(&self) -> Range {
        match self {
            Piece::Marks(_, r) | Piece::Words(r) => *r,
        }
    }
}

/// Слово внутри известного названия; `glued` — и предыдущее тоже, поэтому знак между ними часть не заканчивает.
struct Known {
    inside: bool,
    glued: bool,
}

fn known(tokens: &[Token], at: usize, titles: &[Span]) -> Known {
    let covers =
        |t: &Span, i: usize| t.start <= tokens[i].span.start && tokens[i].span.end <= t.end;
    let title = titles.iter().find(|t| covers(t, at));
    Known {
        inside: title.is_some(),
        glued: title.is_some_and(|t| at > 0 && covers(t, at - 1)),
    }
}

pub fn split(tokens: &[Token], skip: usize, lang: Lang, titles: &[Span]) -> Vec<Clause> {
    let words = marks::words(lang);
    let mut clauses = Vec::new();
    let mut at = skip;
    while at < tokens.len() {
        let start = at;
        let mut link = match tokens[at].gap {
            Gap::Stop if at > skip => Link::Stop,
            _ => Link::Comma,
        };
        while at < tokens.len()
            && words.links.contains(&tokens[at].word.as_str())
            && !known(tokens, at, titles).inside
        {
            if link != Link::Stop {
                link = Link::And;
            }
            at += 1;
        }
        let first = at;
        let mut pieces: Vec<Piece> = Vec::new();
        while at < tokens.len() {
            let Known { inside, glued } = known(tokens, at, titles);
            let link_word = words.links.contains(&tokens[at].word.as_str()) && !inside;
            if at > first && !glued && (tokens[at].gap != Gap::Space || link_word) {
                break;
            }
            // выражение не заходит на известное название
            let free = (at..tokens.len())
                .find(|i| known(tokens, *i, titles).inside)
                .unwrap_or(tokens.len());
            let found = (!inside).then(|| words.find(&tokens[..free], at)).flatten();
            match found {
                Some(found) => {
                    let end = at + found.len;
                    let note = found.marks.contains(&Mark::Refuse(Reason::Note));
                    pieces.push(Piece::Marks(found.marks, (at, end)));
                    at = if note { tokens.len() } else { end };
                }
                None => {
                    match pieces.last_mut() {
                        Some(Piece::Words((_, end))) => *end = at + 1,
                        _ => pieces.push(Piece::Words((at, at + 1))),
                    }
                    at += 1;
                }
            }
        }
        clauses.extend(build(tokens, words, link, (start, at), &pieces));
    }
    clauses
}

/// В части длиннее названия вперемешку с командами уже не ищем: кусков стало бы слишком много.
const MAX_PIECES: usize = 8;

/// Непрерывные куски части, где есть и название, и выражение рядом. В части из одних выражений — каждое из них.
fn wider(pieces: &[Piece]) -> Vec<Range> {
    let named = pieces.iter().any(|p| matches!(p, Piece::Words(_)));
    let mut out = Vec::new();
    if pieces.len() > MAX_PIECES {
        return out;
    }
    for (i, first) in pieces.iter().enumerate() {
        for (j, last) in pieces.iter().enumerate().skip(i) {
            let inside = &pieces[i..=j];
            let words = inside.iter().any(|p| matches!(p, Piece::Words(_)));
            let marks = inside.iter().any(|p| matches!(p, Piece::Marks(..)));
            let fits = if named {
                words && marks
            } else {
                pieces.len() > 1 && inside.len() < pieces.len()
            };
            if fits {
                out.push((first.range().0, last.range().1));
            }
        }
    }
    out
}

fn build(
    tokens: &[Token],
    words: &Words,
    link: Link,
    range: Range,
    pieces: &[Piece],
) -> Vec<Clause> {
    let mark_at = |i: Option<usize>, last: bool| match pieces.get(i?)? {
        Piece::Marks(marks, _) if last => marks.last().copied(),
        Piece::Marks(marks, _) => marks.first().copied(),
        Piece::Words(_) => None,
    };
    let mut refused = None;
    // выражения и очищенные названия по порядку
    let mut steps: Vec<(Vec<Mark>, Option<Range>, Range)> = Vec::new();
    let has_action = pieces
        .iter()
        .any(|p| matches!(p, Piece::Marks(m, _) if resolve(m).is_ok_and(|i| i.acts())));
    let mut extra = Vec::new();
    for (i, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Marks(marks, r) => {
                if let Some(Err(reason)) = marks
                    .iter()
                    .find(|m| matches!(m, Mark::Refuse(_) | Mark::Negation))
                    .map(|m| resolve(&[*m]))
                {
                    refused.get_or_insert(reason);
                }
                steps.push((marks.clone(), None, *r));
            }
            Piece::Words(r) => {
                let before = mark_at(i.checked_sub(1), true);
                let Some(name) = words.name(tokens, *r, before, mark_at(Some(i + 1), false)) else {
                    continue;
                };
                if name != *r {
                    extra.push(*r);
                }
                let alone = name.1 - name.0 == 1;
                if alone && words.all.contains(&tokens[name.0].word.as_str()) && has_action {
                    refused.get_or_insert(Reason::Bulk);
                }
                match whole_number(words, tokens, name).filter(|_| !has_action) {
                    Some(number) => steps.push((vec![Mark::Number(number)], None, *r)),
                    None => steps.push((Vec::new(), Some(name), *r)),
                }
            }
        }
    }
    extra.extend(wider(pieces));
    let empty = |start| Clause {
        link,
        range: (start, range.1),
        marks: Vec::new(),
        lead: 0,
        name: None,
        name_last: false,
        refused,
        wider: Vec::new(),
    };
    let mut list = vec![empty(range.0)];
    if refused.is_none() {
        for (marks, name, r) in steps {
            let current = list.last_mut().expect("список не пуст");
            let Some(name) = name else {
                current.marks.extend(marks);
                current.name_last = false;
                continue;
            };
            if current.name.is_some() {
                let rest = detach(current);
                current.range.1 = r.0;
                list.push(Clause {
                    link: Link::Comma,
                    marks: rest,
                    ..empty(r.0)
                });
            }
            let current = list.last_mut().expect("список не пуст");
            current.lead = current.marks.len();
            current.name = Some(name);
            current.name_last = true;
        }
    }
    list[0].wider = extra;
    list
}

/// Второе название без знака перед ним: какие выражения после первого относятся уже ко второму. Если у первого своё действие впереди,
/// чужими считаем следующее действие («посмотрел Фрирен | отложил Бибоп») и сезон прямо перед вторым названием; иначе первое
/// забирает всё, что ему не противоречит («Фрирен до конца | Бибоп в планы»).
fn detach(clause: &mut Clause) -> Vec<Mark> {
    let acts = |marks: &[Mark]| resolve(marks).is_ok_and(|i| i.acts());
    let (lead, all) = (clause.lead, clause.marks.len());
    let own = acts(&clause.marks[..lead]);
    let mut keep = lead;
    if !own || acts(&clause.marks[lead..]) {
        while keep < all
            && resolve(&clause.marks[..=keep]).is_ok()
            && !(own && acts(&clause.marks[lead..=keep]))
        {
            keep += 1;
        }
    }
    clause.marks.split_off(keep)
}
