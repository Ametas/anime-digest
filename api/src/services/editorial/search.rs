//! Ход поиска тем: пишется после каждого шага, чтобы в админке было видно, что система делает и почему ничего не нашла.
use super::*;
use crate::services::channel_voice::{Silence, Silent};

/// Дольше без новостей поиск не живёт: модель читает статью до двух с половиной минут. Значит, API перезапустили.
const SILENCE_SECS: i64 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EditorialSearchState {
    /// Просьба принята, очередь ещё не дошла.
    Queued,
    Running,
    Done,
    /// Модель не выбрана, отключена или не ответила.
    Model,
    /// Википедия или каталог источника не ответили.
    Source,
    /// Прервался на полпути.
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EditorialSearchVerdict {
    Found,
    /// Статьи нет, это заготовка или у неё плохо с источниками.
    NoText,
    /// Подтверждённых фактов слишком мало.
    FewFacts,
    /// Факты есть, но истории из них не выходит: одни титры и справка.
    Dull,
    /// Эту статью уже разбирали под другим вопросом.
    Known,
    /// Модель не справилась со статьёй: проверим в другой раз.
    Unread,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EditorialSearchItem {
    pub name: String,
    pub verdict: EditorialSearchVerdict,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EditorialSearch {
    pub state: EditorialSearchState,
    /// Что проверяется сейчас; пусто — темы придумывает модель.
    pub current: Option<String>,
    /// Сколько тем добавлено.
    pub found: i32,
    pub checked: Vec<EditorialSearchItem>,
    /// Сбой модели; бывает и у удачного поиска, если пропущена одна статья.
    #[serde(default)]
    pub trouble: Option<EditorialSearchTrouble>,
    /// Ошибка источника, если поиск остановил он.
    #[serde(default)]
    pub source_error: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl EditorialSearch {
    pub(super) fn new(state: EditorialSearchState) -> Self {
        Self {
            state,
            current: None,
            found: 0,
            checked: vec![],
            trouble: None,
            source_error: None,
            updated_at: Utc::now(),
        }
    }

    fn at(mut self, now: DateTime<Utc>) -> Self {
        let alive = matches!(
            self.state,
            EditorialSearchState::Queued | EditorialSearchState::Running
        );
        if alive && now - self.updated_at > chrono::Duration::seconds(SILENCE_SECS) {
            self.state = EditorialSearchState::Stopped;
        }
        self
    }
}

pub(super) async fn save(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    search: &EditorialSearch,
) -> Result<(), sqlx::Error> {
    sqlx::query("update hub.editorial_rubrics set search=$2 where code=$1")
        .bind(rubric)
        .bind(sqlx::types::Json(search))
        .execute(conn)
        .await?;
    Ok(())
}

/// Последний поиск тем рубрики; пусто — ещё не искали.
pub async fn last_search(
    db: &PgPool,
    rubric: EditorialRubric,
) -> Result<Option<EditorialSearch>, ApiError> {
    let raw: Option<serde_json::Value> =
        sqlx::query_scalar("select search from hub.editorial_rubrics where code=$1")
            .bind(rubric)
            .fetch_one(db)
            .await?;
    Ok(raw
        .and_then(|v| serde_json::from_value::<EditorialSearch>(v).ok())
        .map(|s| s.at(Utc::now())))
}

/// Идущий поиск: каждый шаг сразу сохраняется.
pub(super) struct Progress<'a> {
    db: &'a PgPool,
    rubric: EditorialRubric,
    search: EditorialSearch,
}

impl<'a> Progress<'a> {
    pub async fn start(db: &'a PgPool, rubric: EditorialRubric) -> Result<Self, sqlx::Error> {
        let mut progress = Self {
            db,
            rubric,
            search: EditorialSearch::new(EditorialSearchState::Running),
        };
        progress.save().await?;
        Ok(progress)
    }

    async fn save(&mut self) -> Result<(), sqlx::Error> {
        self.search.updated_at = Utc::now();
        let mut conn = self.db.acquire().await?;
        save(&mut conn, self.rubric, &self.search).await
    }

    pub async fn check(&mut self, name: &str) -> Result<(), sqlx::Error> {
        self.search.current = Some(name.to_owned());
        self.save().await
    }

    pub async fn verdict(&mut self, verdict: EditorialSearchVerdict) -> Result<(), sqlx::Error> {
        if let Some(name) = self.search.current.take() {
            self.search.found += i32::from(verdict == EditorialSearchVerdict::Found);
            self.search
                .checked
                .push(EditorialSearchItem { name, verdict });
        }
        self.save().await
    }

    /// Темы без статьи: их модель придумывает разом.
    pub fn add(&mut self, found: i32) {
        self.search.found += found;
    }

    /// Сбой на одной статье — ещё не повод бросать поиск, второй подряд уже говорит о модели.
    pub async fn stumble(
        &mut self,
        trouble: EditorialSearchTrouble,
    ) -> Result<(), EditorialSearchTrouble> {
        let again = self
            .search
            .checked
            .last()
            .is_some_and(|c| c.verdict == EditorialSearchVerdict::Unread);
        self.search.trouble = Some(trouble.clone());
        if let Err(error) = self.verdict(EditorialSearchVerdict::Unread).await {
            tracing::warn!(%error, "editorial search progress is not saved");
        }
        if again { Err(trouble) } else { Ok(()) }
    }

    /// Итог: ошибка поиска или находки. Поиск без находок, где модель споткнулась, тоже считается сбоем модели.
    pub async fn finish(mut self, done: anyhow::Result<()>) -> Result<bool, sqlx::Error> {
        self.search.state = match done {
            Err(err) => match err.downcast::<EditorialSearchTrouble>() {
                Ok(trouble) => {
                    self.search.trouble = Some(trouble);
                    EditorialSearchState::Model
                }
                Err(err) => {
                    self.search.source_error = Some(err.to_string());
                    EditorialSearchState::Source
                }
            },
            Ok(()) if self.search.found == 0 && self.search.trouble.is_some() => {
                EditorialSearchState::Model
            }
            Ok(()) => EditorialSearchState::Done,
        };
        self.search.current = None;
        self.save().await?;
        Ok(self.search.state == EditorialSearchState::Done && self.search.found > 0)
    }
}

/// На чём споткнулся поиск.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EditorialSearchStep {
    /// Основная модель придумывает темы.
    Ideas,
    /// Модель для чтения выписывает факты.
    Reading,
    /// Основная модель выбирает из фактов историю.
    Choosing,
}

/// Какая модель, на каком шаге и почему не ответила.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, thiserror::Error)]
#[error("{model} ({step:?}): {detail}")]
pub struct EditorialSearchTrouble {
    pub step: EditorialSearchStep,
    pub model: String,
    pub cause: Silence,
    /// Ошибка поставщика, как она пришла, без ключа.
    pub detail: String,
}

impl EditorialSearchStep {
    pub(super) fn trouble(self, s: Silent) -> EditorialSearchTrouble {
        EditorialSearchTrouble {
            step: self,
            model: s.model,
            cause: s.cause,
            detail: s.detail,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_abandoned_search_is_reported_as_stopped() {
        use EditorialSearchState::{Done, Queued, Running, Stopped};
        let later = Utc::now() + chrono::Duration::seconds(SILENCE_SECS + 5);
        for (state, then) in [(Queued, Stopped), (Running, Stopped), (Done, Done)] {
            assert_eq!(EditorialSearch::new(state).at(Utc::now()).state, state);
            assert_eq!(EditorialSearch::new(state).at(later).state, then);
        }
    }
}
