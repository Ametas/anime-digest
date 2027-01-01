//! Намерение из набора выражений, сказанных об одном тайтле.

use anime_core::diary::Status;

use crate::{Number, Rating, Reason, RowAction, Steps, marks::Mark};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Intent {
    pub steps: Option<Steps>,
    pub status: Option<Status>,
    pub rating: Option<Rating>,
    pub row: Option<RowAction>,
    pub number: Option<Number>,
    pub season: Option<i32>,
    pub part: Option<i32>,
    pub year: Option<i32>,
    /// Сказано не всё: «поставь» или «оценка» без числа, «серия» без глагола.
    pub pending: bool,
    /// Ждём именно оценку: ею может быть число на конце названия («поставь Фрирен девять»).
    pub wants_rating: bool,
}

impl Intent {
    /// Есть что менять в записи.
    pub fn changes(&self) -> bool {
        self.steps.is_some()
            || self.status.is_some()
            || self.rating.is_some()
            || self.number.is_some()
    }

    pub fn acts(&self) -> bool {
        self.changes() || self.row.is_some()
    }

    /// Уточняет, какой именно тайтл франшизы.
    pub fn narrows(&self) -> bool {
        self.season.is_some() || self.part.is_some() || self.year.is_some()
    }
}

/// Записать значение; другое значение на том же месте — противоречие.
fn put<T: PartialEq>(slot: &mut Option<T>, value: T) -> Result<(), Reason> {
    match slot {
        Some(old) if *old != value => Err(Reason::Unknown),
        _ => {
            *slot = Some(value);
            Ok(())
        }
    }
}

fn steps(marks: &[Mark], said: Option<Steps>) -> Option<Steps> {
    let has = |mark| marks.contains(&mark);
    let watched = has(Mark::Soft(Status::Completed)) || has(Mark::Seen);
    let less = has(Mark::Clear) || has(Mark::Delete);
    match said {
        None if has(Mark::Series) && less => Some(Steps::Delta(-1)),
        None if has(Mark::Series) && (watched || has(Mark::More) || has(Mark::Add)) => {
            Some(Steps::Delta(1))
        }
        Some(Steps::Count(n)) if less => Some(Steps::Delta(-n)),
        Some(Steps::Count(n)) if has(Mark::More) || has(Mark::Add) => Some(Steps::Delta(n)),
        Some(Steps::Count(n)) if has(Mark::Set) => Some(Steps::Progress(n)),
        said => said,
    }
}

/// `Err` — выражения противоречат друг другу или просят то, чего мы не делаем.
pub fn resolve(marks: &[Mark]) -> Result<Intent, Reason> {
    let has = |mark| marks.contains(&mark);
    let mut intent = Intent::default();
    let (mut said, mut rating, mut hard, mut soft) = (None, None, None, None);
    for mark in marks {
        match *mark {
            Mark::Steps(Steps::Delta(0) | Steps::Progress(0) | Steps::Count(0)) => {
                return Err(Reason::Unknown);
            }
            Mark::Steps(v) => put(&mut said, v)?,
            Mark::Rating { value, .. } => put(&mut rating, value)?,
            Mark::Hard(v) => put(&mut hard, v)?,
            Mark::Soft(v) => {
                // «начал и посмотрел пять серий»: глаголы не спорят, пока сказана серия
                if soft.is_some_and(|old| old != v) && said.is_none() {
                    intent.pending = true;
                }
                soft = Some(v);
            }
            Mark::Season(v) => put(&mut intent.season, v)?,
            Mark::Part(v) => put(&mut intent.part, v)?,
            Mark::Year(v) => put(&mut intent.year, v)?,
            Mark::Number(v) => put(&mut intent.number, v)?,
            Mark::Refuse(reason) => return Err(reason),
            Mark::Negation => return Err(Reason::Negated),
            _ => {}
        }
    }
    let removes = has(Mark::Clear) || has(Mark::Delete);
    intent.steps = steps(marks, said);
    if intent.steps.is_some() {
        intent.pending = false;
    }
    // «до конца» и номер серии вместе не бывают
    if hard == Some(Status::Completed) && intent.steps.is_some() {
        return Err(Reason::Unknown);
    }
    intent.status = hard.or(soft.filter(|_| intent.steps.is_none()));
    let wanted = has(Mark::Set) || has(Mark::RatingNoun);
    if removes && (has(Mark::RatingNoun) || rating.is_some()) {
        intent.rating = Some(Rating::Clear);
    } else {
        // «поставь», а число отдельно: «поставь ему девять»
        if wanted && rating.is_none() && intent.steps.is_none() {
            rating = intent.number.take().map(|n| n.value);
        }
        intent.rating = rating.map(Rating::Set);
        intent.wants_rating =
            wanted && rating.is_none() && intent.steps.is_none() && hard.is_none();
        let noun = has(Mark::RatingNoun) && rating.is_none();
        let series = has(Mark::Series) && intent.steps.is_none();
        intent.pending |= noun || series;
        if removes && intent.steps.is_none() {
            if has(Mark::Delete) || has(Mark::FromDiary) {
                return Err(Reason::Delete);
            }
            if intent.changes() {
                return Err(Reason::Unknown);
            }
            intent.row = Some(RowAction::Exclude);
        }
    }
    if has(Mark::FromDiary) && !removes {
        return Err(Reason::Unknown);
    }
    if has(Mark::Restore) && !intent.changes() {
        intent.row = Some(RowAction::Restore);
    }
    Ok(intent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verb_gives_way_to_the_episode() {
        let got = resolve(&[
            Mark::Soft(Status::Completed),
            Mark::Steps(Steps::Progress(5)),
        ])
        .unwrap();
        assert_eq!((got.steps, got.status), (Some(Steps::Progress(5)), None));
        let end = [
            Mark::Hard(Status::Completed),
            Mark::Steps(Steps::Progress(5)),
        ];
        assert_eq!(resolve(&end), Err(Reason::Unknown));
    }

    #[test]
    fn contradictions_and_zero_are_not_guessed() {
        for marks in [
            [Mark::Hard(Status::Planned), Mark::Hard(Status::Dropped)],
            [Mark::Steps(Steps::Delta(1)), Mark::Steps(Steps::Delta(2))],
            [Mark::Steps(Steps::Count(0)), Mark::Verb],
        ] {
            assert_eq!(resolve(&marks), Err(Reason::Unknown), "{marks:?}");
        }
    }
}
