//! Реплика поверх черновика: новые тайтлы, намерения для уже показанных строк, ответы на вопросы и поправки.

use anime_commands::{Control, Lang, Mention, Reason, RowAction, Steps};

use super::{
    Targets,
    choose::{Choice, TitleOption},
    contract::{CommandField as Field, CommandNotice as Notice, CommandUnparsedCode as Miss},
    draft::{Draft, Want, What},
    find::Target,
    understand,
};
use crate::{error::ApiError, services::providers::text::normalize};

fn miss(reason: Reason) -> Miss {
    match reason {
        Reason::Unclear => Miss::Unclear,
        Reason::Negated => Miss::Negated,
        Reason::Delete => Miss::UnsupportedDelete,
        Reason::Manga => Miss::UnsupportedManga,
        Reason::Bulk => Miss::UnsupportedBulk,
        Reason::Note => Miss::UnsupportedNote,
    }
}

impl Target {
    /// Что становится целью строки: тайтл или вопрос о нём.
    pub fn what(&self) -> What {
        match &self.choice {
            Choice::Found(option) => What::Title(option.title_id),
            Choice::Ask {
                question,
                options,
                more,
            } => What::Options {
                question: *question,
                query: self.query.clone(),
                ids: options.iter().map(|o| o.title_id).collect(),
                more: *more,
            },
            Choice::NotFound => What::NotFound {
                query: Some(self.query.clone()),
            },
        }
    }
}

/// К чему относится реплика без названия.
enum Active {
    One(usize),
    Many(Vec<u32>),
    None,
}

/// Сказан ли сезон, часть или год: этого хватает, чтобы выбрать тайтл франшизы.
fn narrows(m: &Mention) -> bool {
    m.season.is_some() || m.part.is_some() || m.year.is_some()
}

fn fits(m: &Mention, o: &TitleOption) -> bool {
    (m.season.is_none() || o.season == m.season)
        && (m.part.is_none() || o.part.unwrap_or(1) == m.part.unwrap_or(1))
        && (m.year.is_none() || o.year == m.year)
}

impl Draft<'_> {
    pub async fn hear(&mut self, text: &str, lang: Lang) -> Result<(), ApiError> {
        let said = understand(&mut self.finder, text, lang).await?;
        for u in &said.parsed.unparsed {
            self.miss(miss(u.reason), u.span);
        }
        self.notice = said.parsed.control.map(|c| match c {
            Control::Cancel => Notice::Cancelled,
            Control::Save => Notice::PressSave,
            Control::No => Notice::Kept,
        });
        if self.notice == Some(Notice::Cancelled) {
            self.items.clear();
            return Ok(());
        }
        let correction = said.parsed.correction;
        // строки этой же фразы не путаем с теми, что были до неё
        let before = self.last_id;
        for (mention, targets) in said.parsed.mentions.iter().zip(&said.targets) {
            match targets {
                Targets::TooMany => self.miss(Miss::TooMany, mention.span),
                Targets::Unnamed => self.unnamed(mention, correction).await?,
                Targets::Found(list) => {
                    self.named(mention, list, correction, before).await?;
                    self.focus = None;
                }
            }
        }
        self.unparsed.sort_by_key(|u| u.start);
        Ok(())
    }

    // ---------- названо ----------

    async fn named(
        &mut self,
        mention: &Mention,
        list: &[Target],
        correction: bool,
        before: u32,
    ) -> Result<(), ApiError> {
        let mut want = Want::of(mention);
        let shared = (list.len() > 1 && matches!(want.rating, Some(Some(_))))
            .then(|| want.rating.take())
            .flatten();
        if shared.is_some() && want.is_empty() {
            self.miss(Miss::SharedRating, mention.span);
            return Ok(());
        }
        let mut rows = Vec::with_capacity(list.len());
        for target in list {
            let want = Want {
                number: target.number.map(|n| n.value).or(want.number),
                ..want.clone()
            };
            let id = self.one(mention, target, want, correction, before).await?;
            rows.extend(id);
        }
        if let Some(rating) = shared
            && !rows.is_empty()
        {
            let want = Want {
                rating: Some(rating),
                ..Want::default()
            };
            self.add(What::Rows(rows), want, mention.span);
        }
        Ok(())
    }

    /// Один названный тайтл; возвращает строку, к которой он отнесён.
    async fn one(
        &mut self,
        mention: &Mention,
        target: &Target,
        want: Want,
        correction: bool,
        before: u32,
    ) -> Result<Option<u32>, ApiError> {
        let known = self.find(target, before);
        if let Some(action) = mention.row {
            self.row_action(action, known, mention);
            return Ok(None);
        }
        if want.is_empty() {
            self.only_named(mention, target, known, correction).await?;
            return Ok(None);
        }
        let known = match known {
            Some(at) => Some(at),
            None if correction => self.sibling(target).await?,
            None => None,
        };
        let Some(at) = known else {
            let count = self.items.len();
            self.add(target.what(), want, mention.span);
            let added = self.items.get(count).map(|i| i.id);
            return Ok(added);
        };
        let what = target.what();
        let item = &mut self.items[at];
        if let What::Title(id) = what
            && !matches!(item.what, What::Title(now) if now == id)
        {
            item.retarget(what);
        }
        item.want.merge(want, correction);
        item.included = true;
        Ok(Some(item.id))
    }

    /// Только название: ответ на вопрос о тайтле, на «какой из строк» или другой сезон в поправке.
    async fn only_named(
        &mut self,
        mention: &Mention,
        target: &Target,
        known: Option<usize>,
        correction: bool,
    ) -> Result<(), ApiError> {
        if let (Some(at), Some(asking)) = (known, self.rows_question())
            && self.apply_to_row(asking, self.items[at].id)
        {
            return Ok(());
        }
        let question = self.title_question();
        let at = match question {
            Some(at) => Some(at),
            None if correction => self.sibling(target).await?,
            None => None,
        };
        match at {
            Some(at) => self.items[at].retarget(target.what()),
            None => self.miss(Miss::NoAction, mention.span),
        }
        Ok(())
    }

    /// Строка или вопрос, о которых уже шла речь под этим названием.
    fn find(&self, target: &Target, before: u32) -> Option<usize> {
        let position = |ok: &dyn Fn(&What) -> bool| self.items.iter().position(|i| ok(&i.what));
        let sole = |ids: &[i64]| {
            let mut rows = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| matches!(&i.what, What::Title(id) if ids.contains(id)));
            match (rows.next(), rows.next()) {
                (Some((at, _)), None) => Some(at),
                _ => None,
            }
        };
        match &target.choice {
            Choice::Found(o) => position(&|w| matches!(w, What::Title(id) if *id == o.title_id))
                .or_else(|| {
                    self.items.iter().position(|i| {
                        i.id <= before
                            && matches!(&i.what, What::Options { ids, .. } if ids.contains(&o.title_id))
                    })
                }),
            Choice::Ask { options, .. } => {
                let asked: Vec<i64> = options.iter().map(|o| o.title_id).collect();
                sole(&asked)
                    .or_else(|| position(&|w| matches!(w, What::Options { ids, .. } if *ids == asked)))
            }
            Choice::NotFound => {
                let name = normalize(&target.query);
                position(&|w| {
                    matches!(w, What::NotFound { query: Some(q) } if normalize(q) == name)
                })
            }
        }
    }

    /// Единственная строка с другим тайтлом той же сезонной линии: «нет, второй сезон Фрирен».
    async fn sibling(&mut self, target: &Target) -> Result<Option<usize>, ApiError> {
        let Choice::Found(option) = &target.choice else {
            return Ok(None);
        };
        let line = self.finder.line(option.title_id).await?;
        let mut rows = self.items.iter().enumerate().filter(
            |(_, i)| matches!(&i.what, What::Title(id) if line.iter().any(|o| o.title_id == *id)),
        );
        Ok(match (rows.next(), rows.next()) {
            (Some((at, _)), None) => Some(at),
            _ => None,
        })
    }

    fn row_action(&mut self, action: RowAction, at: Option<usize>, mention: &Mention) {
        match (action, at) {
            // вопрос возвращать некуда, строку можно
            (RowAction::Exclude, Some(at))
                if self.items[at].asks_title() || self.items[at].asked.is_some() =>
            {
                self.remove(self.items[at].id);
            }
            (RowAction::Exclude, Some(at)) => self.items[at].included = false,
            (RowAction::Restore, Some(at)) => self.items[at].included = true,
            // запись дневника словами не удаляем
            (RowAction::Exclude, None) => self.miss(Miss::UnsupportedDelete, mention.span),
            (RowAction::Restore, None) => self.miss(Miss::Unclear, mention.span),
        }
    }

    // ---------- не названо ----------

    async fn unnamed(&mut self, mention: &Mention, correction: bool) -> Result<(), ApiError> {
        if let Some(number) = mention.number
            && let Ok(n) = usize::try_from(number.value)
            && self.pick(n, number.ordinal)
        {
            return Ok(());
        }
        let active = self.active();
        if let Some(action) = mention.row {
            let at = match active {
                Active::One(at) => Some(at),
                _ => None,
            };
            self.row_action(action, at, mention);
            return Ok(());
        }
        let mut want = Want::of(mention);
        if narrows(mention) {
            return self.narrow(mention, want, correction).await;
        }
        match active {
            Active::None => self.miss(Miss::NoTitle, mention.span),
            Active::Many(rows) => match want.number {
                // «нет, три» при нескольких строках: непонятно ни что, ни где
                Some(_) => self.miss(Miss::NoTitle, mention.span),
                None => self.add(What::Rows(rows), want, mention.span),
            },
            Active::One(at) => {
                if let Some(n) = want.number.take() {
                    want = self.numbered(at, n);
                }
                let item = &mut self.items[at];
                item.want.merge(want, correction);
                item.included = true;
            }
        }
        Ok(())
    }

    /// «Нет, три»: число того же вида, что уже есть в строке. Видов несколько или ни одного — спросим.
    fn numbered(&self, at: usize, n: i32) -> Want {
        let item = &self.items[at];
        let now = &item.want;
        let known: Vec<Field> = [
            matches!(now.steps, Some(Steps::Delta(_) | Steps::Count(_))).then_some(Field::Delta),
            matches!(now.steps, Some(Steps::Progress(_))).then_some(Field::Progress),
            matches!(now.rating, Some(Some(_))).then_some(Field::Rating),
        ]
        .into_iter()
        .flatten()
        .collect();
        let focused = self.field.filter(|_| self.focus == Some(item.id));
        let field = match (focused, known.as_slice()) {
            (Some(field), _) => Some(field),
            (None, [only]) => Some(*only),
            _ => None,
        };
        let steps = |s| Want {
            steps: Some(s),
            ..Want::default()
        };
        match field {
            Some(Field::Delta) => steps(Steps::Delta(n)),
            Some(Field::Progress) => steps(Steps::Progress(n)),
            Some(Field::Rating) => Want {
                rating: Some(Some(n)),
                ..Want::default()
            },
            None => Want {
                number: Some(n),
                ..Want::default()
            },
        }
    }

    /// «Первый»: показанный вариант или строка из вопроса. Число без порядка годится, только когда вопрос о тайтле в фокусе.
    fn pick(&mut self, n: usize, ordinal: bool) -> bool {
        let Some(n) = n.checked_sub(1) else {
            return false;
        };
        if let Some(at) = self.title_question()
            && (ordinal || self.focus == Some(self.items[at].id))
            && let What::Options { ids, .. } = &self.items[at].what
            && let Some(id) = ids.get(n).copied()
        {
            self.items[at].retarget(What::Title(id));
            return true;
        }
        if let Some(at) = self.rows_question()
            && let What::Rows(rows) = &self.items[at].what
            && let Some(id) = rows.get(n).copied()
        {
            return self.apply_to_row(at, id);
        }
        false
    }

    /// «Второй сезон», «2019 год»: выбрать среди показанного, среди сезонов строки или повторить поиск.
    async fn narrow(
        &mut self,
        mention: &Mention,
        want: Want,
        correction: bool,
    ) -> Result<(), ApiError> {
        let at = match (self.title_question(), self.active()) {
            (Some(at), _) | (None, Active::One(at)) => at,
            _ => {
                self.miss(Miss::NoTitle, mention.span);
                return Ok(());
            }
        };
        let options = match &self.items[at].what {
            What::Title(id) => self.finder.line(*id).await?,
            What::Options { ids, .. } => {
                let ids = ids.clone();
                self.finder.describe(&ids).await?
            }
            _ => Vec::new(),
        };
        let mut fit = options.iter().filter(|o| fits(mention, o));
        let what = match (fit.next(), fit.next(), &self.items[at].what) {
            (Some(one), None, _) => Some(What::Title(one.title_id)),
            (
                _,
                _,
                What::Options { query, .. }
                | What::NotFound {
                    query: Some(query), ..
                },
            ) => {
                let query = query.clone();
                let found = self
                    .finder
                    .again(&query, mention.season, mention.part, mention.year)
                    .await?;
                Some(found)
            }
            _ => None,
        };
        let Some(what) = what else {
            self.miss(Miss::Unclear, mention.span);
            return Ok(());
        };
        let item = &mut self.items[at];
        item.retarget(what);
        item.want.merge(want, correction);
        Ok(())
    }

    fn active(&self) -> Active {
        let focused = self.focus.and_then(|id| self.index(id));
        if let Some(at) = focused.filter(|at| !self.items[*at].is_rows()) {
            return Active::One(at);
        }
        let on: Vec<usize> = (0..self.items.len())
            .filter(|i| self.items[*i].included && !self.items[*i].is_rows())
            .collect();
        match on.as_slice() {
            [] => Active::None,
            [one] => Active::One(*one),
            many => Active::Many(many.iter().map(|i| self.items[*i].id).collect()),
        }
    }

    /// Вопрос о названии: в фокусе или единственный.
    fn title_question(&self) -> Option<usize> {
        if let Some(at) = self.focus.and_then(|id| self.index(id)) {
            return self.items[at].asks_title().then_some(at);
        }
        let mut all = (0..self.items.len()).filter(|i| self.items[*i].asks_title());
        all.next().filter(|_| all.next().is_none())
    }

    /// Вопрос «к какой из строк»: в фокусе или единственный.
    fn rows_question(&self) -> Option<usize> {
        if let Some(at) = self.focus.and_then(|id| self.index(id)) {
            return self.items[at].is_rows().then_some(at);
        }
        let mut all = (0..self.items.len()).filter(|i| self.items[*i].is_rows());
        all.next().filter(|_| all.next().is_none())
    }

    /// Ответ на «к какой из строк»: намерение вопроса переходит строке, вопрос исчезает.
    fn apply_to_row(&mut self, asking: usize, id: u32) -> bool {
        let What::Rows(rows) = &self.items[asking].what else {
            return false;
        };
        let Some(at) = self.index(id).filter(|_| rows.contains(&id)) else {
            return false;
        };
        let want = self.items[asking].want.clone();
        self.items[at].want.merge(want, false);
        self.items.remove(asking);
        true
    }
}
