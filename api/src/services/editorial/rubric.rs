//! Единственная точка выбора правил рубрики. Очередь хранит непрозрачный снимок.
use super::card::Site;
use super::preparation::{Edition, Job};
use super::*;
#[derive(
    Default,
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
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
    /// «Особенности тайтлов»: как это делали.
    Details,
    /// «В фокусе недели».
    Focus,
    /// «За пределами популярного».
    Hidden,
    /// Канал манги: «После финала» — с какой главы читать после сезона.
    MangaAfter,
    /// Канал манги: главы, которые вышли накануне.
    MangaChapters,
    /// Канал манги: «За пределами популярного».
    MangaHidden,
    /// Канал манги: свой пост владельца.
    MangaNote,
    /// Канал манги: «Что почитать на выходных».
    MangaWeekend,
    /// «Аниме под микроскопом»: как это устроено.
    Microscope,
    /// Новость источника в пересказе маскота.
    News,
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
    pub(in crate::services) const ALL: &[Self] = &[
        Self::Binge,
        Self::Focus,
        Self::Hidden,
        Self::Weekend,
        Self::Note,
        Self::Thoughts,
        Self::Recap,
        Self::News,
        Self::Details,
        Self::Microscope,
        Self::MangaChapters,
        Self::MangaAfter,
        Self::MangaHidden,
        Self::MangaWeekend,
        Self::MangaNote,
    ];
    pub fn channel(self) -> EditorialChannel {
        match self {
            Self::MangaAfter
            | Self::MangaChapters
            | Self::MangaHidden
            | Self::MangaNote
            | Self::MangaWeekend => EditorialChannel::Manga,
            _ => EditorialChannel::Anime,
        }
    }
    /// Такая же по духу рубрика канала аниме: по ней выбираются поза и запасные реплики. У ежедневных глав пары нет, они ближе к дайджесту.
    pub(in crate::services) fn twin(self) -> Option<Self> {
        match self {
            Self::MangaChapters => None,
            Self::MangaAfter => Some(Self::Binge),
            Self::MangaHidden => Some(Self::Hidden),
            Self::MangaNote => Some(Self::Note),
            Self::MangaWeekend => Some(Self::Weekend),
            own => Some(own),
        }
    }
    pub(super) fn codes() -> Vec<&'static str> {
        Self::ALL.iter().map(|r| r.code()).collect()
    }
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Binge => "binge",
            Self::Focus => "focus",
            Self::Hidden => "hidden",
            Self::Details => "details",
            Self::MangaAfter => "manga_after",
            Self::MangaChapters => "manga_chapters",
            Self::MangaHidden => "manga_hidden",
            Self::MangaNote => "manga_note",
            Self::MangaWeekend => "manga_weekend",
            Self::Microscope => "microscope",
            Self::News => "news",
            Self::Note => "note",
            Self::Recap => "recap",
            Self::Thoughts => "thoughts",
            Self::Weekend => "weekend",
        }
    }
    /// Рубрики, где маскот советует посмотреть тайтл. Новости, рассуждения и факты о нём рассказывают, но не советуют.
    pub(in crate::services) fn recommending() -> Vec<&'static str> {
        Self::ALL
            .iter()
            .filter(|r| {
                matches!(
                    r,
                    Self::Binge
                        | Self::Focus
                        | Self::Hidden
                        | Self::Weekend
                        | Self::MangaAfter
                        | Self::MangaHidden
                        | Self::MangaWeekend
                )
            })
            .map(|r| r.code())
            .collect()
    }
    /// Название рубрики по коду из базы.
    pub(in crate::services) fn title(code: &str) -> Option<&'static str> {
        Self::ALL
            .iter()
            .find(|r| r.code() == code)
            .map(|r| r.topic())
    }
    pub(super) fn topic(self) -> &'static str {
        match self {
            Self::Binge => "Залпом",
            Self::Focus => "В фокусе недели",
            Self::Hidden => "За пределами популярного",
            Self::Details => "Особенности тайтлов",
            Self::MangaAfter => "Манга · После финала",
            Self::MangaChapters => "Манга · Новые главы",
            Self::MangaHidden => "Манга · За пределами популярного",
            Self::MangaNote => "Манга · Свой пост",
            Self::MangaWeekend => "Манга · На выходных",
            Self::Microscope => "Под микроскопом",
            Self::News => "Новости",
            Self::Note => "Свой пост",
            Self::Recap => "Итоги и реакции",
            Self::Thoughts => "Мысли вслух",
            Self::Weekend => "На выходных",
        }
    }
    /// Стандартный план недели: дни и время выхода, к нему можно вернуться из админки.
    pub(super) fn standard(self) -> (&'static [i16], i16) {
        const EVENING: i16 = 19 * 60;
        match self {
            Self::Binge => (&[6], 16 * 60),
            Self::News => (&[2, 5], 14 * 60),
            Self::Focus => (&[1], EVENING),
            Self::Details => (&[2], EVENING),
            Self::Hidden => (&[3], EVENING),
            Self::Thoughts => (&[4], EVENING),
            Self::Weekend => (&[5], EVENING),
            Self::Microscope => (&[6], EVENING),
            Self::Recap => (&[7], EVENING),
            Self::Note | Self::MangaNote => (&[], EVENING),
            Self::MangaChapters => (&[1, 2, 3, 4, 5, 6, 7], 10 * 60),
            Self::MangaAfter => (&[1], EVENING),
            Self::MangaHidden => (&[3], EVENING),
            Self::MangaWeekend => (&[5], EVENING),
        }
    }
    /// С какой минуты искать материал к выпуску в `publish`: с запасом на одобрение, но не раньше восьми утра.
    /// Новостям и «Залпом» хватает трёх часов, чтобы материал был свежим.
    pub(super) fn collect_minute(self, publish: i16) -> i16 {
        let ahead = match self {
            // собирать нечего
            Self::Note | Self::MangaNote => return publish,
            Self::Binge | Self::News | Self::MangaChapters => 3 * 60,
            _ => 7 * 60,
        };
        (publish - ahead).max(8 * 60).min(publish - 60)
    }
    /// Пост целиком пишет модель, запасного текста нет.
    pub(super) fn written(self) -> bool {
        matches!(
            self,
            Self::Thoughts | Self::Recap | Self::News | Self::Details | Self::Microscope
        )
    }
    /// Рубрике нужен запас тем.
    pub(super) fn themed(self) -> bool {
        matches!(self, Self::Thoughts | Self::Details | Self::Microscope)
    }
    /// Может ли автор обратиться к коллеге. «Итоги» и так отвечают ему, а «Свой пост» пишет владелец.
    pub(super) fn talkative(self) -> bool {
        !matches!(self, Self::Recap | Self::Note | Self::MangaNote)
    }
    /// Необязательные действия модератора: `rewrite` — новая реплика, `reselect` — другой набор тайтлов на тот же день.
    pub(super) fn actions(self, facts: &serde_json::Value) -> &'static [&'static str] {
        match self {
            Self::Note | Self::MangaNote if !note::retold(facts) => &[],
            Self::Hidden | Self::Weekend | Self::MangaHidden | Self::MangaWeekend => {
                &["rewrite", "reselect"]
            }
            _ => &["rewrite"],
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
            Self::Hidden | Self::MangaHidden => {
                picks::hidden(conn, self.channel(), day, target).await
            }
            Self::MangaAfter => read_on::collect(conn, day, target).await,
            Self::MangaChapters => chapters::collect(conn, day, target).await,
            Self::News => stories::collect_news(conn, day).await,
            Self::Details | Self::Microscope => stories::collect(conn, self, target).await,
            Self::Note | Self::MangaNote => Ok(None),
            Self::Recap => thoughts::collect_recap(conn, day, target).await,
            Self::Thoughts => thoughts::collect(conn, target).await,
            Self::Weekend | Self::MangaWeekend => {
                picks::weekend(conn, self.channel(), day, target).await
            }
        }
    }
    pub(super) async fn prepare(
        self,
        db: &PgPool,
        llm: &Llm,
        bin: &str,
        (site, app): (Option<&str>, Option<&str>),
        job: &Job,
    ) -> anyhow::Result<Edition> {
        let site = site.map(|base| Site {
            base,
            app,
            rubric: self.code(),
        });
        match self {
            Self::Binge => binge::prepare(db, llm, bin, site, job).await,
            Self::Focus => focus::prepare(db, llm, bin, site, job).await,
            Self::News | Self::Details | Self::Microscope => {
                stories::prepare(db, llm, bin, site, job).await
            }
            Self::Note | Self::MangaNote => note::prepare(db, llm, bin, site, job).await,
            Self::MangaAfter => read_on::prepare(db, llm, bin, site, job).await,
            Self::MangaChapters => chapters::prepare(db, llm, bin, site, job).await,
            Self::Recap => thoughts::prepare_recap(db, llm, bin, job).await,
            Self::Thoughts => thoughts::prepare(db, llm, bin, job).await,
            Self::Hidden | Self::Weekend | Self::MangaHidden | Self::MangaWeekend => {
                picks::prepare(db, llm, bin, site, job).await
            }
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
            Self::News | Self::Details | Self::Microscope | Self::Note | Self::MangaNote => {
                titles::still_visible(conn, id).await
            }
            Self::MangaAfter | Self::MangaChapters => titles::keep_visible(conn, id).await,
            // мнение не устаревает, итоги опроса закрыты
            Self::Recap | Self::Thoughts => Ok(Check::Valid),
            Self::Hidden | Self::Weekend | Self::MangaHidden | Self::MangaWeekend => {
                picks::recheck(conn, id).await
            }
        }
    }
}
