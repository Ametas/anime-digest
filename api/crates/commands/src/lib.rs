//! Грамматика команд дневника: текст → намерения, возможные названия и непонятые фрагменты. Правила и фразы — `docs/voice-commands.md`.
//!
//! Чистая функция: каталога и дневника она не знает, поэтому не решает, какой тайтл имелся в виду. Вместо этого отдаёт всё, что нужно
//! для решения: [`Mention::readings`] — варианты прочтения названия по убыванию предпочтения, [`Parsed::wider`] — куски фразы,
//! где название могло захватить слова команды («Второй сезон любви»). Если такой кусок полностью совпал с названием из каталога, фразу
//! разбирают заново, передав его в `titles`.
//!
//! Порядок работы: [`tokens`] — слова с позициями, [`marks`] — выражения грамматики по словарям [`ru`] и [`en`], [`clauses`] — части
//! фразы, [`resolve`] — значения намерения, [`assemble`] — части в упоминания тайтлов.

mod assemble;
mod clauses;
mod en;
mod marks;
mod numbers;
mod resolve;
mod ru;
pub mod titles;
mod tokens;

use anime_core::diary::Status;

/// Язык грамматики. Язык интерфейса и названий он не задаёт.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

/// Полуинтервал в кодовых точках исходной фразы.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// Число без единицы: «Фрирен 9», «нет, три», «первый».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Number {
    pub value: i32,
    pub ordinal: bool,
}

/// Возможное название, как оно сказано.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub span: Span,
    /// То же без числа на конце. Пробуем, если с числом ничего не нашлось.
    pub bare: Option<Bare>,
}

/// Название без числа на конце. Само число остаётся без единицы: серия это, оценка или сезон, решает вызывающий.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bare {
    pub text: String,
    pub number: Number,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Steps {
    /// «Ещё две», «минус одна», «следующая серия».
    Delta(i32),
    /// Номер серии: «на пятнадцатой», «пятую серию», «всего три».
    Progress(i32),
    /// «Посмотрел пять серий»: прибавка это или итог, зависит от прогресса, см. [`counted`].
    Count(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    /// Значение как сказано: вне 1–10 не округляем, ошибку покажет строка.
    Set(i32),
    Clear,
}

/// Действие со строкой открытого черновика. Без черновика запись не удаляем.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    Exclude,
    Restore,
}

/// Одно намерение и тайтлы, к которым оно относится.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    pub span: Span,
    /// Варианты прочтения: сначала остаток целиком, потом разделённый по «и» и запятым. Берётся первый, где нашлось каждое название.
    /// Пусто — название не сказано, намерение относится к активной строке. Общая [`Self::rating`] на два названия требует уточнения.
    pub readings: Vec<Vec<Name>>,
    pub season: Option<i32>,
    pub part: Option<i32>,
    pub year: Option<i32>,
    pub steps: Option<Steps>,
    /// «До конца» и «досмотрел» — `completed`.
    pub status: Option<Status>,
    pub rating: Option<Rating>,
    pub row: Option<RowAction>,
    /// Число без единицы и без названия рядом.
    pub number: Option<Number>,
}

/// Почему фрагмент не стал намерением. Коды — `unparsed[].code` контракта.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Unknown,
    Negated,
    Delete,
    Manga,
    Bulk,
    Note,
}

impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Reason::Unknown => "unknown",
            Reason::Negated => "negated",
            Reason::Delete => "unsupported_delete",
            Reason::Manga => "unsupported_manga",
            Reason::Bulk => "unsupported_bulk",
            Reason::Note => "unsupported_note",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unparsed {
    pub reason: Reason,
    pub span: Span,
}

/// Слова о самом окне, а не о тайтле.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// «Отмена», «не надо»: сбросить черновик.
    Cancel,
    /// «Записать»: голос не сохраняет, просим нажать кнопку.
    Save,
    /// Одно «нет»: отменить текущее уточнение.
    No,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parsed {
    pub control: Option<Control>,
    /// Фраза началась с «нет, …»: она исправляет черновик, а не добавляет к нему.
    pub correction: bool,
    pub mentions: Vec<Mention>,
    pub unparsed: Vec<Unparsed>,
    /// Возможные названия вместе со словами команды рядом. Отдельно искать их не нужно: такой тайтл приходит среди кандидатов по обычному
    /// названию, остаётся сравнить. Полное совпадение сильнее команды.
    pub wider: Vec<Name>,
}

/// Разобрать фразу. `titles` — куски, про которые уже известно, что это полные названия: слова команд внутри них не ищем.
pub fn parse(text: &str, lang: Lang, titles: &[Span]) -> Parsed {
    let tokens = tokens::split(text, lang);
    if let Some(control) = marks::control(&tokens, lang) {
        return Parsed {
            control: Some(control),
            ..Parsed::default()
        };
    }
    let (correction, skip) = marks::correction(&tokens, lang);
    let clauses = clauses::split(&tokens, skip, lang, titles);
    Parsed {
        correction,
        ..assemble::assemble(text, &tokens, clauses, lang)
    }
}

/// Что значит «посмотрел `n` серий» при известном прогрессе.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    Delta(i32),
    Progress(i32),
    /// Непонятно, «ещё три» или «всего три»: вопрос `delta_or_total`.
    Ask,
}

/// `progress` — `None`, если записи нет.
pub fn counted(n: i32, progress: Option<i32>) -> Counted {
    match progress.unwrap_or(0) {
        0 => Counted::Progress(n),
        p if p > n => Counted::Delta(n),
        _ => Counted::Ask,
    }
}
