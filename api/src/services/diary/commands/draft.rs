//! Черновик в памяти одного запроса. Клиент присылает его целиком, поэтому здесь нет ничего, чему можно верить без проверки: записи и тайтлы
//! перечитываются, а из черновика берутся только намерения и выбор человека.

use anime_commands::{Counted, Mention, Rating, Span, Steps, counted};
use chrono::{DateTime, Utc};

use super::{
    choose::Question,
    contract::{
        CommandDraft, CommandIntent, CommandNotice, CommandQuestionCode as Code, CommandTarget,
        CommandUnparsed, CommandUnparsedCode, CommandValues, DraftQuestion, DraftRow, MAX_ROWS,
    },
    find::Finder,
};
use crate::{
    error::ApiError,
    services::{
        catalog::{MAX_QUERY_CHARS, source_add::SourceCard},
        diary::Status,
    },
    state::AppState,
};

/// Намерение вместе с тем, что ещё не решено.
#[derive(Clone, Default, PartialEq)]
pub struct Want {
    pub steps: Option<Steps>,
    pub status: Option<Status>,
    /// `Some(None)` — снять оценку.
    pub rating: Option<Option<i32>>,
    /// Число без единицы: серия это или оценка.
    pub number: Option<i32>,
    /// «Просмотрено» выбрано прямо, поэтому у незаконченного тайтла не переспрашиваем.
    pub sure_end: bool,
}

impl Want {
    pub fn of(mention: &Mention) -> Self {
        Self {
            steps: mention.steps,
            status: mention.status,
            rating: mention.rating.map(|r| match r {
                Rating::Set(n) => Some(n),
                Rating::Clear => None,
            }),
            number: mention.number.map(|n| n.value),
            sure_end: false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_none()
            && self.status.is_none()
            && self.rating.is_none()
            && self.number.is_none()
    }

    /// Новые слова поверх сказанного раньше. Поправка («нет, три серии») меняет число того же вида, от той же базы.
    pub fn merge(&mut self, new: Want, correction: bool) {
        match new.status {
            Some(Status::Planned) => *self = Self::default(),
            Some(Status::Completed) => self.steps = None,
            _ => {}
        }
        if let Some(steps) = new.steps {
            let replaced = matches!(self.status, Some(Status::Completed | Status::Planned));
            if replaced && new.status.is_none() {
                self.status = None;
            }
            self.steps = Some(match (steps, self.steps) {
                (Steps::Count(n), Some(Steps::Delta(_))) if correction => Steps::Delta(n),
                (Steps::Count(n), Some(Steps::Progress(_))) if correction => Steps::Progress(n),
                _ => steps,
            });
            self.number = None;
        }
        if new.status.is_some() {
            self.status = new.status;
            self.sure_end = new.sure_end;
        }
        if new.rating.is_some() {
            self.rating = new.rating;
            self.number = None;
        }
        self.number = new.number.or(self.number);
    }

    /// «Посмотрел N серий» при известном прогрессе. Непонятно — остаётся вопросом.
    pub fn count(&mut self, progress: Option<i32>) {
        if let Some(Steps::Count(n)) = self.steps {
            match counted(n, progress) {
                Counted::Delta(n) => self.steps = Some(Steps::Delta(n)),
                Counted::Progress(n) => self.steps = Some(Steps::Progress(n)),
                Counted::Ask => {}
            }
        }
    }

    pub fn from_intent(intent: &CommandIntent) -> Result<Self, ApiError> {
        let steps = match (intent.delta, intent.progress, intent.count) {
            (None, None, None) => None,
            (Some(n), None, None) => Some(Steps::Delta(n)),
            (None, Some(n), None) => Some(Steps::Progress(n)),
            (None, None, Some(n)) => Some(Steps::Count(n)),
            _ => {
                return Err(ApiError::invalid(
                    "intent: delta, progress and count exclude each other",
                ));
            }
        };
        Ok(Self {
            steps,
            status: intent.status,
            rating: intent.rating,
            ..Self::default()
        })
    }

    pub fn intent(&self) -> CommandIntent {
        let mut intent = CommandIntent {
            status: self.status,
            rating: self.rating,
            ..CommandIntent::default()
        };
        match self.steps {
            Some(Steps::Delta(n)) => intent.delta = Some(n),
            Some(Steps::Progress(n)) => intent.progress = Some(n),
            Some(Steps::Count(n)) => intent.count = Some(n),
            None => {}
        }
        intent
    }
}

/// К чему относится намерение.
pub enum What {
    Title(i64),
    Source {
        source: String,
        external_id: String,
        /// Запись источника, прочитанная в этом запросе.
        card: Option<Box<SourceCard>>,
    },
    /// Вопрос «какой тайтл, сезон, часть».
    Options {
        question: Question,
        query: String,
        ids: Vec<i64>,
        more: bool,
    },
    NotFound {
        query: Option<String>,
    },
    /// Вопрос «к какой из строк».
    Rows(Vec<u32>),
}

/// Запись, которую видел человек.
pub struct Base {
    pub before: Option<CommandValues>,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Строка или вопрос черновика.
pub struct Item {
    pub id: u32,
    pub what: What,
    pub want: Want,
    pub base: Option<Base>,
    /// О чём спрашивали в прошлом ответе.
    pub asked: Option<Code>,
    pub included: bool,
}

impl Item {
    pub fn is_rows(&self) -> bool {
        matches!(self.what, What::Rows(_))
    }

    /// Вопрос о названии: на него отвечают выбором, годом или другим названием.
    pub fn asks_title(&self) -> bool {
        matches!(self.what, What::Options { .. } | What::NotFound { .. })
    }

    /// Намерение переходит на другой тайтл: прежняя запись и прежние ответы к нему не относятся.
    pub fn retarget(&mut self, what: What) {
        self.what = what;
        self.base = None;
        self.asked = None;
        self.want.sure_end = false;
    }
}

pub struct Draft<'a> {
    pub state: &'a AppState,
    pub user_id: i64,
    pub finder: Finder<'a>,
    pub items: Vec<Item>,
    pub last_id: u32,
    pub focus: Option<u32>,
    pub field: Option<super::contract::CommandField>,
    pub unparsed: Vec<CommandUnparsed>,
    pub notice: Option<CommandNotice>,
}

fn bad(what: &str) -> ApiError {
    ApiError::invalid(format!("draft: {what}"))
}

/// Номер из `r7`.
pub fn parse_id(id: &str) -> Result<u32, ApiError> {
    id.strip_prefix('r')
        .filter(|n| n.len() <= 6 && n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| bad("an unknown id"))
}

pub fn show_id(id: u32) -> String {
    format!("r{id}")
}

/// Название для поиска из тела запроса.
pub fn check_query(query: &str) -> Result<String, ApiError> {
    let query = query.trim();
    if query.is_empty() || query.chars().count() > MAX_QUERY_CHARS {
        return Err(bad("query is empty or too long"));
    }
    Ok(query.to_owned())
}

pub fn target(
    title_id: Option<i64>,
    source: Option<String>,
    external_id: Option<String>,
) -> Result<What, ApiError> {
    let code = |s: &str| {
        (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    match (title_id, source, external_id) {
        (Some(id), None, None) => Ok(What::Title(id)),
        (None, Some(source), Some(external_id))
            if code(&source) && (1..=64).contains(&external_id.trim().len()) =>
        {
            Ok(What::Source {
                source,
                external_id,
                card: None,
            })
        }
        _ => Err(bad("either title_id or source with external_id is needed")),
    }
}

impl TryFrom<CommandTarget> for What {
    type Error = ApiError;

    fn try_from(t: CommandTarget) -> Result<Self, ApiError> {
        target(t.title_id, t.source, t.external_id)
    }
}

fn row(row: DraftRow) -> Result<Item, ApiError> {
    if row.intent.count.is_some() {
        return Err(bad("count is not settled"));
    }
    Ok(Item {
        id: parse_id(&row.id)?,
        what: target(row.title_id, row.source, row.external_id)?,
        want: Want {
            sure_end: true,
            ..Want::from_intent(&row.intent)?
        },
        base: Some(Base {
            before: row.before,
            updated_at: row.updated_at,
        }),
        asked: None,
        included: row.included,
    })
}

fn question(q: DraftQuestion) -> Result<Item, ApiError> {
    let mut want = Want::from_intent(&q.intent)?;
    let ids: Vec<i64> = q.options.iter().map(|o| o.title_id).collect();
    if ids.len() > super::choose::MAX_OPTIONS {
        return Err(bad("too many options"));
    }
    let query = q.query.as_deref().map(check_query).transpose()?;
    let value = || q.value.ok_or_else(|| bad("value is missing"));
    let choose = |question| match (&query, ids.is_empty()) {
        (Some(query), false) => Ok(What::Options {
            question,
            query: query.clone(),
            ids: ids.clone(),
            more: q.more,
        }),
        _ => Err(bad("query and options are needed")),
    };
    // число без единицы ждёт, пока выберут тайтл
    if matches!(
        q.code,
        Code::ChooseTitle | Code::ChooseSeason | Code::ChoosePart | Code::NotFound
    ) {
        want.number = q.value;
    }
    let what = match q.code {
        Code::ChooseTitle => choose(Question::Title)?,
        Code::ChooseSeason => choose(Question::Season)?,
        Code::ChoosePart => choose(Question::Part)?,
        Code::NotFound => What::NotFound { query },
        Code::RatingTarget | Code::RowTarget => {
            if q.code == Code::RatingTarget {
                want.rating = Some(q.value);
            }
            let rows: Result<Vec<u32>, ApiError> = q.rows.iter().map(|r| parse_id(r)).collect();
            What::Rows(rows?)
        }
        code => {
            match code {
                Code::DeltaOrTotal => want.steps = Some(Steps::Count(value()?)),
                Code::EpisodeOrRating => want.number = Some(value()?),
                Code::RatingNeedsStatus => want.rating = Some(Some(value()?)),
                _ => {}
            }
            match ids.as_slice() {
                [id] => What::Title(*id),
                _ => return Err(bad("one option is needed")),
            }
        }
    };
    Ok(Item {
        id: parse_id(&q.id)?,
        what,
        want,
        base: None,
        asked: Some(q.code),
        included: true,
    })
}

impl<'a> Draft<'a> {
    pub async fn open(
        state: &'a AppState,
        user_id: i64,
        draft: CommandDraft,
    ) -> Result<Self, ApiError> {
        if draft.rows.len() + draft.questions.len() > MAX_ROWS {
            return Err(bad("too many rows"));
        }
        let rows = draft.rows.into_iter().map(row);
        let questions = draft.questions.into_iter().map(question);
        let mut items = rows
            .chain(questions)
            .collect::<Result<Vec<Item>, ApiError>>()?;
        items.sort_by_key(|i| i.id);
        if items.windows(2).any(|w| w[0].id == w[1].id) {
            return Err(bad("ids repeat"));
        }
        let focus = draft.focus.as_deref().map(parse_id).transpose()?;
        let last = items.last().map_or(0, |i| i.id);
        Ok(Self {
            state,
            user_id,
            finder: Finder::new(&state.db, user_id).await?,
            items,
            last_id: last.max(draft.last_id.unwrap_or(0).min(999_999)),
            focus,
            field: draft.field,
            unparsed: Vec::new(),
            notice: None,
        })
    }

    pub fn index(&self, id: u32) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    pub fn miss(&mut self, code: CommandUnparsedCode, span: Span) {
        self.unparsed.push(CommandUnparsed {
            code,
            start: span.start,
            end: span.end,
        });
    }

    /// Новая строка или вопрос. Лишнее не отбрасываем молча, а просим разбить команду.
    pub fn add(&mut self, what: What, want: Want, span: Span) {
        if self.items.len() >= MAX_ROWS {
            return self.miss(CommandUnparsedCode::TooMany, span);
        }
        self.last_id += 1;
        self.items.push(Item {
            id: self.last_id,
            what,
            want,
            base: None,
            asked: None,
            included: true,
        });
    }

    /// Убрать строку вместе с вопросами, которые спрашивали только о ней.
    pub fn remove(&mut self, id: u32) {
        self.items.retain(|i| i.id != id);
        self.forget(id, None);
    }

    /// Одна карточка на тайтл: повтор дополняет более раннюю.
    pub fn join_same(&mut self) {
        let mut i = 0;
        while i < self.items.len() {
            let twin = (0..i).find(|j| same(&self.items[*j].what, &self.items[i].what));
            let Some(first) = twin else {
                i += 1;
                continue;
            };
            let later = self.items.remove(i);
            let item = &mut self.items[first];
            item.want.merge(later.want, false);
            item.included |= later.included;
            let to = item.id;
            self.forget(later.id, Some(to));
        }
    }

    /// Строки `id` больше нет: вопросы «к какой из строк» теперь говорят о `to` или короче на одну.
    fn forget(&mut self, id: u32, to: Option<u32>) {
        for item in &mut self.items {
            if let What::Rows(rows) = &mut item.what {
                match to.filter(|to| !rows.contains(to)) {
                    Some(to) => rows.iter_mut().filter(|r| **r == id).for_each(|r| *r = to),
                    None => rows.retain(|r| *r != id),
                }
            }
        }
        self.items
            .retain(|i| !matches!(&i.what, What::Rows(rows) if rows.is_empty()));
    }
}

fn same(a: &What, b: &What) -> bool {
    match (a, b) {
        (What::Title(a), What::Title(b)) => a == b,
        (
            What::Source {
                source: a,
                external_id: x,
                ..
            },
            What::Source {
                source: b,
                external_id: y,
                ..
            },
        ) => a == b && x == y,
        _ => false,
    }
}
