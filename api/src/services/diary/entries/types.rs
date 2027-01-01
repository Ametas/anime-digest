use super::*;

pub const MAX_PAGE: i64 = 50;

pub(super) const DEFAULT_PAGE: i64 = 8;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Entry {
    pub title: TitleBrief,
    pub status: Status,
    /// Просмотрено серий; у манги — прочитано глав.
    pub progress: i32,
    /// Прочитано томов; поля нет — это аниме.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress_volumes: Option<i32>,
    /// Манга: первые столько глав знакомы только по аниме и прочитанными не считаются. Поля нет — таких глав нет.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known_chapters: Option<i32>,
    pub rating: Option<i16>,
    pub note: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    /// Маскот, по чьему совету (в канале или в чате) тайтл попал в дневник; `null` — сам.
    pub advised_by: Option<Mascot>,
    /// Истинно только в ответе на запрос, который перевёл запись в `completed` (бот предлагает оценку).
    pub completed_now: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreateResult {
    /// `false`, если запись по этому тайтлу уже была (возвращена существующая без изменений).
    pub created: bool,
    pub entry: Entry,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateEntry {
    pub title_id: i64,
    /// По умолчанию `planned`.
    pub status: Option<Status>,
    pub progress: Option<i32>,
    /// Прочитано томов (только манга).
    pub progress_volumes: Option<i32>,
    pub rating: Option<i16>,
    pub note: Option<String>,
}

/// Изменение записи: абсолютные значения. Отсутствующее поле не меняется; `null` у `rating` и `note` очищает.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchEntry {
    pub status: Option<Status>,
    /// На какой серии (у манги — главе) пользователь остановился (целевое значение, а не «+1»).
    pub progress: Option<i32>,
    /// Прочитано томов (только манга); из главы не выводится.
    pub progress_volumes: Option<i32>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<i16>, nullable = true)]
    pub rating: Option<Option<i16>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>, nullable = true)]
    pub note: Option<Option<String>>,
    /// Версия записи (`updated_at`), которую видел человек. Запись с тех пор изменилась — `409`, ничего не сохранено. Без поля версия не проверяется.
    pub expected_updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Default, Serialize, ToSchema)]
pub struct StatusCounts {
    pub planned: i64,
    pub watching: i64,
    pub completed: i64,
    pub on_hold: i64,
    pub dropped: i64,
}

impl StatusCounts {
    /// Всего записей по всем статусам.
    pub fn total(&self) -> i64 {
        self.planned + self.watching + self.completed + self.on_hold + self.dropped
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Summary {
    pub counts: StatusCounts,
    /// Видимых записей всего.
    pub total: i64,
    /// Те же счётчики в строках списка, сгруппированного по франшизам (`GET /me/diary/groups`): франшиза с несколькими записями — одна строка,
    /// она считается в каждом статусе, в котором у неё есть запись.
    pub grouped: StatusCounts,
    /// Строк в списке по франшизам на вкладке «Все».
    pub grouped_total: i64,
    /// Лимит записей на тарифе; пусто = безлимит.
    pub limit: Option<i64>,
    /// Сколько записей занято по счётчику лимита.
    pub used: i64,
    pub remaining: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EntryPage {
    pub items: Vec<Entry>,
    /// Курсор следующей страницы; пусто на последней. Непрозрачная строка: передавайте как есть.
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    /// Недавно изменённые первыми.
    Recent,
    /// По названию.
    Name,
}

/// Соседи записи по франшизе для кнопок «Пред» и «След»: только записи дневника этого пользователя в порядке выхода.
#[derive(Debug, Serialize, ToSchema)]
pub struct EntryNeighbors {
    /// Предыдущая по выходу запись пользователя в той же франшизе.
    pub prev_title_id: Option<i64>,
    /// Следующая по выходу запись пользователя в той же франшизе.
    pub next_title_id: Option<i64>,
    /// Номер этой записи среди записей пользователя во франшизе (с 1); 0 — тайтл не во франшизе или записи нет.
    pub index: i32,
    /// Сколько записей пользователя во франшизе; 0 — тайтл не во франшизе. Соседей нет, пока записей меньше двух.
    pub total: i32,
    /// Тайтлы всех записей пользователя во франшизе в порядке выхода (`title_ids[index - 1]` — эта запись): по ним открывается переход сразу
    /// на нужный номер. Пусто, пока записей меньше двух.
    pub title_ids: Vec<i64>,
}

/// Фильтры списков дневника: вкладка (статус), жанр каталога, оценка и «только отслеживаемые». Пустые поля — «все».
#[derive(Debug, Clone, Copy, Default)]
pub struct ListFilter {
    /// Раздел дневника: аниме (по умолчанию) или манга.
    pub media: MediaType,
    pub status: Option<Status>,
    pub genre: Option<i64>,
    pub rating: Option<i16>,
    /// Только тайтлы с подпиской на выход серий или озвучки.
    pub tracked: bool,
}

impl ListFilter {
    /// Оценка в списке допустима только 1..10.
    pub fn validate(&self) -> Result<(), ApiError> {
        match self.rating {
            Some(r) if !(1..=10).contains(&r) => {
                Err(ApiError::invalid("rating must be between 1 and 10"))
            }
            _ => Ok(()),
        }
    }
}
