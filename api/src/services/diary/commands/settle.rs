//! Черновик → ответ: каждая строка пересчитывается от настоящей записи теми же правилами, что и сохранение (`rules::apply`).

use anime_commands::Steps;
use chrono::{DateTime, Utc};

use super::{
    super::{
        Status, entries,
        rules::{self, EntryState, Patch, RuleError},
    },
    choose::TitleOption,
    contract::{
        CommandAction as Action, CommandChange as Change, CommandChoice as Ask,
        CommandIssue as Issue, CommandPatch, CommandPreview, CommandQuestion,
        CommandQuestionCode as Code, CommandRow, CommandValues,
    },
    draft::{Base, Draft, Item, Want, What, show_id},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            source_add::{self, SourceCard},
            visibility::{self, TitleFacts},
        },
        providers::MediaType,
    },
};

enum Shown {
    Row(Box<CommandRow>),
    Question(CommandQuestion),
}

/// Запись и сведения, от которых считается строка.
struct Ground {
    title: TitleOption,
    facts: TitleFacts,
    entry: Option<(EntryState, DateTime<Utc>)>,
}

impl From<RuleError> for Issue {
    fn from(e: RuleError) -> Self {
        match e {
            RuleError::ProgressNegative => Issue::ProgressNegative,
            RuleError::RatingRange => Issue::RatingRange,
            RuleError::RatingOnPlanned => Issue::RatingOnPlanned,
            RuleError::PlannedWithProgress => Issue::PlannedWithProgress,
            // томов и заметок в командах нет
            RuleError::ProgressAboveCeiling { .. }
            | RuleError::VolumesNegative
            | RuleError::VolumesAboveCeiling { .. }
            | RuleError::VolumesOfAnime
            | RuleError::NoteTooLong => Issue::ProgressAboveCeiling,
        }
    }
}

fn values(s: &EntryState) -> CommandValues {
    CommandValues {
        progress: s.progress,
        status: s.status,
        rating: s.rating,
    }
}

fn question(id: u32, code: Code, want: &Want) -> CommandQuestion {
    CommandQuestion {
        id: show_id(id),
        code,
        query: None,
        intent: want.intent(),
        value: None,
        options: Vec::new(),
        choices: Vec::new(),
        rows: Vec::new(),
        more: false,
    }
}

impl Draft<'_> {
    pub async fn settle(mut self) -> Result<CommandPreview, ApiError> {
        self.read_sources().await?;
        self.join_same();
        let items = std::mem::take(&mut self.items);
        let mut out = CommandPreview {
            unparsed: std::mem::take(&mut self.unparsed),
            notice: self.notice,
            ..CommandPreview::default()
        };
        for item in items {
            match self.show(item).await? {
                Shown::Row(row) => out.rows.push(*row),
                Shown::Question(q) => out.questions.push(q),
            }
        }
        Ok(out)
    }

    /// Записи источников читаем заранее: тайтл уже может быть в каталоге, тогда это обычная строка.
    async fn read_sources(&mut self) -> Result<(), ApiError> {
        for item in &mut self.items {
            let What::Source {
                source,
                external_id,
                card,
            } = &mut item.what
            else {
                continue;
            };
            let found = source_add::card(
                self.state,
                self.user_id,
                source,
                MediaType::Anime,
                external_id,
            )
            .await;
            match found {
                Ok(found) => match found.title_id {
                    Some(id) => item.what = What::Title(id),
                    None if found.can_add => *card = Some(Box::new(found)),
                    None => item.what = What::NotFound { query: None },
                },
                Err(ApiError::NotFound(_)) => item.what = What::NotFound { query: None },
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    async fn show(&mut self, item: Item) -> Result<Shown, ApiError> {
        let (id, want) = (item.id, &item.want);
        Ok(Shown::Question(match &item.what {
            What::Title(title_id) => return self.title(*title_id, item).await,
            What::Source { card, .. } => match card {
                Some(card) => return Ok(Shown::Row(Box::new(from_source(card, &item)))),
                None => question(id, Code::NotFound, want),
            },
            What::Options {
                question: code,
                query,
                ids,
                more,
            } => {
                let options = self.finder.describe(ids).await?;
                // пока вопрос был открыт, варианты могли скрыть
                let code = match options.is_empty() {
                    true => Code::NotFound,
                    false => code.code(),
                };
                CommandQuestion {
                    query: Some(query.clone()),
                    value: want.number,
                    options,
                    more: *more,
                    ..question(id, code, want)
                }
            }
            What::NotFound { query } => CommandQuestion {
                query: query.clone(),
                value: want.number,
                ..question(id, Code::NotFound, want)
            },
            What::Rows(rows) => {
                let only_rating = Want {
                    rating: None,
                    ..want.clone()
                }
                .is_empty();
                let rows = rows.iter().map(|r| show_id(*r)).collect();
                match want.rating {
                    Some(Some(rating)) if only_rating => CommandQuestion {
                        value: Some(rating),
                        rows,
                        ..question(id, Code::RatingTarget, &Want::default())
                    },
                    _ => CommandQuestion {
                        rows,
                        ..question(id, Code::RowTarget, want)
                    },
                }
            }
        }))
    }

    async fn ground(&mut self, title_id: i64) -> Result<Option<Ground>, ApiError> {
        let Some(title) = self.finder.describe(&[title_id]).await?.pop() else {
            return Ok(None);
        };
        let mut conn = self.state.db.acquire().await?;
        let facts = match visibility::require_visible(&mut conn, title_id).await {
            Err(ApiError::NotFound(_)) => return Ok(None),
            other => other?,
        };
        let entry = entries::state_of(&mut conn, self.user_id, title_id).await?;
        Ok(Some(Ground {
            title,
            facts,
            entry,
        }))
    }

    async fn title(&mut self, title_id: i64, mut item: Item) -> Result<Shown, ApiError> {
        // скрытый, чужого вида и несуществующий тайтл одинаковы: «не нашёл»
        let Some(ground) = self.ground(title_id).await? else {
            let found = question(item.id, Code::NotFound, &item.want);
            return Ok(Shown::Question(CommandQuestion {
                value: item.want.number,
                ..found
            }));
        };
        let progress = ground.entry.as_ref().map(|(s, _)| s.progress);
        item.want.count(progress);
        Ok(match ask(&item, &ground) {
            Some(q) => Shown::Question(q),
            None => Shown::Row(Box::new(row(item, ground))),
        })
    }
}

/// Чего не хватает, чтобы посчитать строку.
fn ask(item: &Item, ground: &Ground) -> Option<CommandQuestion> {
    let want = &item.want;
    let about = |code, value, choices: &[Ask], rest: Want| CommandQuestion {
        value,
        options: vec![ground.title.clone()],
        choices: choices.to_vec(),
        ..question(item.id, code, &rest)
    };
    let entry = ground.entry.as_ref().map(|(s, _)| s);
    if want.number.is_some() {
        let choices = [Ask::Episode, Ask::Rating];
        return Some(about(
            Code::EpisodeOrRating,
            want.number,
            &choices,
            want.clone(),
        ));
    }
    match want.steps {
        Some(Steps::Count(n)) => {
            let rest = Want {
                steps: None,
                ..want.clone()
            };
            let choices = [Ask::Delta, Ask::Total];
            return Some(about(Code::DeltaOrTotal, Some(n), &choices, rest));
        }
        Some(Steps::Delta(n)) if entry.is_none() && n > 0 => {
            let choices = [Ask::StartZero, Ask::Skip];
            return Some(about(Code::StartFromZero, None, &choices, want.clone()));
        }
        _ => {}
    }
    let done = entry.is_some_and(|s| s.status == Status::Completed);
    if want.status == Some(Status::Completed) && !want.sure_end && !done {
        let (ceiling, last) = (ground.facts.ceiling(), ground.facts.last_episode());
        if last.is_none() || ceiling != last {
            let choices: &[Ask] = match ceiling {
                Some(n) if n > 0 => &[Ask::Aired, Ask::Complete],
                _ => &[Ask::Complete],
            };
            return Some(about(Code::OngoingEnd, None, choices, want.clone()));
        }
    }
    let unseen = entry.is_none_or(|s| s.status == Status::Planned);
    if let Some(Some(rating)) = want.rating
        && unseen
        && want.status.is_none()
        && want.steps.is_none()
    {
        let choices = [Ask::Complete, Ask::StartWatching, Ask::Skip];
        let rest = Want::default();
        return Some(about(Code::RatingNeedsStatus, Some(rating), &choices, rest));
    }
    None
}

/// Абсолютное изменение: относительное число считается от текущей записи.
fn patch_of(want: &Want, now: &EntryState) -> Patch {
    Patch {
        status: want.status,
        progress: match want.steps {
            Some(Steps::Delta(n)) => Some(now.progress.saturating_add(n)),
            Some(Steps::Progress(n) | Steps::Count(n)) => Some(n),
            None => None,
        },
        rating: want
            .rating
            .map(|r| r.map(|n| i16::try_from(n).unwrap_or(i16::MAX))),
        ..Patch::default()
    }
}

/// Менялось ли то, что видел человек. Одна версия ничего не значит: её двигает и заметка.
fn stale(base: Option<&Base>, entry: Option<&(EntryState, DateTime<Utc>)>) -> bool {
    let Some(base) = base else {
        return false;
    };
    if entry.is_some() && base.updated_at == entry.map(|(_, at)| *at) {
        return false;
    }
    base.before != entry.map(|(s, _)| values(s))
}

fn row(item: Item, ground: Ground) -> CommandRow {
    let Ground {
        title,
        facts,
        entry,
    } = ground;
    let blank = EntryState::blank();
    let now = entry.as_ref().map_or(&blank, |(s, _)| s);
    let mut patch = patch_of(&item.want, now);
    let nothing_to_clear = entry.is_none() && patch.rating == Some(None);
    if nothing_to_clear {
        patch.rating = None;
    }
    let only_clear = nothing_to_clear && patch.status.is_none() && patch.progress.is_none();
    let outcome = match only_clear {
        true => Err(Issue::NotInDiary),
        false => rules::apply(now, &patch, &facts, Utc::now()).map_err(Issue::from),
    };
    let issue = match &outcome {
        Err(issue) => Some(*issue),
        Ok(_) => stale(item.base.as_ref(), entry.as_ref()).then_some(Issue::StaleEntry),
    };
    let outcome = outcome.ok();
    let changed = outcome.as_ref().map_or_else(Vec::new, |o| {
        // у новой записи показываем всё, чем она отличается от пустой; сама запись и есть изменение
        let new_status = entry.is_none();
        [
            o.changes.progress.is_some().then_some(Change::Progress),
            (o.changes.status.is_some() || new_status).then_some(Change::Status),
            o.changes.rating.is_some().then_some(Change::Rating),
        ]
        .into_iter()
        .flatten()
        .collect()
    });
    let dates_reset = outcome.as_ref().is_some_and(|o| {
        now.started_at.is_some() && o.state.started_at.is_none()
            || now.finished_at.is_some() && o.state.finished_at.is_none()
    });
    CommandRow {
        id: show_id(item.id),
        action: match entry {
            Some(_) => Action::Patch,
            None => Action::Create,
        },
        title_id: Some(title.title_id),
        source: None,
        external_id: None,
        display_name: title.display_name,
        year: title.year,
        season: title.season,
        part: title.part,
        image_url: title.image_url,
        episodes_total: title.episodes_total,
        ceiling: facts.ceiling(),
        intent: item.want.intent(),
        before: entry.as_ref().map(|(s, _)| values(s)),
        updated_at: entry.as_ref().map(|(_, at)| *at),
        patch: outcome.as_ref().map(|_| CommandPatch {
            progress: patch.progress,
            status: patch.status,
            rating: patch.rating,
        }),
        after: outcome.as_ref().map(|o| values(&o.state)),
        changed,
        dates_reset,
        issue,
        included: item.included,
    }
}

/// Тайтл, которого в каталоге нет: команда добавляет его только в планы, прогресс по неполным данным не угадываем.
fn from_source(card: &SourceCard, item: &Item) -> CommandRow {
    let planned = Want {
        status: Some(Status::Planned),
        sure_end: item.want.sure_end,
        ..Want::default()
    };
    let allowed = item.want == planned;
    CommandRow {
        id: show_id(item.id),
        action: Action::CreateFromSource,
        title_id: None,
        source: Some(card.source.clone()),
        external_id: Some(card.external_id.clone()),
        display_name: card.display_name.clone(),
        year: card.year,
        season: None,
        part: None,
        image_url: card.image_url.clone(),
        episodes_total: card.episodes_total,
        ceiling: None,
        intent: item.want.intent(),
        before: None,
        updated_at: None,
        patch: allowed.then_some(CommandPatch {
            progress: None,
            status: Some(Status::Planned),
            rating: None,
        }),
        after: allowed.then(|| values(&EntryState::blank())),
        changed: match allowed {
            true => vec![Change::Status],
            false => Vec::new(),
        },
        dates_reset: false,
        issue: (!allowed).then_some(Issue::SourcePlannedOnly),
        included: item.included,
    }
}
