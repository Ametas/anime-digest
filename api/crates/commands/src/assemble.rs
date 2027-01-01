//! Части фразы в упоминания тайтлов: что продолжает список названий, что относится к предыдущему тайтлу, а что начинает новую команду.

use crate::{
    Bare, Control, Lang, Mention, Name, Parsed, Rating, Reason, Span, Unparsed,
    clauses::{Clause, Link, Range},
    marks::{Mark, is_save},
    numbers::trailing,
    resolve::{Intent, resolve},
    tokens::{Token, slice},
};

/// Больше названий в одном перечислении на все группировки не делим: только целиком и по одному.
const MAX_GROUPED: usize = 4;

/// Упоминание, которое ещё может дополнить следующая часть фразы.
struct Draft {
    marks: Vec<Mark>,
    names: Vec<Range>,
    range: Range,
    /// Названием кончается и само упоминание: следующее название может продолжить список.
    name_last: bool,
}

impl Draft {
    fn new(clause: &Clause) -> Draft {
        Draft {
            marks: clause.marks.clone(),
            names: clause.name.into_iter().collect(),
            range: clause.range,
            name_last: clause.name_last || clause.name.is_none(),
        }
    }

    fn intent(&self) -> Intent {
        resolve(&self.marks).unwrap_or_default()
    }
}

/// Уточнение тайтла относится только к своему названию, остальное — ко всему перечислению.
fn shared(marks: &[Mark]) -> Vec<Mark> {
    marks
        .iter()
        .filter(|m| !matches!(m, Mark::Season(_) | Mark::Part(_) | Mark::Year(_)))
        .copied()
        .collect()
}

fn narrows(marks: &[Mark]) -> bool {
    shared(marks).len() < marks.len()
}

impl Clause {
    /// Перед названием нет ничего, кроме его сезона, части или года.
    fn opens_with_name(&self) -> bool {
        self.name.is_some() && shared(&self.marks[..self.lead]).is_empty()
    }
}

struct Assembler {
    clauses: Vec<Clause>,
    drafts: Vec<Draft>,
    /// Последнее упоминание ещё открыто. Непонятый или отменённый кусок закрывает его: оценка после него была бы догадкой.
    open: bool,
    refused: Vec<(Reason, Range)>,
}

impl Assembler {
    fn refuse(&mut self, reason: Reason, range: Range) {
        self.refused.push((reason, range));
        self.open = false;
    }

    fn push(&mut self, draft: Draft) {
        self.drafts.push(draft);
        self.open = true;
    }

    fn last(&self) -> Option<&Draft> {
        self.drafts.last().filter(|_| self.open)
    }

    /// Часть `i` — название без своего действия. Где кончается перечисление с общим действием: «Фрирен и Бибоп в планы», «Фрирен и Бибоп,
    /// девять из десяти». Фраза из одних названий — тоже перечисление: так отвечают на «не нашёл тайтл».
    fn ahead(&self, i: usize) -> Option<usize> {
        let clauses = &self.clauses;
        if !clauses[i].name_last {
            return None;
        }
        let next = (i + 1..clauses.len()).find(|j| {
            let c = &clauses[*j];
            !(c.marks.is_empty() && c.name.is_some() && c.link != Link::Stop)
        });
        let Some(next) = next else {
            let only_names = i == 0 && clauses.len() > 1 && clauses[0].marks.is_empty();
            return only_names.then(|| clauses.len() - 1);
        };
        let c = &clauses[next];
        // «Фрирен, девять из десяти» — не перечисление, а действие следом
        let fits = match c.name {
            Some(_) => c.opens_with_name(),
            None => next > i + 1,
        };
        let both = [shared(&clauses[i].marks), c.marks.clone()].concat();
        let changes = resolve(&c.marks).is_ok_and(|n| n.changes());
        (fits && c.link != Link::Stop && c.refused.is_none() && changes && resolve(&both).is_ok())
            .then_some(next)
    }

    /// Часть `i` продолжает список предыдущего упоминания: «в планы Фрирен и Бибоп».
    fn continues(&self, i: usize) -> bool {
        let c = &self.clauses[i];
        c.opens_with_name()
            && c.link != Link::Stop
            && self
                .last()
                .is_some_and(|d| d.name_last && d.intent().acts())
    }

    /// Названия, у которых свой сезон, — отдельные упоминания с одним действием. Общая оценка на несколько тайтлов требует уточнения,
    /// а по отдельным упоминаниям этого уже не видно, поэтому просим сказать иначе.
    fn distribute(&mut self, group: &[Clause], marks: &[Mark]) {
        if resolve(marks).is_ok_and(|n| matches!(n.rating, Some(Rating::Set(_)))) {
            for c in group {
                self.refuse(Reason::Unclear, c.range);
            }
            return;
        }
        for c in group.iter().filter(|c| c.name.is_some()) {
            let mut draft = Draft::new(c);
            draft.marks.extend(marks);
            self.push(draft);
        }
    }

    /// Дописать название к открытому упоминанию.
    fn append(&mut self, i: usize) {
        let c = self.clauses[i].clone();
        let last = self.drafts.last_mut().expect("упоминание открыто");
        if !last.names.is_empty() && (narrows(&last.marks) || narrows(&c.marks)) {
            let marks = shared(&last.marks);
            self.distribute(&[c], &marks);
            return;
        }
        last.marks.extend(c.marks);
        last.names.extend(c.name);
        last.range.1 = c.range.1;
        last.name_last = c.name_last;
    }

    /// Названия с `i` по `end` с общим действием из части `end`.
    fn join(&mut self, i: usize, end: usize) {
        let group = self.clauses[i..=end].to_vec();
        let marks: Vec<Mark> = group.iter().flat_map(|c| shared(&c.marks)).collect();
        if group.iter().any(|c| narrows(&c.marks)) {
            self.distribute(&group, &marks);
            return;
        }
        let last = &group[group.len() - 1];
        self.push(Draft {
            marks,
            names: group.iter().filter_map(|c| c.name).collect(),
            range: (group[0].range.0, last.range.1),
            name_last: last.name_last,
        });
    }

    /// Часть с названием. Возвращает последнюю разобранную часть.
    fn named(&mut self, i: usize, intent: &Intent) -> usize {
        let c = self.clauses[i].clone();
        if !intent.changes() {
            let continues = intent.row.is_none() && self.continues(i);
            if continues && c.link == Link::And {
                self.append(i);
                return i;
            }
            if let Some(end) = self.ahead(i) {
                self.join(i, end);
                return end;
            }
            if continues {
                self.append(i);
                return i;
            }
        }
        // действие может стоять в следующей части: «Фрирен, девять из десяти»
        let later = self.clauses.get(i + 1).is_some_and(|n| {
            n.name.is_none()
                && n.refused.is_none()
                && resolve(&n.marks).is_ok_and(|v| v.acts() || v.narrows())
        });
        let only = self.clauses.len() == 1
            && !c
                .marks
                .iter()
                .any(|m| matches!(m, Mark::Verb | Mark::Add | Mark::Seen));
        if intent.acts() || intent.wants_rating || later || only {
            self.push(Draft::new(&c));
        } else {
            self.refuse(Reason::Unclear, c.range);
        }
        i
    }

    /// Часть без названия: продолжает предыдущее упоминание или относится к активной строке.
    fn nameless(&mut self, i: usize, intent: &Intent) {
        let c = self.clauses[i].clone();
        // «…, поставь девять» после нескольких тайтлов не говорит, какой оценить; «и поставь» и «оценка» — ближайший
        let vague = self.drafts.len() > 1
            && c.link == Link::Comma
            && c.marks.contains(&Mark::Set)
            && intent.rating.is_some()
            && !c
                .marks
                .iter()
                .any(|m| matches!(m, Mark::RatingNoun | Mark::Rating { named: true, .. }));
        if let Some(last) = self.last()
            && !vague
            && (c.link != Link::Stop || !last.intent().changes())
        {
            let both = [last.marks.clone(), c.marks.clone()].concat();
            if resolve(&both).is_ok() {
                let last = self.drafts.last_mut().expect("упоминание открыто");
                last.marks = both;
                last.range.1 = c.range.1;
                last.name_last = false;
            } else {
                self.refuse(Reason::Unclear, c.range);
            }
        } else if intent.acts() || intent.narrows() {
            self.push(Draft::new(&c));
        } else {
            self.refuse(Reason::Unclear, c.range);
        }
    }

    fn run(&mut self) {
        let mut i = 0;
        while i < self.clauses.len() {
            let c = &self.clauses[i];
            let (range, named) = (c.range, c.name.is_some());
            let known = c.refused.map_or_else(|| resolve(&c.marks), Err);
            match known {
                Err(reason) => self.refuse(reason, range),
                Ok(intent) if named => i = self.named(i, &intent),
                Ok(intent) => self.nameless(i, &intent),
            }
            i += 1;
        }
    }
}

/// Все способы разбить список на соседние группы: сначала целиком, потом всё мельче.
fn groupings(names: &[Range]) -> Vec<Vec<Range>> {
    let n = names.len();
    let cuts = n.saturating_sub(1);
    let whole = |from: usize, to: usize| (names[from].0, names[to].1);
    if n > MAX_GROUPED {
        return vec![vec![whole(0, n - 1)], names.to_vec()];
    }
    let mut masks: Vec<u32> = (0..1 << cuts).collect();
    masks.sort_by_key(|m| m.count_ones());
    masks
        .into_iter()
        .filter(|_| n > 0)
        .map(|mask| {
            let mut groups = Vec::new();
            let mut from = 0;
            for i in 0..n {
                if i == cuts || mask & (1 << i) != 0 {
                    groups.push(whole(from, i));
                    from = i + 1;
                }
            }
            groups
        })
        .collect()
}

struct Source<'a> {
    text: &'a str,
    tokens: &'a [Token],
    lang: Lang,
}

impl Source<'_> {
    fn span(&self, (start, end): Range) -> Span {
        Span {
            start: self.tokens[start].span.start,
            end: self.tokens[end - 1].span.end,
        }
    }

    /// Притяжательное окончание перед словом команды: “Frieren's rating”.
    fn name(&self, range: Range) -> Name {
        let mut span = self.span(range);
        if self.lang == Lang::En
            && range.1 < self.tokens.len()
            && self.tokens[range.1 - 1].word.ends_with("'s")
        {
            span.end -= 2;
        }
        let bare = trailing(self.tokens, range.0, range.1)
            .filter(|(_, at)| *at > range.0)
            .map(|(number, at)| Bare {
                text: slice(self.text, self.span((range.0, at))),
                number,
            });
        Name {
            text: slice(self.text, span),
            span,
            bare,
        }
    }

    fn mention(&self, mut draft: Draft) -> Result<Mention, Reason> {
        let mut intent = resolve(&draft.marks)?;
        // «поставь Фрирен девять»: оценка оказалась на конце названия
        if intent.wants_rating
            && let Some(name) = draft.names.last_mut()
            && let Some((number, at)) = trailing(self.tokens, name.0, name.1)
            && at > name.0
        {
            name.1 = at;
            intent.rating = Some(Rating::Set(number.value));
            (intent.pending, intent.row) = (false, None);
        }
        let silent = !intent.acts() && !intent.narrows() && draft.names.is_empty();
        let unrated = intent.wants_rating && !intent.changes();
        if silent || unrated || intent.pending {
            return Err(Reason::Unclear);
        }
        Ok(Mention {
            span: self.span(draft.range),
            readings: groupings(&draft.names)
                .into_iter()
                .map(|group| group.into_iter().map(|r| self.name(r)).collect())
                .collect(),
            season: intent.season,
            part: intent.part,
            year: intent.year,
            steps: intent.steps,
            status: intent.status,
            rating: intent.rating,
            row: intent.row,
            number: intent.number,
        })
    }
}

/// Куски для проверки на полное название, включая названия со знаком или союзом внутри («Клинок, рассекающий демонов до конца»).
fn wider(clauses: &[Clause]) -> Vec<Range> {
    let inside = clauses.iter().flat_map(|c| c.wider.iter().copied());
    let across = clauses.windows(2).filter_map(|w| {
        let (a, b) = (w[0].name?, w[1].name?);
        let near = w[0].name_last && w[1].lead == 0 && w[1].link != Link::Stop;
        near.then_some((a.0, b.1))
    });
    let mut out: Vec<Range> = Vec::new();
    for range in inside.chain(across) {
        if !out.contains(&range) {
            out.push(range);
        }
    }
    out
}

pub fn assemble(text: &str, tokens: &[Token], clauses: Vec<Clause>, lang: Lang) -> Parsed {
    let source = Source { text, tokens, lang };
    let wider = wider(&clauses)
        .into_iter()
        .map(|r| source.name(r))
        .collect();
    let mut control = None;
    let clauses = clauses
        .into_iter()
        .filter(|c| {
            let (start, end) = c.range;
            let words = start + usize::from(c.link == Link::And);
            if words < end && is_save(&tokens[words..end], lang) {
                control = Some(Control::Save);
                return false;
            }
            c.refused.is_some() || c.name.is_some() || !c.marks.is_empty()
        })
        .collect();
    let mut work = Assembler {
        clauses,
        drafts: Vec::new(),
        open: false,
        refused: Vec::new(),
    };
    work.run();
    let mut parsed = Parsed {
        control,
        wider,
        ..Parsed::default()
    };
    let mut refused = work.refused;
    for draft in work.drafts {
        let range = draft.range;
        match source.mention(draft) {
            Ok(mention) => parsed.mentions.push(mention),
            Err(reason) => refused.push((reason, range)),
        }
    }
    refused.sort_by_key(|(_, range)| *range);
    parsed.unparsed = refused
        .into_iter()
        .map(|(reason, range)| Unparsed {
            reason,
            span: source.span(range),
        })
        .collect();
    parsed
}
