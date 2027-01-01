//! Правка карточки без разбора фразы: выбор варианта, значения, другое название, ответ на вопрос о действии.

use anime_commands::Steps;

use super::{
    contract::{CommandChoice as Choice, CommandEdit, CommandIntent, CommandQuestionCode as Code},
    draft::{Draft, Want, What, check_query, parse_id},
};
use crate::{
    error::ApiError,
    services::{catalog::visibility, diary::Status},
};

fn bad(what: &str) -> ApiError {
    ApiError::invalid(format!("edit: {what}"))
}

impl Draft<'_> {
    pub async fn edit(&mut self, edit: CommandEdit) -> Result<(), ApiError> {
        let forms = [
            edit.select.is_some(),
            edit.set.is_some(),
            edit.query.is_some(),
            edit.choice.is_some(),
            edit.refresh,
        ];
        if forms.iter().filter(|f| **f).count() != 1
            || edit.refresh == edit.id.is_some()
            || edit.year.is_some() && edit.query.is_none()
        {
            return Err(bad("exactly one form is needed"));
        }
        let Some(id) = edit.id else {
            return Ok(());
        };
        let id = parse_id(&id)?;
        let at = self
            .index(id)
            .filter(|at| !self.items[*at].is_rows())
            .ok_or_else(|| bad("there is no such row"))?;
        if let Some(target) = edit.select {
            return self.select(at, target.try_into()?);
        }
        if let Some(intent) = edit.set {
            return self.set(at, &intent);
        }
        if let Some(query) = edit.query {
            let query = check_query(&query)?;
            let what = self.finder.again(&query, None, None, edit.year).await?;
            self.items[at].retarget(what);
            return Ok(());
        }
        match edit.choice {
            Some(choice) => self.answer(at, choice).await,
            None => Ok(()),
        }
    }

    fn select(&mut self, at: usize, to: What) -> Result<(), ApiError> {
        let item = &mut self.items[at];
        let offered = match (&item.what, &to) {
            (What::Options { ids, .. }, What::Title(id)) => ids.contains(id),
            (What::Options { .. }, _) => false,
            _ => true,
        };
        if !offered {
            return Err(bad("the question did not offer it"));
        }
        item.retarget(to);
        Ok(())
    }

    fn set(&mut self, at: usize, intent: &CommandIntent) -> Result<(), ApiError> {
        let want = Want {
            sure_end: true,
            ..Want::from_intent(intent)?
        };
        if want.is_empty() || intent.count.is_some() {
            return Err(bad("set needs delta, progress, status or rating"));
        }
        let id = self.items[at].id;
        // вопрос «какой тайтл оценить» этим и отвечен
        let answered = |i: &super::draft::Item| {
            matches!(&i.what, What::Rows(rows) if rows.contains(&id))
                && i.want.intent() == want.intent()
        };
        let keep: Vec<bool> = self.items.iter().map(|i| !answered(i)).collect();
        let item = &mut self.items[at];
        item.want.merge(want, false);
        item.asked = None;
        let mut keep = keep.into_iter();
        self.items.retain(|_| keep.next().unwrap_or(true));
        Ok(())
    }

    async fn answer(&mut self, at: usize, choice: Choice) -> Result<(), ApiError> {
        let item = &mut self.items[at];
        let (Some(asked), What::Title(title_id)) = (item.asked, &item.what) else {
            return Err(bad("nothing was asked"));
        };
        let title_id = *title_id;
        let want = &mut item.want;
        match (asked, choice, want.steps) {
            (Code::StartFromZero, Choice::StartZero, Some(Steps::Delta(n))) => {
                want.steps = Some(Steps::Progress(n));
            }
            (Code::StartFromZero | Code::RatingNeedsStatus, Choice::Skip, _) => {
                let id = item.id;
                self.remove(id);
                return Ok(());
            }
            (Code::DeltaOrTotal, Choice::Delta, Some(Steps::Count(n))) => {
                want.steps = Some(Steps::Delta(n));
            }
            (Code::DeltaOrTotal, Choice::Total, Some(Steps::Count(n))) => {
                want.steps = Some(Steps::Progress(n));
            }
            (Code::OngoingEnd, Choice::Aired, _) => {
                let mut conn = self.state.db.acquire().await?;
                let facts = visibility::require_visible(&mut conn, title_id).await?;
                let aired = facts.ceiling().filter(|n| *n > 0);
                want.steps = Some(Steps::Progress(
                    aired.ok_or_else(|| bad("the question did not offer it"))?,
                ));
                want.status = None;
            }
            (Code::OngoingEnd, Choice::Complete, _) => want.sure_end = true,
            (Code::EpisodeOrRating, Choice::Episode, _) => {
                let n = want.number.take();
                want.merge(
                    Want {
                        steps: n.map(Steps::Progress),
                        ..Want::default()
                    },
                    false,
                );
            }
            (Code::EpisodeOrRating, Choice::Rating, _) => {
                want.rating = want.number.take().map(Some);
            }
            (Code::RatingNeedsStatus, Choice::Complete, _) => {
                want.status = Some(Status::Completed);
                want.sure_end = true;
            }
            (Code::RatingNeedsStatus, Choice::StartWatching, _) => {
                want.status = Some(Status::Watching);
            }
            _ => return Err(bad("the question did not offer it")),
        }
        item.asked = None;
        Ok(())
    }
}
