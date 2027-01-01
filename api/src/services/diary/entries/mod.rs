//! Записи дневника: создание, чтение, изменение, удаление, списки и сводка. Правила — в [`super::rules`].
//!
//! Каждая операция — одна транзакция: запись, счётчик лимита, журнал `diary.events` и событие outbox фиксируются вместе или
//! не фиксируются совсем. Изменения принимают абсолютные значения и идемпотентны; запись блокируется `FOR UPDATE`,
//! поэтому параллельные изменения не теряются.

use super::{
    Status,
    cursor::Cursor,
    double_option, entries_feature,
    rules::{self, Changes, EntryState, Patch},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            brief::{TitleBrief, TitleBriefRow},
            language,
            visibility::{self, TitleFacts},
        },
        entitlements, events,
        events::topic,
        mascot_picks,
        providers::MediaType,
    },
};
use anime_mascots::Mascot;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;

macro_rules! entry_select {
    ($extra:expr) => {
        concat!(
            "select ",
            title_brief_cols!("t"),
            ", e.status, e.progress, e.progress_volumes, e.known_chapters, e.rating, e.note, e.started_at, e.finished_at, e.updated_at",
            $extra,
            "
             from diary.entries e join catalog.titles t on t.id = e.title_id"
        )
    };
}

mod types;
#[allow(unused_imports)]
pub use types::*;
mod rows;
#[allow(unused_imports)]
pub use rows::*;
mod journal;
#[allow(unused_imports)]
pub use journal::*;
mod write;
#[allow(unused_imports)]
pub use write::*;
mod read;
#[allow(unused_imports)]
pub use read::*;
