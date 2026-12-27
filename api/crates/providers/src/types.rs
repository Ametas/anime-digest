//! Провайдер-нейтральные типы: то, что любой источник превращает в единый вид, а каталог принимает, не зная об источнике.
//!
//! Нормализация (канонический словарь типов, статусов выхода и статусов списка) — ответственность адаптера. Запись
//! [`SourceTitle`] хранится в `catalog.source_records.payload` как есть: это **нормализованная** запись, а не сырой ответ, поэтому
//! потоковые ссылки и торренты в базу попасть не могут (у типа просто нет такого поля).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// Канонические коды видов (словарь Shikimori, которым уже пользуются метки бота).
pub const KINDS: [&str; 9] = [
    "tv",
    "movie",
    "ova",
    "ona",
    "special",
    "tv_special",
    "music",
    "pv",
    "cm",
];

/// Виды манги: манхва, маньхуа и ранобэ — тоже она (`media_type = 'manga'`), различает их только вид.
pub const MANGA_KINDS: [&str; 7] = [
    "manga",
    "manhwa",
    "manhua",
    "light_novel",
    "novel",
    "one_shot",
    "doujin",
];

/// Что за произведение: колонка `media_type` каталога.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum MediaType {
    #[default]
    Anime,
    /// Манга, манхва, маньхуа и ранобэ.
    Manga,
}

impl MediaType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Anime => "anime",
            Self::Manga => "manga",
        }
    }

    /// Значение колонки `media_type`; всё, кроме манги, — аниме.
    pub fn from_column(s: &str) -> Self {
        if s == "manga" {
            Self::Manga
        } else {
            Self::Anime
        }
    }

    pub fn is_anime(&self) -> bool {
        *self == Self::Anime
    }
}

/// Для строк базы (`sqlx`: `try_from = "String"`).
impl From<String> for MediaType {
    fn from(s: String) -> Self {
        Self::from_column(&s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseStatus {
    Anons,
    Ongoing,
    Released,
    /// Выход приостановлен (бывает только у манги).
    Paused,
    /// Выход прекращён, продолжения не будет (только у манги).
    Discontinued,
}

impl ReleaseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anons => "anons",
            Self::Ongoing => "ongoing",
            Self::Released => "released",
            Self::Paused => "paused",
            Self::Discontinued => "discontinued",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameKind {
    /// Основное название на своём языке (русское у Shikimori и AniLiberty).
    Main,
    /// Оригинальное (романдзи или английское, как у источника).
    Orig,
    Synonym,
}

impl NameKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Orig => "orig",
            Self::Synonym => "synonym",
        }
    }
}

/// Кадр из тайтла.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screenshot {
    /// Идентификатор кадра у источника.
    pub id: String,
    /// Полный размер.
    pub url: String,
    /// Уменьшенный, для сетки.
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NameEntry {
    pub name: String,
    pub kind: NameKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenreEntry {
    /// Ключ жанра у провайдера (id Shikimori, название у AniList и т. п.).
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_ru: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
}

/// Перекрёстная ссылка на тот же тайтл в другом источнике.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossId {
    pub provider: String,
    pub id: String,
}

/// Нормализованная запись тайтла у одного провайдера.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceTitle {
    pub provider: String,
    pub external_id: String,
    /// Аниме в сохранённую запись не пишется: у прежних записей поля нет, и их отпечаток не должен измениться.
    #[serde(skip_serializing_if = "MediaType::is_anime")]
    pub media: MediaType,
    pub names: Vec<NameEntry>,
    /// Канонический вид из [`KINDS`]; неизвестное — `None`.
    pub kind: Option<String>,
    pub release_status: Option<ReleaseStatus>,
    pub episodes_total: Option<i32>,
    pub episodes_aired: Option<i32>,
    /// Глав и томов всего (только манга; у выходящей источник обычно не знает).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapters_total: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volumes_total: Option<i32>,
    pub duration_min: Option<i32>,
    pub aired_on: Option<NaiveDate>,
    /// Год выхода, если полной даты нет (Annict: год сезона, AniLiberty: `year`). Не заменяет `aired_on` и в каталог не пишется: нужен для показа в результатах.
    pub year: Option<i32>,
    /// Следующая серия в Японии.
    pub next_episode_at: Option<DateTime<Utc>>,
    /// Номер этой серии, если источник его знает (иначе — число вышедших + 1).
    pub next_episode: Option<i32>,
    pub score: Option<f64>,
    pub description: Option<String>,
    pub poster_url: Option<String>,
    /// Возрастной рейтинг как у источника (`pg_13`, `R16_PLUS`, ...); для показа и справки, правило 18+ использует `adult`.
    pub age_rating: Option<String>,
    /// Голос источника о 18+: `Some(true)` — источник считает тайтл взрослым; `None` — нет сведений (это не голос «за»).
    pub adult: Option<bool>,
    pub genres: Vec<GenreEntry>,
    pub popularity: Option<i32>,
    pub cross_ids: Vec<CrossId>,
    /// Слаг франшизы у источника (для будущей группировки).
    pub franchise: Option<String>,
    /// Манга: номера следующих частей у источника (пусто — продолжения нет). `None` — источник о связях не сообщал: аниме и записи до 25.12.2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequels: Option<Vec<String>>,
    /// Аниме: номера манги и ранобэ, по которым оно снято. `None` — источник о связях не сообщал.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapted_from: Option<Vec<String>>,
    /// Аниме: откуда сюжет (`manga`, `light_novel`, `original`, ...), как у источника.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// Манга: номер серии на MangaUpdates, откуда берём вышедшие главы. Пусто — источник на неё не сослался (или сослался по-старому), `None` — не спрашивали.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapters_id: Option<String>,
    /// Страница тайтла у источника.
    pub url: Option<String>,
}

impl SourceTitle {
    pub fn cross_id(&self, provider: &str) -> Option<&str> {
        self.cross_ids
            .iter()
            .find(|c| c.provider == provider)
            .map(|c| c.id.as_str())
    }

    /// Статус выхода для нового тайтла каталога (обязательное поле). Источник его назвал — берётся он; не назвал (Annict, часть записей AniLiberty) —
    /// выводится из даты или года выхода: в будущем — анонс, в прошлом — вышел. Ни статуса, ни даты нет, или год текущий (не отличить анонс
    /// от онгоинга) — `None`: такая запись тайтл не создаёт. Выведенный статус нужен только при создании: дальше его ведут источники со статусом.
    pub fn creation_status(&self) -> Option<&'static str> {
        use chrono::Datelike;
        if let Some(s) = self.release_status {
            return Some(s.as_str());
        }
        let today = chrono::Utc::now().date_naive();
        if let Some(d) = self.aired_on {
            return Some(if d > today { "anons" } else { "released" });
        }
        match self.year? {
            y if y > today.year() => Some("anons"),
            y if y < today.year() => Some("released"),
            _ => None,
        }
    }

    /// Есть ли у записи данные, достаточные, чтобы показывать тайтл (вид и статус выхода известны, название есть).
    pub fn is_displayable(&self) -> bool {
        self.release_status.is_some() && self.names.iter().any(|n| !n.name.trim().is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleKind {
    /// Эфир в Японии.
    AirJp,
    /// Выход русской озвучки.
    DubRu,
    /// Русские субтитры (задел).
    SubRu,
    /// Глава манги официально вышла на английском.
    ChapterEn,
}

impl ScheduleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AirJp => "air_jp",
            Self::DubRu => "dub_ru",
            Self::SubRu => "sub_ru",
            Self::ChapterEn => "chapter_en",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimePrecision {
    Exact,
    Day,
}

impl TimePrecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Day => "day",
        }
    }
}

/// Событие выхода серии у провайдера.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleEvent {
    pub provider: String,
    /// Идентификатор тайтла у провайдера.
    pub external_id: String,
    pub kind: ScheduleKind,
    pub episode: f64,
    pub at: DateTime<Utc>,
    pub precision: TimePrecision,
}

/// Статус записи в списке пользователя (канонический, совпадает со статусами дневника).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListStatus {
    Planned,
    Watching,
    Completed,
    OnHold,
    Dropped,
}

impl ListStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Watching => "watching",
            Self::Completed => "completed",
            Self::OnHold => "on_hold",
            Self::Dropped => "dropped",
        }
    }
}

/// Запись публичного списка пользователя у провайдера.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListEntry {
    /// Идентификатор тайтла у провайдера (строка).
    pub external_id: String,
    pub status: ListStatus,
    /// Просмотрено серий; у манги — прочитано глав.
    pub progress: i32,
    /// Прочитано томов (у аниме 0).
    pub volumes: i32,
    /// Оценка 1–10; `None` — без оценки.
    pub rating: Option<i16>,
    pub note: Option<String>,
    /// Голос провайдера о 18+, если он известен уже из списка.
    pub adult: Option<bool>,
}

/// Запись, которую не удалось разобрать: уходит в журнал и карантин, синхронизацию не роняет.
#[derive(Debug, Clone, PartialEq)]
pub struct BadRecord {
    pub external_id: Option<String>,
    pub error: String,
    /// Фрагмент ответа для разбора (без потоковых ссылок: адаптер не запрашивает их и не копирует).
    pub payload: serde_json::Value,
}

/// Страница результатов.
#[derive(Debug, Clone)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub bad: Vec<BadRecord>,
    pub has_more: bool,
}

impl<T> Default for Page<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            bad: Vec::new(),
            has_more: false,
        }
    }
}

/// Что умеет провайдер. Система использует только заявленное.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct Capabilities {
    pub search: bool,
    pub batch_get: bool,
    pub list_ongoing: bool,
    /// Постраничный обход каталога (разрешён условиями использования не у всех источников).
    pub bulk_crawl: bool,
    pub schedule_jp: bool,
    pub schedule_ru_dub: bool,
    pub user_lists: bool,
    pub russian_titles: bool,
    pub images: bool,
    pub adult_flag: bool,
    pub cross_ids: bool,
    /// Умеет отдавать состав франшизы тайтла (все сезоны, фильмы, спешлы).
    pub franchises: bool,
    /// Результаты поиска уже несут ключ франшизы (`SourceTitle::franchise`), и по нему страницу можно сгруппировать. Если `false`, а `franchises`
    /// включено, о принадлежности к франшизе известно только по запросу состава: каждый результат может открыть свою франшизу.
    pub franchise_in_search: bool,
    /// Поиск по названию понимает только японское написание (и кану): английское, ромадзи и русское дают пустой ответ (Annict, проверено живыми запросами).
    /// Для такого источника слой каталога сначала находит японское название через другой источник (перекрёстный поиск).
    pub search_japanese_only: bool,
}

/// Состав франшизы по одному из её тайтлов: идентификаторы участников в порядке выхода.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Franchise {
    /// Название франшизы, если источник его отдаёт (иначе берётся название главного участника).
    pub name: Option<String>,
    /// Идентификатор франшизы у источника (uuid AniLiberty, id серии Annict): ключ, по которому каталог склеивает франшизы разных источников.
    /// У Shikimori `None`: его ключ (слаг) приходит в записях тайтлов.
    pub key: Option<String>,
    pub members: Vec<FranchiseMember>,
    /// Полные записи участников, если ответ источника уже их содержит (AniLiberty): тогда отдельный пакетный запрос не нужен.
    pub records: Vec<SourceTitle>,
    /// Идентификаторы основной истории (ТВ-сериалы и фильмы цепочки продолжений, см. `providers::story`), если источник отдал связи между тайтлами
    /// (Shikimori, AniList, MAL); `None` — связей нет (AniLiberty, Annict), тогда основной считается тайтл вида ТВ-сериал или фильм.
    pub main: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FranchiseMember {
    /// Идентификатор тайтла у источника.
    pub external_id: String,
    /// Вес участника во франшизе у источника (главная работа тяжелее): по нему выбирается название франшизы.
    pub weight: i64,
    /// Время выхода, секунды Unix (для порядка).
    pub at: Option<i64>,
}

/// Канонический вид из строки источника (после приведения к нижнему регистру); неизвестное — `None`.
pub fn canonical_kind(raw: &str) -> Option<String> {
    let k = raw.trim().to_lowercase().replace([' ', '-'], "_");
    let mapped = match k.as_str() {
        "tv" | "tv_short" => "tv",
        "movie" => "movie",
        "ova" | "oad" => "ova",
        "ona" | "web" => "ona",
        "special" => "special",
        "tv_special" => "tv_special",
        "music" => "music",
        "pv" => "pv",
        "cm" => "cm",
        _ => return None,
    };
    Some(mapped.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creation_status_is_the_named_one_or_derived_from_the_date_or_the_year() {
        use chrono::Datelike;
        let year = chrono::Utc::now().year();
        let rec = |status: Option<ReleaseStatus>, on: Option<(i32, u32, u32)>, y: Option<i32>| {
            SourceTitle {
                release_status: status,
                aired_on: on.and_then(|(y, m, d)| NaiveDate::from_ymd_opt(y, m, d)),
                year: y,
                ..SourceTitle::default()
            }
        };
        // названный источником статус главнее любой даты
        assert_eq!(
            rec(Some(ReleaseStatus::Ongoing), Some((2001, 1, 1)), None).creation_status(),
            Some("ongoing")
        );
        assert_eq!(
            rec(None, Some((2001, 1, 1)), None).creation_status(),
            Some("released")
        );
        assert_eq!(
            rec(None, Some((year + 2, 1, 1)), None).creation_status(),
            Some("anons")
        );
        // только год: прошлый и будущий определяются, текущий нет (анонс от онгоинга не отличить)
        assert_eq!(
            rec(None, None, Some(year - 1)).creation_status(),
            Some("released")
        );
        assert_eq!(
            rec(None, None, Some(year + 1)).creation_status(),
            Some("anons")
        );
        assert_eq!(rec(None, None, Some(year)).creation_status(), None);
        assert_eq!(rec(None, None, None).creation_status(), None);
    }

    #[test]
    fn source_title_survives_json_roundtrip_and_tolerates_unknown_fields() {
        let t = SourceTitle {
            provider: "anilist".into(),
            external_id: "151807".into(),
            names: vec![NameEntry {
                name: "Solo Leveling".into(),
                kind: NameKind::Orig,
                lang: Some("en".into()),
            }],
            kind: Some("tv".into()),
            release_status: Some(ReleaseStatus::Released),
            adult: Some(false),
            cross_ids: vec![CrossId {
                provider: "mal".into(),
                id: "52299".into(),
            }],
            ..Default::default()
        };
        let json = serde_json::to_value(&t).unwrap();
        assert_eq!(
            serde_json::from_value::<SourceTitle>(json.clone()).unwrap(),
            t
        );
        // новое поле источника в сохранённой записи не ломает чтение
        let mut with_extra = json;
        with_extra["brand_new_field"] = serde_json::json!({"x": 1});
        assert_eq!(
            serde_json::from_value::<SourceTitle>(with_extra).unwrap(),
            t
        );
        assert_eq!(t.cross_id("mal"), Some("52299"));
        assert!(t.is_displayable());
        assert!(!SourceTitle::default().is_displayable());
    }

    #[test]
    fn kinds_are_mapped_to_the_canonical_vocabulary() {
        for (raw, want) in [
            ("TV", Some("tv")),
            ("TV_SHORT", Some("tv")),
            ("WEB", Some("ona")),
            ("OAD", Some("ova")),
            ("tv special", Some("tv_special")),
            ("Movie", Some("movie")),
            ("DORAMA", None),
            ("", None),
        ] {
            assert_eq!(canonical_kind(raw).as_deref(), want, "{raw}");
        }
        for k in KINDS {
            assert_eq!(canonical_kind(k).as_deref(), Some(k));
        }
    }

    #[test]
    fn stored_records_have_no_place_for_stream_links_or_torrents() {
        let json = serde_json::to_string(&SourceTitle::default()).unwrap();
        for forbidden in ["hls", "magnet", "torrent", "stream", "player"] {
            assert!(!json.contains(forbidden), "{forbidden}");
        }
    }
}

/// Запись новостного раздела источника, привязанная к тайтлу.
#[derive(Debug, Clone, PartialEq)]
pub struct NewsItem {
    pub id: i64,
    pub title: String,
    /// Текст без разметки источника.
    pub body: String,
    pub tags: Vec<String>,
    /// Id тайтла в пространстве источника; вид тот, о котором спрашивали.
    pub external_id: String,
    pub comments: i32,
    pub url: String,
    pub at: DateTime<Utc>,
}
