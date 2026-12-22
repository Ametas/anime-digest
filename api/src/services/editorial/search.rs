//! Ход поиска тем: пишется после каждого шага, чтобы в админке было видно, что система делает и почему ничего не нашла.
use super::*;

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
    pub updated_at: DateTime<Utc>,
}

impl EditorialSearch {
    pub(super) fn new(state: EditorialSearchState) -> Self {
        Self {
            state,
            current: None,
            found: 0,
            checked: vec![],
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

    pub fn found(&self) -> i32 {
        self.search.found
    }

    pub async fn finish(mut self, state: EditorialSearchState) -> Result<(), sqlx::Error> {
        self.search.state = state;
        self.search.current = None;
        self.save().await
    }
}

/// Модель не ответила: владельцу это важно отличать от молчания Википедии.
#[derive(Debug, thiserror::Error)]
#[error("the model did not answer")]
pub(super) struct Silent;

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
