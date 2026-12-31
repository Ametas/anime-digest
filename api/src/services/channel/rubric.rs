//! Рубрики редакции: коды, названия и канал. Нужны и API (лента сайта, советы маскотов), и сервису публикаций; правила сборки выпусков — у него.
use super::EditorialChannel;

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
    /// Канал манги: «Особенности тайтлов».
    MangaDetails,
    /// Канал манги: «За пределами популярного».
    MangaHidden,
    /// Канал манги: «Манга под микроскопом».
    MangaMicroscope,
    /// Канал манги: новость источника.
    MangaNews,
    /// Канал манги: свой пост владельца.
    MangaNote,
    /// Канал манги: «Итоги и реакции».
    MangaRecap,
    /// Канал манги: «Мысли вслух».
    MangaThoughts,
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

impl EditorialRubric {
    pub const ALL: &[Self] = &[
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
        Self::MangaThoughts,
        Self::MangaRecap,
        Self::MangaNews,
        Self::MangaDetails,
        Self::MangaMicroscope,
    ];
    pub fn channel(self) -> EditorialChannel {
        if self.code().starts_with("manga_") {
            EditorialChannel::Manga
        } else {
            EditorialChannel::Anime
        }
    }
    /// Такая же рубрика канала аниме (у рубрик аниме — она сама): правила, поза и запасные реплики у них общие. У ежедневных глав пары нет, они ближе к дайджесту.
    pub fn twin(self) -> Option<Self> {
        match self {
            Self::MangaChapters => None,
            Self::MangaAfter => Some(Self::Binge),
            Self::MangaHidden => Some(Self::Hidden),
            Self::MangaNote => Some(Self::Note),
            Self::MangaThoughts => Some(Self::Thoughts),
            Self::MangaRecap => Some(Self::Recap),
            Self::MangaNews => Some(Self::News),
            Self::MangaDetails => Some(Self::Details),
            Self::MangaMicroscope => Some(Self::Microscope),
            Self::MangaWeekend => Some(Self::Weekend),
            own => Some(own),
        }
    }
    pub fn codes() -> Vec<&'static str> {
        Self::ALL.iter().map(|r| r.code()).collect()
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Binge => "binge",
            Self::Focus => "focus",
            Self::Hidden => "hidden",
            Self::Details => "details",
            Self::MangaAfter => "manga_after",
            Self::MangaChapters => "manga_chapters",
            Self::MangaDetails => "manga_details",
            Self::MangaHidden => "manga_hidden",
            Self::MangaMicroscope => "manga_microscope",
            Self::MangaNews => "manga_news",
            Self::MangaRecap => "manga_recap",
            Self::MangaThoughts => "manga_thoughts",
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
    pub fn recommending() -> Vec<&'static str> {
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
    pub fn title(code: &str) -> Option<&'static str> {
        Self::ALL
            .iter()
            .find(|r| r.code() == code)
            .map(|r| r.topic())
    }
    pub fn topic(self) -> &'static str {
        match self {
            Self::Binge => "Залпом",
            Self::Focus => "В фокусе недели",
            Self::Hidden => "За пределами популярного",
            Self::Details => "Особенности тайтлов",
            Self::MangaAfter => "Манга · После финала",
            Self::MangaChapters => "Манга · Новые главы",
            Self::MangaDetails => "Манга · Особенности тайтлов",
            Self::MangaMicroscope => "Манга · Под микроскопом",
            Self::MangaNews => "Манга · Новости",
            Self::MangaRecap => "Манга · Итоги и реакции",
            Self::MangaThoughts => "Манга · Мысли вслух",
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
}
