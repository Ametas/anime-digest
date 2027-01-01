//! Контракт команд дневника (`docs/voice-commands.md`, «Контракт черновика»): что присылает окно и что получает.
//!
//! Содержимое запроса не попадает ни в ошибки, ни в журналы: у этих типов намеренно нет `Debug`.

use anime_mascots::Mascot;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{
    super::{Status, double_option},
    choose::TitleOption,
};

/// Длина фразы в кодовых точках.
pub const MAX_CHARS: usize = 500;
/// Строк и вопросов в черновике вместе.
pub const MAX_ROWS: usize = 5;
pub const PER_MINUTE: u32 = 30;
pub const MAX_BODY_BYTES: usize = 32 * 1024;

/// Доступ к командам дневника и их границы.
#[derive(Serialize, ToSchema)]
pub struct CommandAccess {
    /// Языки грамматики.
    pub languages: Vec<CommandLang>,
    /// Маскот дня: он говорит в окне команд.
    pub mascot: Mascot,
    /// Показывать ли микрофон. Ввод текстом доступен всегда.
    pub voice: bool,
    pub max_chars: usize,
    pub max_rows: usize,
    pub max_options: usize,
    pub requests_per_minute: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandLang {
    Ru,
    En,
}

/// Фраза или правка карточки. Ровно одно из `text` и `edit`.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewCommand {
    /// Язык грамматики. Названия приходят на языке профиля.
    pub lang: CommandLang,
    /// 1–500 символов.
    pub text: Option<String>,
    /// Требует `draft`.
    pub edit: Option<CommandEdit>,
    /// Весь несохранённый черновик; у новой команды отсутствует.
    pub draft: Option<CommandDraft>,
}

/// Правка без разбора фразы: ровно одна из форм `select`, `set`, `query`, `choice` с `id` строки или вопроса либо `refresh` без `id`.
#[derive(Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandEdit {
    pub id: Option<String>,
    /// Выбран тайтл, сезон или результат поиска у источника.
    pub select: Option<CommandTarget>,
    /// Значения с карточки: заменяют соответствующее намерение.
    pub set: Option<CommandIntent>,
    /// Уточнённое название; намерение сохраняется.
    pub query: Option<String>,
    /// Год к `query`.
    pub year: Option<i32>,
    /// Ответ на вопрос о действии.
    pub choice: Option<CommandChoice>,
    /// Пересчёт без изменений.
    #[serde(default)]
    pub refresh: bool,
}

/// Тайтл каталога (`title_id`) либо запись источника (`source` и `external_id`).
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandTarget {
    pub title_id: Option<i64>,
    pub source: Option<String>,
    pub external_id: Option<String>,
}

/// Что сделать с записью. Нет поля — не менять.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandIntent {
    /// Прибавить серий. Вместе с `progress` не бывает.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta: Option<i32>,
    /// Номер серии.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<i32>,
    /// «Посмотрел N серий», пока тайтл не выбран: прибавка это или итог, зависит от записи. Бывает только у вопросов.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    /// `null` — снять оценку. Значение вне 1–10 приходит вместе с `issue: rating_range`.
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(value_type = Option<i32>, nullable = true)]
    pub rating: Option<Option<i32>>,
}

#[derive(Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandDraft {
    #[serde(default)]
    pub rows: Vec<DraftRow>,
    #[serde(default)]
    pub questions: Vec<DraftQuestion>,
    /// Строка или вопрос, к которым относится реплика без названия.
    pub focus: Option<String>,
    /// Какое число в фокусе: к нему относится «нет, три».
    pub field: Option<CommandField>,
    /// Последний номер строки, который окно уже показывало, в том числе у сохранённых: новые строки получат следующие.
    pub last_id: Option<u32>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DraftRow {
    pub id: String,
    pub title_id: Option<i64>,
    pub source: Option<String>,
    pub external_id: Option<String>,
    pub intent: CommandIntent,
    /// Запись, которую видел человек: нужна только для сравнения с текущей.
    pub before: Option<CommandValues>,
    pub updated_at: Option<DateTime<Utc>>,
    /// Строка не исключена из сохранения.
    pub included: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DraftQuestion {
    pub id: String,
    pub code: CommandQuestionCode,
    pub query: Option<String>,
    pub intent: CommandIntent,
    pub value: Option<i32>,
    /// Показанные варианты в том же порядке.
    #[serde(default)]
    pub options: Vec<DraftOption>,
    #[serde(default)]
    pub rows: Vec<String>,
    #[serde(default)]
    pub more: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DraftOption {
    pub title_id: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandField {
    Delta,
    Progress,
    Rating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandQuestionCode {
    ChooseTitle,
    ChooseSeason,
    ChoosePart,
    /// Тайтла с таким названием нет.
    NotFound,
    /// Какой из строк `rows` поставить оценку `value`.
    RatingTarget,
    /// К какой из строк `rows` относится `intent`.
    RowTarget,
    /// «Ещё две» для тайтла не из дневника.
    StartFromZero,
    /// «Посмотрел три серии»: ещё три или всего три.
    DeltaOrTotal,
    /// «До конца», а конец неизвестен или ещё не вышел.
    OngoingEnd,
    /// Число `value` без единицы.
    EpisodeOrRating,
    /// Оценка `value` тайтлу, который ещё не смотрели.
    RatingNeedsStatus,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandChoice {
    StartZero,
    Skip,
    Delta,
    Total,
    Aired,
    Complete,
    Episode,
    Rating,
    StartWatching,
}

/// Черновик целиком. В дневнике ничего не изменилось.
#[derive(Default, Serialize, ToSchema)]
pub struct CommandPreview {
    pub rows: Vec<CommandRow>,
    pub questions: Vec<CommandQuestion>,
    pub unparsed: Vec<CommandUnparsed>,
    /// Ответ на слова о самом окне.
    pub notice: Option<CommandNotice>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandNotice {
    /// «Отмена»: черновик сброшен.
    Cancelled,
    /// «Записать»: сохраняет только кнопка.
    PressSave,
    /// «Нет»: уточнение снято, черновик прежний.
    Kept,
}

#[derive(Serialize, ToSchema)]
pub struct CommandRow {
    /// Уникален в окне и хранит порядок упоминания.
    pub id: String,
    pub action: CommandAction,
    pub title_id: Option<i64>,
    /// Вместе с `external_id` — только у `create_from_source`.
    pub source: Option<String>,
    pub external_id: Option<String>,
    pub display_name: String,
    pub year: Option<i32>,
    pub season: Option<i32>,
    pub part: Option<i32>,
    pub image_url: Option<String>,
    pub episodes_total: Option<i32>,
    /// До какой серии можно отметить; `null` — неизвестно.
    pub ceiling: Option<i32>,
    pub intent: CommandIntent,
    /// `null` — записи нет.
    pub before: Option<CommandValues>,
    pub updated_at: Option<DateTime<Utc>>,
    /// Тело изменения: только абсолютные значения.
    pub patch: Option<CommandPatch>,
    pub after: Option<CommandValues>,
    /// Пусто — «Уже так».
    pub changed: Vec<CommandChange>,
    /// Дата начала или завершения сотрётся.
    pub dates_reset: bool,
    /// Записать строку с `issue` нельзя.
    pub issue: Option<CommandIssue>,
    pub included: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandAction {
    Patch,
    Create,
    CreateFromSource,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandValues {
    pub progress: i32,
    pub status: Status,
    pub rating: Option<i16>,
}

#[derive(Serialize, ToSchema)]
pub struct CommandPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<i16>, nullable = true)]
    pub rating: Option<Option<i16>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandChange {
    Progress,
    Status,
    Rating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandIssue {
    ProgressAboveCeiling,
    ProgressNegative,
    RatingRange,
    RatingOnPlanned,
    PlannedWithProgress,
    /// Запись изменилась, пока черновик был открыт; строка уже пересчитана.
    StaleEntry,
    /// Снять оценку можно только у записи.
    NotInDiary,
    /// Тайтл из источника команда добавляет только в планы.
    SourcePlannedOnly,
}

#[derive(Serialize, ToSchema)]
pub struct CommandQuestion {
    pub id: String,
    pub code: CommandQuestionCode,
    /// Название, как его сказали.
    pub query: Option<String>,
    pub intent: CommandIntent,
    pub value: Option<i32>,
    pub options: Vec<TitleOption>,
    pub choices: Vec<CommandChoice>,
    pub rows: Vec<String>,
    /// Подошло больше, чем показано: предложить уточнить год.
    pub more: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandUnparsedCode {
    Unclear,
    Negated,
    UnsupportedDelete,
    UnsupportedManga,
    UnsupportedBulk,
    UnsupportedNote,
    /// Слишком много тайтлов за раз: попросить разбить команду.
    TooMany,
    /// Не сказано, к какому тайтлу это относится.
    NoTitle,
    /// Тайтл назван, а что с ним сделать — нет.
    NoAction,
    /// Одна оценка на несколько тайтлов.
    SharedRating,
}

/// Фрагмент последней фразы: полуинтервал в кодовых точках.
#[derive(Serialize, ToSchema)]
pub struct CommandUnparsed {
    pub code: CommandUnparsedCode,
    pub start: usize,
    pub end: usize,
}
