//! «Дневник просмотра»: правила записей, CRUD, статистика, настройки, импорт. Все бизнес-правила здесь, а не в хендлерах и БД.

pub mod achievements;
pub mod activity;
pub mod chips;
pub mod cursor;
pub mod dub;
pub mod entries;
pub mod groups;
pub mod import_file;
pub mod import_snapshot;
pub mod imports;
pub mod list_view;
pub mod rules;
pub mod settings;
pub mod stats;
pub mod watch_link;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::{
    Decode, Encode, Postgres, Type,
    encode::IsNull,
    error::BoxDynError,
    postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef},
};
use utoipa::ToSchema;

/// Статус записи дневника. В БД — `text` с `CHECK` (не `enum`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Planned,
    Watching,
    Completed,
    OnHold,
    Dropped,
}

impl Status {
    pub const ALL: [Status; 5] = [
        Status::Planned,
        Status::Watching,
        Status::Completed,
        Status::OnHold,
        Status::Dropped,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Planned => "planned",
            Status::Watching => "watching",
            Status::Completed => "completed",
            Status::OnHold => "on_hold",
            Status::Dropped => "dropped",
        }
    }

    pub fn parse(s: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|v| v.as_str() == s)
    }
}

impl Type<Postgres> for Status {
    fn type_info() -> PgTypeInfo {
        <str as Type<Postgres>>::type_info()
    }
    fn compatible(ty: &PgTypeInfo) -> bool {
        <str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for Status {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode_by_ref(&self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for Status {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let s = <&str as Decode<Postgres>>::decode(value)?;
        Status::parse(s).ok_or_else(|| format!("unknown diary status {s:?}").into())
    }
}

/// Запись дневника пользователя (без тайтла: тайтл приходит рядом).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct EntryData {
    pub status: Status,
    /// На какой серии пользователь остановился.
    pub progress: i32,
    /// 1..10; `null`, если не оценено. У `planned` оценки не бывает.
    pub rating: Option<i16>,
    /// До 1000 символов.
    pub note: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

/// Ключ лимита записей в тарифе (`billing.features`).
pub const MAX_ENTRIES_FEATURE: &str = "diary.max_entries";

/// Для PATCH: поле отсутствует → `None` (не менять), `null` → `Some(None)` (очистить), значение → `Some(Some(v))`.
pub(crate) fn double_option<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}
