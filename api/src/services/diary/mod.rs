//! «Дневник просмотра»: правила записей, CRUD, статистика, настройки, импорт. Все бизнес-правила здесь, а не в хендлерах и БД.

pub mod achievements;
pub mod activity;
pub mod chips;
pub mod commands;
pub mod cursor;
pub mod dub;
pub mod entries;
pub mod groups;
pub mod import_file;
pub mod import_snapshot;
pub mod imports;
pub mod list_view;
pub mod manga_invite;
pub mod rules;
pub mod settings;
pub mod stats;
pub mod watch_link;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;

use crate::services::providers::{MediaType, ProvidersConfig};

pub use anime_core::diary::Status;

/// Запись дневника пользователя (без тайтла: тайтл приходит рядом).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct EntryData {
    pub status: Status,
    /// На какой серии (у манги — главе) пользователь остановился.
    pub progress: i32,
    /// Прочитано томов; поля нет — это аниме.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress_volumes: Option<i32>,
    /// Манга: первые столько глав знакомы только по аниме и прочитанными не считаются. Поля нет — таких глав нет.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known_chapters: Option<i32>,
    /// 1..10; `null`, если не оценено. У `planned` оценки не бывает.
    pub rating: Option<i16>,
    /// До 1000 символов.
    pub note: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    /// Маскот, по чьему совету (в канале или в чате) тайтл попал в дневник; `null` — сам.
    pub advised_by: Option<anime_mascots::Mascot>,
}

/// Ключ лимита записей в тарифе (`billing.features`): аниме.
pub const MAX_ENTRIES_FEATURE: &str = "diary.max_entries";
/// То же для манги: лимиты раздельные, манга не занимает место аниме.
pub const MAX_MANGA_FEATURE: &str = "diary.max_manga_entries";

/// Какой лимит занимает запись.
pub fn entries_feature(media: MediaType) -> &'static str {
    match media {
        MediaType::Anime => MAX_ENTRIES_FEATURE,
        MediaType::Manga => MAX_MANGA_FEATURE,
    }
}

/// Ключи тарифа, которых человек не видит: функции у него нет (выключена или русскую озвучку он не выбрал), и строка в тарифе обещала бы то, чего нет.
pub fn hidden_features(cfg: &ProvidersConfig, ru_dubs: bool) -> Vec<&'static str> {
    let manga = (!cfg.manga.get()).then_some(MAX_MANGA_FEATURE);
    let dubs = (!ru_dubs).then_some(dub::FEATURE);
    manga.into_iter().chain(dubs).collect()
}

/// Для PATCH: поле отсутствует → `None` (не менять), `null` → `Some(None)` (очистить), значение → `Some(Some(v))`.
pub(crate) fn double_option<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}
