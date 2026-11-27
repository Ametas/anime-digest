//! Правила записи дневника: чистая функция без БД. Транзакция в `entries` берёт запись под `FOR UPDATE`, вызывает
//! [`apply`] и сохраняет результат, поэтому параллельные изменения выстраиваются в очередь и не теряются.
//!
//! * прогресс 0 ≤ p ≤ потолок ([`TitleFacts::ceiling`]);
//! * `planned` + рост прогресса → `watching`, `started_at`;
//! * прогресс = последняя серия → `completed`, `finished_at`, `completed_now`;
//! * ручной `completed` → прогресс на максимум;
//! * `completed` с уменьшенным прогрессом → `watching` (иначе запись противоречит себе);
//! * возврат в `planned` обнуляет прогресс, оценку и даты (в «планах» ещё не смотрели);
//! * оценка 1..10, но не у `planned`; заметка до 1000 символов (пустая = нет);
//! * явный `status` в запросе сильнее автоматики.
//!
//! Повтор того же запроса даёт то же состояние ([`Outcome::changed`] ложно): нет изменений — нет записи и событий.

use chrono::{DateTime, Utc};

use super::Status;
use crate::{error::ApiError, services::catalog::visibility::TitleFacts};

pub const MAX_NOTE_CHARS: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct EntryState {
    pub status: Status,
    pub progress: i32,
    pub rating: Option<i16>,
    pub note: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

impl EntryState {
    /// Состояние несуществующей записи: от него считается создание.
    pub fn blank() -> Self {
        Self {
            status: Status::Planned,
            progress: 0,
            rating: None,
            note: None,
            started_at: None,
            finished_at: None,
        }
    }
}

/// Запрошенные изменения. Для `rating` и `note`: `None` — не менять, `Some(None)` — очистить.
#[derive(Debug, Clone, Default)]
pub struct Patch {
    pub status: Option<Status>,
    pub progress: Option<i32>,
    pub rating: Option<Option<i16>>,
    pub note: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleError {
    ProgressNegative,
    ProgressAboveCeiling { max: i32 },
    RatingRange,
    RatingOnPlanned,
    NoteTooLong,
    PlannedWithProgress,
}

impl From<RuleError> for ApiError {
    fn from(e: RuleError) -> Self {
        ApiError::invalid(match e {
            RuleError::ProgressNegative => "progress cannot be negative".to_string(),
            RuleError::ProgressAboveCeiling { max } => {
                format!("progress cannot exceed {max} (episodes known or already aired)")
            }
            RuleError::RatingRange => "rating must be between 1 and 10".to_string(),
            RuleError::RatingOnPlanned => {
                "a planned title cannot be rated: change the status first".to_string()
            }
            RuleError::NoteTooLong => format!("note is limited to {MAX_NOTE_CHARS} characters"),
            RuleError::PlannedWithProgress => {
                "a planned title has no progress: choose another status".to_string()
            }
        })
    }
}

/// Что изменилось (для журнала и событий).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Changes {
    pub status: Option<(Status, Status)>,
    pub progress: Option<(i32, i32)>,
    pub rating: Option<(Option<i16>, Option<i16>)>,
    pub note: bool,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.status.is_none() && self.progress.is_none() && self.rating.is_none() && !self.note
    }
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub state: EntryState,
    pub changes: Changes,
    /// Запись только что перешла в `completed`.
    pub completed_now: bool,
    /// Состояние отличается от прежнего (в том числе датами): есть что сохранять.
    pub changed: bool,
}

pub fn apply(
    prev: &EntryState,
    patch: &Patch,
    facts: &TitleFacts,
    now: DateTime<Utc>,
) -> Result<Outcome, RuleError> {
    let ceiling = facts.ceiling();
    if let Some(p) = patch.progress {
        if p < 0 {
            return Err(RuleError::ProgressNegative);
        }
        if let Some(max) = ceiling
            && p > max
        {
            return Err(RuleError::ProgressAboveCeiling { max });
        }
    }
    if let Some(Some(r)) = patch.rating
        && !(1..=10).contains(&r)
    {
        return Err(RuleError::RatingRange);
    }
    let note = match &patch.note {
        None => prev.note.clone(),
        Some(None) => None,
        Some(Some(text)) => {
            let text = text.trim();
            if text.chars().count() > MAX_NOTE_CHARS {
                return Err(RuleError::NoteTooLong);
            }
            (!text.is_empty()).then(|| text.to_string())
        }
    };

    let mut status = prev.status;
    let mut progress = patch.progress.unwrap_or(prev.progress);
    let mut started = prev.started_at;
    let mut finished = prev.finished_at;

    match patch.status {
        Some(Status::Planned) => {
            status = Status::Planned;
            if prev.status != Status::Planned {
                // «обратно в планы»: прогресс, оценка и даты сбрасываются
                progress = 0;
                started = None;
                finished = None;
            }
        }
        Some(Status::Completed) => {
            status = Status::Completed;
            if let Some(max) = ceiling {
                progress = max;
            }
            started = started.or(Some(now));
            if prev.status != Status::Completed || finished.is_none() {
                finished = Some(now);
            }
        }
        Some(other) => {
            status = other;
            if prev.status == Status::Completed {
                finished = None;
            }
        }
        None => {
            if progress > prev.progress && prev.status == Status::Planned {
                status = Status::Watching;
            }
            if let Some(last) = facts.last_episode()
                && progress == last
                && status != Status::Completed
            {
                status = Status::Completed;
                started = started.or(Some(now));
                finished = Some(now);
            } else if prev.status == Status::Completed && progress < prev.progress {
                status = Status::Watching;
                finished = None;
            }
        }
    }
    if progress > 0 || status == Status::Watching {
        started = started.or(Some(now));
    }

    let mut rating = match patch.rating {
        Some(r) => r,
        None => prev.rating,
    };
    if status == Status::Planned {
        if patch.progress.is_some_and(|p| p > 0) {
            return Err(RuleError::PlannedWithProgress);
        }
        if matches!(patch.rating, Some(Some(_))) {
            return Err(RuleError::RatingOnPlanned);
        }
        progress = 0;
        rating = None;
    }

    let state = EntryState {
        status,
        progress,
        rating,
        note,
        started_at: started,
        finished_at: finished,
    };
    let changes = Changes {
        status: (state.status != prev.status).then_some((prev.status, state.status)),
        progress: (state.progress != prev.progress).then_some((prev.progress, state.progress)),
        rating: (state.rating != prev.rating).then_some((prev.rating, state.rating)),
        note: state.note != prev.note,
    };
    Ok(Outcome {
        completed_now: prev.status != Status::Completed && state.status == Status::Completed,
        changed: state != *prev,
        state,
        changes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(total: Option<i32>, aired: i32, status: &str) -> TitleFacts {
        TitleFacts {
            id: 1,
            episodes_total: total,
            episodes_aired: aired,
            release_status: status.into(),
        }
    }

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-03-01T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn progress(p: i32) -> Patch {
        Patch {
            progress: Some(p),
            ..Patch::default()
        }
    }

    fn status(s: Status) -> Patch {
        Patch {
            status: Some(s),
            ..Patch::default()
        }
    }

    fn watching(p: i32) -> EntryState {
        EntryState {
            status: Status::Watching,
            progress: p,
            started_at: Some(now()),
            ..EntryState::blank()
        }
    }

    #[test]
    fn ceiling_follows_known_total_aired_and_announcements() {
        assert_eq!(facts(Some(12), 12, "released").ceiling(), Some(12));
        assert_eq!(
            facts(Some(12), 5, "ongoing").ceiling(),
            Some(5),
            "невышедшее не посмотреть"
        );
        assert_eq!(
            facts(None, 1180, "ongoing").ceiling(),
            Some(1180),
            "число серий неизвестно"
        );
        assert_eq!(facts(Some(12), 0, "anons").ceiling(), Some(0));
        assert_eq!(
            facts(None, 0, "released").ceiling(),
            None,
            "ничего не известно"
        );
        assert_eq!(
            facts(Some(12), 0, "ongoing").ceiling(),
            Some(12),
            "данные о вышедших ещё не пришли"
        );
    }

    #[test]
    fn first_progress_moves_planned_to_watching_and_sets_started() {
        let o = apply(
            &EntryState::blank(),
            &progress(1),
            &facts(Some(12), 12, "released"),
            now(),
        )
        .unwrap();
        assert_eq!(o.state.status, Status::Watching);
        assert_eq!(o.state.started_at, Some(now()));
        assert!(!o.completed_now);
        assert_eq!(o.changes.status, Some((Status::Planned, Status::Watching)));
        assert_eq!(o.changes.progress, Some((0, 1)));
    }

    #[test]
    fn reaching_the_last_episode_completes_once() {
        let f = facts(Some(12), 12, "released");
        let o = apply(&watching(11), &progress(12), &f, now()).unwrap();
        assert_eq!(o.state.status, Status::Completed);
        assert_eq!(o.state.finished_at, Some(now()));
        assert!(o.completed_now);
        // повтор того же запроса: ничего не меняется, повторного завершения нет
        let again = apply(&o.state, &progress(12), &f, now()).unwrap();
        assert!(!again.changed && !again.completed_now && again.changes.is_empty());
    }

    #[test]
    fn first_progress_straight_to_the_last_episode_completes_a_one_episode_title() {
        let o = apply(
            &EntryState::blank(),
            &progress(1),
            &facts(Some(1), 1, "released"),
            now(),
        )
        .unwrap();
        assert_eq!(o.state.status, Status::Completed);
        assert_eq!(o.state.started_at, Some(now()));
        assert!(o.completed_now);
    }

    #[test]
    fn ongoing_with_unknown_total_never_completes_by_progress() {
        let f = facts(None, 100, "ongoing");
        let o = apply(&watching(99), &progress(100), &f, now()).unwrap();
        assert_eq!(o.state.status, Status::Watching);
        assert_eq!(
            apply(&watching(99), &progress(101), &f, now()).unwrap_err(),
            RuleError::ProgressAboveCeiling { max: 100 }
        );
    }

    #[test]
    fn progress_cannot_exceed_the_known_number_of_episodes() {
        let f = facts(Some(12), 12, "released");
        assert_eq!(
            apply(&watching(1), &progress(13), &f, now()).unwrap_err(),
            RuleError::ProgressAboveCeiling { max: 12 }
        );
        assert_eq!(
            apply(&watching(1), &progress(-1), &f, now()).unwrap_err(),
            RuleError::ProgressNegative
        );
        // идущий тайтл: потолок — вышедшие серии
        let ongoing = facts(Some(24), 6, "ongoing");
        assert!(apply(&watching(1), &progress(6), &ongoing, now()).is_ok());
        assert!(apply(&watching(1), &progress(7), &ongoing, now()).is_err());
    }

    #[test]
    fn manual_completed_sets_progress_to_the_maximum() {
        let o = apply(
            &watching(3),
            &status(Status::Completed),
            &facts(Some(12), 12, "released"),
            now(),
        )
        .unwrap();
        assert_eq!((o.state.status, o.state.progress), (Status::Completed, 12));
        assert!(o.completed_now && o.state.finished_at.is_some());
        // ongoing: максимум = вышедшие
        let o = apply(
            &watching(1),
            &status(Status::Completed),
            &facts(None, 40, "ongoing"),
            now(),
        )
        .unwrap();
        assert_eq!(o.state.progress, 40);
        // потолка нет: прогресс остаётся как есть
        let o = apply(
            &watching(3),
            &status(Status::Completed),
            &facts(None, 0, "released"),
            now(),
        )
        .unwrap();
        assert_eq!(o.state.progress, 3);
    }

    #[test]
    fn explicit_status_beats_automation() {
        let f = facts(Some(12), 12, "released");
        // dropped на последней серии остаётся dropped
        let o = apply(
            &watching(5),
            &Patch {
                status: Some(Status::Dropped),
                progress: Some(12),
                ..Patch::default()
            },
            &f,
            now(),
        )
        .unwrap();
        assert_eq!(o.state.status, Status::Dropped);
        assert!(!o.completed_now);
    }

    #[test]
    fn lowering_progress_of_a_completed_entry_returns_it_to_watching() {
        let f = facts(Some(12), 12, "released");
        let done = apply(&watching(11), &progress(12), &f, now())
            .unwrap()
            .state;
        let o = apply(&done, &progress(11), &f, now()).unwrap();
        assert_eq!(o.state.status, Status::Watching);
        assert_eq!(o.state.finished_at, None);
        assert!(!o.completed_now);
    }

    #[test]
    fn leaving_completed_clears_finished_at() {
        let f = facts(Some(12), 12, "released");
        let done = apply(&watching(11), &progress(12), &f, now())
            .unwrap()
            .state;
        let o = apply(&done, &status(Status::OnHold), &f, now()).unwrap();
        assert_eq!(
            (o.state.status, o.state.finished_at),
            (Status::OnHold, None)
        );
        assert_eq!(o.state.progress, 12, "прогресс сохраняется");
    }

    #[test]
    fn rating_bounds_and_planned_restriction() {
        let f = facts(Some(12), 12, "released");
        let rate = |r| Patch {
            rating: Some(Some(r)),
            ..Patch::default()
        };
        assert_eq!(
            apply(&watching(1), &rate(0), &f, now()).unwrap_err(),
            RuleError::RatingRange
        );
        assert_eq!(
            apply(&watching(1), &rate(11), &f, now()).unwrap_err(),
            RuleError::RatingRange
        );
        assert_eq!(
            apply(&watching(1), &rate(1), &f, now())
                .unwrap()
                .state
                .rating,
            Some(1)
        );
        assert_eq!(
            apply(&watching(1), &rate(10), &f, now())
                .unwrap()
                .state
                .rating,
            Some(10)
        );
        assert_eq!(
            apply(&EntryState::blank(), &rate(5), &f, now()).unwrap_err(),
            RuleError::RatingOnPlanned
        );
        // снятие оценки
        let rated = apply(&watching(1), &rate(7), &f, now()).unwrap().state;
        let o = apply(
            &rated,
            &Patch {
                rating: Some(None),
                ..Patch::default()
            },
            &f,
            now(),
        )
        .unwrap();
        assert_eq!(o.state.rating, None);
        assert_eq!(o.changes.rating, Some((Some(7), None)));
    }

    #[test]
    fn rating_together_with_the_first_status_change_is_accepted() {
        let f = facts(Some(12), 12, "released");
        let p = Patch {
            status: Some(Status::Completed),
            rating: Some(Some(9)),
            ..Patch::default()
        };
        let o = apply(&EntryState::blank(), &p, &f, now()).unwrap();
        assert_eq!(
            (o.state.status, o.state.rating),
            (Status::Completed, Some(9))
        );
    }

    #[test]
    fn back_to_planned_resets_progress_rating_and_dates() {
        let f = facts(Some(12), 12, "released");
        let mut s = watching(5);
        s.rating = Some(8);
        let o = apply(&s, &status(Status::Planned), &f, now()).unwrap();
        assert_eq!(
            (
                o.state.status,
                o.state.progress,
                o.state.rating,
                o.state.started_at
            ),
            (Status::Planned, 0, None, None)
        );
        // а вместе с прогрессом или оценкой это противоречие
        let bad = Patch {
            status: Some(Status::Planned),
            progress: Some(3),
            ..Patch::default()
        };
        assert_eq!(
            apply(&s, &bad, &f, now()).unwrap_err(),
            RuleError::PlannedWithProgress
        );
        let bad = Patch {
            status: Some(Status::Planned),
            rating: Some(Some(3)),
            ..Patch::default()
        };
        assert_eq!(
            apply(&s, &bad, &f, now()).unwrap_err(),
            RuleError::RatingOnPlanned
        );
    }

    #[test]
    fn note_is_trimmed_limited_and_clearable() {
        let f = facts(Some(12), 12, "released");
        let note = |t: &str| Patch {
            note: Some(Some(t.into())),
            ..Patch::default()
        };
        let o = apply(&watching(1), &note("  интересно  "), &f, now()).unwrap();
        assert_eq!(o.state.note.as_deref(), Some("интересно"));
        assert!(o.changes.note);
        assert_eq!(
            apply(&watching(1), &note(&"я".repeat(1000)), &f, now())
                .unwrap()
                .state
                .note
                .unwrap()
                .chars()
                .count(),
            1000
        );
        assert_eq!(
            apply(&watching(1), &note(&"я".repeat(1001)), &f, now()).unwrap_err(),
            RuleError::NoteTooLong
        );
        assert_eq!(
            apply(&watching(1), &note("   "), &f, now())
                .unwrap()
                .state
                .note,
            None
        );
        let mut s = watching(1);
        s.note = Some("x".into());
        let o = apply(
            &s,
            &Patch {
                note: Some(None),
                ..Patch::default()
            },
            &f,
            now(),
        )
        .unwrap();
        assert_eq!(o.state.note, None);
    }

    #[test]
    fn an_empty_patch_changes_nothing() {
        let f = facts(Some(12), 12, "released");
        let s = watching(4);
        let o = apply(&s, &Patch::default(), &f, now()).unwrap();
        assert!(!o.changed && o.changes.is_empty() && !o.completed_now);
        assert_eq!(o.state, s);
    }

    #[test]
    fn announced_titles_cannot_be_progressed() {
        let f = facts(Some(12), 0, "anons");
        assert!(apply(&EntryState::blank(), &progress(1), &f, now()).is_err());
        assert!(apply(&EntryState::blank(), &status(Status::Planned), &f, now()).is_ok());
    }
}
