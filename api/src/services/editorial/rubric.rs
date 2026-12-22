//! Единственная точка выбора правил рубрики. Очередь хранит непрозрачный снимок.
use super::preparation::{Edition, Job};
use super::*;
#[derive(
    Default,
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum EditorialRubric {
    #[default]
    Binge,
    /// «В фокусе недели».
    Focus,
    /// «За пределами популярного».
    Hidden,
    /// Свой пост владельца: в очередь попадает только из админки.
    Note,
    /// «Итоги и реакции»: ответ коллеги на «Мысли вслух» и результат опроса.
    Recap,
    /// «Мысли вслух»: рассуждение на одобренную тему и опрос.
    Thoughts,
    /// «Что посмотреть на выходных».
    Weekend,
}

pub(super) struct Snapshot {
    /// Тайтлы, которые займёт боевой выпуск.
    pub ids: Vec<i64>,
    pub facts: serde_json::Value,
    /// Автор, которого требует материал, если в настройках не выбран постоянный.
    pub author: Option<Mascot>,
    /// Тема, которую займёт боевой выпуск.
    pub topic: Option<i64>,
}

impl Snapshot {
    pub fn new(ids: Vec<i64>, facts: serde_json::Value) -> Self {
        Self {
            ids,
            facts,
            author: None,
            topic: None,
        }
    }
}

/// Сверка снимка с базой перед отправкой.
pub(super) enum Check {
    Valid,
    /// Часть материала больше не годится: выпуск пересобирается из оставшегося и снова идёт на одобрение.
    Shrunk {
        facts: serde_json::Value,
        lost: Vec<(i64, String)>,
    },
    Invalid,
}

impl EditorialRubric {
    pub(super) const ALL: &[Self] = &[
        Self::Binge,
        Self::Focus,
        Self::Hidden,
        Self::Weekend,
        Self::Note,
        Self::Thoughts,
        Self::Recap,
    ];
    pub(super) fn codes() -> Vec<&'static str> {
        Self::ALL.iter().map(|r| r.code()).collect()
    }
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Binge => "binge",
            Self::Focus => "focus",
            Self::Hidden => "hidden",
            Self::Note => "note",
            Self::Recap => "recap",
            Self::Thoughts => "thoughts",
            Self::Weekend => "weekend",
        }
    }
    pub(super) fn topic(self) -> &'static str {
        match self {
            Self::Binge => "Залпом",
            Self::Focus => "В фокусе недели",
            Self::Hidden => "За пределами популярного",
            Self::Note => "Свой пост",
            Self::Recap => "Итоги и реакции",
            Self::Thoughts => "Мысли вслух",
            Self::Weekend => "На выходных",
        }
    }
    // Начало проверки каталога и час публикации по Москве.
    pub(super) fn hours(self) -> (u32, u32) {
        match self {
            Self::Binge => (13, 16),
            Self::Focus | Self::Hidden | Self::Recap | Self::Thoughts | Self::Weekend => (12, 19),
            // собирать нечего, «По расписанию» — вечером
            Self::Note => (19, 19),
        }
    }
    /// Необязательные действия модератора: `rewrite` — новая реплика, `reselect` — другой набор тайтлов на тот же день.
    pub(super) fn actions(self, facts: &serde_json::Value) -> &'static [&'static str] {
        match self {
            Self::Note if !note::retold(facts) => &[],
            Self::Note => &["rewrite"],
            Self::Binge | Self::Focus | Self::Recap | Self::Thoughts => &["rewrite"],
            Self::Hidden | Self::Weekend => &["rewrite", "reselect"],
        }
    }
    pub(super) async fn collect(
        self,
        conn: &mut PgConnection,
        day: NaiveDate,
        target: Target,
    ) -> Result<Option<Snapshot>, sqlx::Error> {
        match self {
            Self::Binge => binge::collect(conn, day, target).await,
            Self::Focus => focus::collect(conn, day).await,
            Self::Hidden => picks::hidden(conn, day, target).await,
            Self::Note => Ok(None),
            Self::Recap => thoughts::collect_recap(conn, day, target).await,
            Self::Thoughts => thoughts::collect(conn, target).await,
            Self::Weekend => picks::weekend(conn, day, target).await,
        }
    }
    pub(super) async fn prepare(
        self,
        db: &PgPool,
        llm: &Llm,
        bin: &str,
        site: Option<&str>,
        job: &Job,
    ) -> anyhow::Result<Edition> {
        match self {
            Self::Binge => binge::prepare(db, llm, bin, site, job).await,
            Self::Focus => focus::prepare(db, llm, bin, site, job).await,
            Self::Note => note::prepare(db, llm, bin, site, job).await,
            Self::Recap => thoughts::prepare_recap(db, llm, bin, job).await,
            Self::Thoughts => thoughts::prepare(db, llm, bin, job).await,
            Self::Hidden | Self::Weekend => picks::prepare(db, llm, bin, site, job).await,
        }
    }
    pub(super) async fn recheck(
        self,
        conn: &mut PgConnection,
        id: i64,
    ) -> Result<Check, sqlx::Error> {
        match self {
            Self::Binge => binge::recheck(conn, id).await,
            Self::Focus => focus::recheck(conn, id).await,
            Self::Note => note::recheck(conn, id).await,
            // мнение не устаревает, итоги опроса закрыты
            Self::Recap | Self::Thoughts => Ok(Check::Valid),
            Self::Hidden | Self::Weekend => picks::recheck(conn, id).await,
        }
    }
}
