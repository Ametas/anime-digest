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
//! * у манги прогресс — главы, а тома отмечаются отдельно и из глав не выводятся; последняя глава или последний том закончившейся манги
//!   завершают запись, и второй счётчик становится полным;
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
    /// Прочитано томов (у аниме всегда 0).
    pub volumes: i32,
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
            volumes: 0,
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
    pub volumes: Option<i32>,
    pub rating: Option<Option<i16>>,
    pub note: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleError {
    ProgressNegative,
    ProgressAboveCeiling { max: i32 },
    VolumesNegative,
    VolumesAboveCeiling { max: i32 },
    VolumesOfAnime,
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
            RuleError::VolumesNegative => "volumes cannot be negative".to_string(),
            RuleError::VolumesAboveCeiling { max } => {
                format!("volumes cannot exceed {max}")
            }
            RuleError::VolumesOfAnime => "only manga has volumes".to_string(),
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
    pub volumes: Option<(i32, i32)>,
    pub rating: Option<(Option<i16>, Option<i16>)>,
    pub note: bool,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.status.is_none()
            && self.progress.is_none()
            && self.volumes.is_none()
            && self.rating.is_none()
            && !self.note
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

fn check_volumes(patch: &Patch, facts: &TitleFacts) -> Result<(), RuleError> {
    match (patch.volumes, facts.last_volume()) {
        (None, _) => Ok(()),
        (Some(_), _) if facts.media().is_anime() => Err(RuleError::VolumesOfAnime),
        (Some(v), _) if v < 0 => Err(RuleError::VolumesNegative),
        (Some(v), Some(max)) if v > max => Err(RuleError::VolumesAboveCeiling { max }),
        _ => Ok(()),
    }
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
    check_volumes(patch, facts)?;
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
    let mut volumes = patch.volumes.unwrap_or(prev.volumes);
    let mut started = prev.started_at;
    let mut finished = prev.finished_at;

    match patch.status {
        Some(Status::Planned) => {
            status = Status::Planned;
            if prev.status != Status::Planned {
                // «обратно в планы»: прогресс, оценка и даты сбрасываются
                progress = 0;
                volumes = 0;
                started = None;
                finished = None;
            }
        }
        Some(Status::Completed) => {
            status = Status::Completed;
            progress = ceiling.unwrap_or(progress);
            volumes = facts.last_volume().unwrap_or(volumes);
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
            let grew = progress > prev.progress || volumes > prev.volumes;
            if grew && prev.status == Status::Planned {
                status = Status::Watching;
            }
            let (last, last_volume) = (facts.last_episode(), facts.last_volume());
            // том засчитываем, только когда его отметили сейчас: иначе запись, где главы убавили, завершалась бы снова сама
            let read_all =
                last == Some(progress) || (volumes > prev.volumes && last_volume == Some(volumes));
            if read_all && status != Status::Completed {
                progress = last.unwrap_or(progress);
                volumes = last_volume.unwrap_or(volumes);
                status = Status::Completed;
                started = started.or(Some(now));
                finished = Some(now);
            } else if prev.status == Status::Completed
                && (progress < prev.progress || volumes < prev.volumes)
            {
                status = Status::Watching;
                finished = None;
            }
        }
    }
    if progress > 0 || volumes > 0 || status == Status::Watching {
        started = started.or(Some(now));
    }

    let mut rating = match patch.rating {
        Some(r) => r,
        None => prev.rating,
    };
    if status == Status::Planned {
        if patch.progress.is_some_and(|p| p > 0) || patch.volumes.is_some_and(|v| v > 0) {
            return Err(RuleError::PlannedWithProgress);
        }
        if matches!(patch.rating, Some(Some(_))) {
            return Err(RuleError::RatingOnPlanned);
        }
        progress = 0;
        volumes = 0;
        rating = None;
    }

    let state = EntryState {
        status,
        progress,
        volumes,
        rating,
        note,
        started_at: started,
        finished_at: finished,
    };
    let changes = Changes {
        status: (state.status != prev.status).then_some((prev.status, state.status)),
        progress: (state.progress != prev.progress).then_some((prev.progress, state.progress)),
        volumes: (state.volumes != prev.volumes).then_some((prev.volumes, state.volumes)),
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
            ..Default::default()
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

    fn manga(status: &str, chapters: Option<i32>, volumes: Option<i32>) -> TitleFacts {
        TitleFacts {
            id: 2,
            media_type: "manga".into(),
            chapters_total: chapters,
            volumes_total: volumes,
            release_status: status.into(),
            ..Default::default()
        }
    }

    fn volumes(v: i32) -> Patch {
        Patch {
            volumes: Some(v),
            ..Patch::default()
        }
    }

    #[test]
    fn chapters_of_an_ongoing_manga_are_not_limited_and_do_not_complete_it() {
        let berserk = manga("ongoing", None, None);
        let o = apply(&EntryState::blank(), &progress(386), &berserk, now()).unwrap();
        assert_eq!((o.state.status, o.state.progress), (Status::Watching, 386));
        assert_eq!(o.state.volumes, 0, "том из главы не выводится");
        let o = apply(&o.state, &volumes(43), &berserk, now()).unwrap();
        assert_eq!((o.state.status, o.state.volumes), (Status::Watching, 43));
        assert_eq!(o.changes.volumes, Some((0, 43)));
        assert_eq!(o.changes.progress, None);
    }

    #[test]
    fn the_last_chapter_or_the_last_volume_completes_a_finished_manga() {
        let done = manga("released", Some(201), Some(15));
        for last in [progress(201), volumes(15)] {
            let o = apply(&watching(10), &last, &done, now()).unwrap();
            assert!(o.completed_now);
            assert_eq!((o.state.progress, o.state.volumes), (201, 15));
        }
        // убавил главы — снова читает, и следующая глава не завершает запись из-за старых томов
        let read = apply(&watching(10), &volumes(15), &done, now()).unwrap();
        let back = apply(&read.state, &progress(100), &done, now()).unwrap();
        assert_eq!(back.state.status, Status::Watching);
        let next = apply(&back.state, &progress(101), &done, now()).unwrap();
        assert_eq!(
            (next.state.status, next.state.progress),
            (Status::Watching, 101)
        );
    }

    #[test]
    fn volumes_are_checked_and_reset() {
        let done = manga("released", Some(201), Some(15));
        let err = |p: Patch, f: &TitleFacts| apply(&watching(1), &p, f, now()).unwrap_err();
        assert_eq!(
            err(volumes(16), &done),
            RuleError::VolumesAboveCeiling { max: 15 }
        );
        assert_eq!(err(volumes(-1), &done), RuleError::VolumesNegative);
        assert_eq!(
            err(volumes(1), &facts(Some(12), 12, "released")),
            RuleError::VolumesOfAnime
        );
        let o = apply(&watching(1), &volumes(3), &done, now()).unwrap();
        let o = apply(&o.state, &status(Status::Planned), &done, now()).unwrap();
        assert_eq!((o.state.progress, o.state.volumes), (0, 0));
        let o = apply(&EntryState::blank(), &volumes(1), &done, now()).unwrap();
        assert_eq!(
            (o.state.status, o.state.started_at),
            (Status::Watching, Some(now()))
        );
    }
}
