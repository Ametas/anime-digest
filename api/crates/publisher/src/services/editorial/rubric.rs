//! Единственная точка выбора правил рубрики. Очередь хранит непрозрачный снимок.
use super::card::Site;
use super::preparation::{Edition, Job};
use super::*;
pub(crate) struct Snapshot {
    /// Тайтлы, которые займёт боевой выпуск.
    pub ids: Vec<i64>,
    pub facts: serde_json::Value,
    /// Автор, которого требует материал, если в настройках не выбран постоянный.
    pub author: Option<Mascot>,
    /// Тема, которую займёт боевой выпуск.
    pub topic: Option<i64>,
    /// Новость, которую займёт боевой выпуск: источник и id записи.
    pub news: Option<(String, i64)>,
}

impl Snapshot {
    pub fn new(ids: Vec<i64>, facts: serde_json::Value) -> Self {
        Self {
            ids,
            facts,
            author: None,
            topic: None,
            news: None,
        }
    }
}

/// Сверка снимка с базой перед отправкой.
pub(crate) enum Check {
    Valid,
    /// Часть материала больше не годится: выпуск пересобирается из оставшегося и снова идёт на одобрение.
    Shrunk {
        facts: serde_json::Value,
        lost: Vec<(i64, String)>,
    },
    Invalid,
}

/// Правила редакции поверх рубрики: то, что нужно только сервису публикаций.
#[allow(async_fn_in_trait)]
pub(crate) trait RubricRules: Sized + Copy {
    fn is(self, twin: Self) -> bool;
    /// Стандартный план недели: дни и время выхода, к нему можно вернуться из админки.
    fn standard(self) -> (&'static [i16], i16);
    /// С какой минуты искать материал к выпуску в `publish`: с запасом на одобрение, но не раньше восьми утра.
    /// Новостям и «Залпом» хватает трёх часов, чтобы материал был свежим.
    fn collect_minute(self, publish: i16) -> i16;
    /// Пост целиком пишет модель, запасного текста нет.
    fn written(self) -> bool;
    /// Рубрике нужен запас тем.
    fn themed(self) -> bool;
    /// Может ли автор обратиться к коллеге. «Итоги» и так отвечают ему, а «Свой пост» пишет владелец.
    fn talkative(self) -> bool;
    /// Необязательные действия модератора: `rewrite` — новая реплика, `reselect` — другой набор тайтлов на тот же день.
    fn actions(self, facts: &serde_json::Value) -> &'static [&'static str];
    async fn collect(
        self,
        conn: &mut PgConnection,
        day: NaiveDate,
        target: Target,
    ) -> Result<Option<Snapshot>, sqlx::Error>;
    async fn prepare(
        self,
        db: &PgPool,
        llm: &Llm,
        bin: &str,
        addresses: (Option<&str>, Option<&str>),
        job: &Job,
    ) -> anyhow::Result<Edition>;
    async fn recheck(self, conn: &mut PgConnection, id: i64) -> Result<Check, sqlx::Error>;
}

impl RubricRules for EditorialRubric {
    fn is(self, twin: Self) -> bool {
        self.twin() == Some(twin)
    }
    /// Стандартный план недели: дни и время выхода, к нему можно вернуться из админки.
    fn standard(self) -> (&'static [i16], i16) {
        const EVENING: i16 = 19 * 60;
        match self {
            Self::Binge => (&[6], 16 * 60),
            Self::News | Self::MangaNews => (&[2, 5], 14 * 60),
            Self::Focus => (&[1], EVENING),
            Self::Details | Self::MangaDetails => (&[2], EVENING),
            Self::Hidden => (&[3], EVENING),
            Self::Thoughts | Self::MangaThoughts => (&[4], EVENING),
            Self::Weekend => (&[5], EVENING),
            Self::Microscope | Self::MangaMicroscope => (&[6], EVENING),
            Self::Recap | Self::MangaRecap => (&[7], EVENING),
            Self::Note | Self::MangaNote => (&[], EVENING),
            Self::MangaChapters => (&[1, 2, 3, 4, 5, 6, 7], 10 * 60),
            Self::MangaAfter => (&[1], EVENING),
            Self::MangaHidden => (&[3], EVENING),
            Self::MangaWeekend => (&[5], EVENING),
        }
    }
    /// С какой минуты искать материал к выпуску в `publish`: с запасом на одобрение, но не раньше восьми утра.
    /// Новостям и «Залпом» хватает трёх часов, чтобы материал был свежим.
    fn collect_minute(self, publish: i16) -> i16 {
        let ahead = match self {
            // собирать нечего
            Self::Note | Self::MangaNote => return publish,
            Self::Binge | Self::News | Self::MangaNews | Self::MangaChapters => 3 * 60,
            _ => 7 * 60,
        };
        (publish - ahead).max(8 * 60).min(publish - 60)
    }
    /// Пост целиком пишет модель, запасного текста нет.
    fn written(self) -> bool {
        matches!(
            self.twin(),
            Some(Self::Thoughts | Self::Recap | Self::News | Self::Details | Self::Microscope)
        )
    }
    /// Рубрике нужен запас тем.
    fn themed(self) -> bool {
        matches!(
            self.twin(),
            Some(Self::Thoughts | Self::Details | Self::Microscope)
        )
    }
    /// Может ли автор обратиться к коллеге. «Итоги» и так отвечают ему, а «Свой пост» пишет владелец.
    fn talkative(self) -> bool {
        !matches!(self.twin(), Some(Self::Recap | Self::Note))
    }
    /// Необязательные действия модератора: `rewrite` — новая реплика, `reselect` — другой набор тайтлов на тот же день.
    fn actions(self, facts: &serde_json::Value) -> &'static [&'static str] {
        match self {
            Self::Note | Self::MangaNote if !note::retold(facts) => &[],
            Self::Hidden | Self::Weekend | Self::MangaHidden | Self::MangaWeekend => {
                &["rewrite", "reselect"]
            }
            _ => &["rewrite"],
        }
    }
    async fn collect(
        self,
        conn: &mut PgConnection,
        day: NaiveDate,
        target: Target,
    ) -> Result<Option<Snapshot>, sqlx::Error> {
        match self {
            Self::Binge => binge::collect(conn, day, target).await,
            Self::Focus => focus::collect(conn, day).await,
            Self::Hidden | Self::MangaHidden => {
                picks::hidden(conn, self.channel(), day, target).await
            }
            Self::MangaAfter => read_on::collect(conn, day, target).await,
            Self::MangaChapters => chapters::collect(conn, day, target).await,
            Self::News | Self::MangaNews => stories::collect_news(conn, self.channel(), day).await,
            Self::Details | Self::Microscope | Self::MangaDetails | Self::MangaMicroscope => {
                stories::collect(conn, self, target).await
            }
            Self::Note | Self::MangaNote => Ok(None),
            Self::Recap | Self::MangaRecap => {
                thoughts::collect_recap(conn, self.channel(), day, target).await
            }
            Self::Thoughts | Self::MangaThoughts => thoughts::collect(conn, self, target).await,
            Self::Weekend | Self::MangaWeekend => {
                picks::weekend(conn, self.channel(), day, target).await
            }
        }
    }
    async fn prepare(
        self,
        db: &PgPool,
        llm: &Llm,
        bin: &str,
        (site, app): (Option<&str>, Option<&str>),
        job: &Job,
    ) -> anyhow::Result<Edition> {
        let site = Site::new(site, app, self.code());
        match self {
            Self::Binge => binge::prepare(db, llm, bin, site, job).await,
            Self::Focus => focus::prepare(db, llm, bin, site, job).await,
            Self::News
            | Self::Details
            | Self::Microscope
            | Self::MangaNews
            | Self::MangaDetails
            | Self::MangaMicroscope => stories::prepare(db, llm, bin, site, job).await,
            Self::Note | Self::MangaNote => note::prepare(db, llm, bin, site, job).await,
            Self::MangaAfter => read_on::prepare(db, llm, bin, site, job).await,
            Self::MangaChapters => chapters::prepare(db, llm, bin, site, job).await,
            Self::Recap | Self::MangaRecap => thoughts::prepare_recap(db, llm, bin, job).await,
            Self::Thoughts | Self::MangaThoughts => thoughts::prepare(db, llm, bin, job).await,
            Self::Hidden | Self::Weekend | Self::MangaHidden | Self::MangaWeekend => {
                picks::prepare(db, llm, bin, site, job).await
            }
        }
    }
    async fn recheck(self, conn: &mut PgConnection, id: i64) -> Result<Check, sqlx::Error> {
        match self {
            Self::Binge => binge::recheck(conn, id).await,
            Self::Focus => focus::recheck(conn, id).await,
            Self::News
            | Self::Details
            | Self::Microscope
            | Self::Note
            | Self::MangaNews
            | Self::MangaDetails
            | Self::MangaMicroscope
            | Self::MangaNote => titles::still_visible(conn, id).await,
            Self::MangaAfter | Self::MangaChapters => titles::keep_visible(conn, id).await,
            // мнение не устаревает, итоги опроса закрыты
            Self::Recap | Self::Thoughts | Self::MangaRecap | Self::MangaThoughts => {
                Ok(Check::Valid)
            }
            Self::Hidden | Self::Weekend | Self::MangaHidden | Self::MangaWeekend => {
                picks::recheck(conn, id).await
            }
        }
    }
}
