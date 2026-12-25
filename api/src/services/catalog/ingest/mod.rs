//! Приём записей источников в каталог (docs/catalog-providers-design.md §4–§7).
//!
//! Поток для одной записи [`SourceTitle`]: ручное закрепление → существующее соответствие → перекрёстные id → (нет совпадений) создание или карантин.
//! Автоматической склейки по названию нет: совпадение названий только даёт кандидатов для ручного разбора. Всё делается в одной транзакции
//! (соответствия, запись источника, пересборка тайтла, расписание), а гонка двух воркеров за один тайтл сводится к нарушению уникальности,
//! после которого приём повторяется и находит уже созданный тайтл. Пересборка итогового тайтла берёт записи из `catalog.source_records`
//! и сеть не использует.

use super::merge::{self, Current, Merged, Stored, genre_slug};
use crate::services::channel_digest::schedule_changed;
use crate::services::providers::{
    BadRecord, MediaType, NameKind, ProvidersConfig, ScheduleEvent, ScheduleKind, SourceTitle,
    TimePrecision,
};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Создан новый тайтл.
    Created(i64),
    /// Запись привязана к существующему тайтлу впервые.
    Linked(i64),
    /// Запись обновлена, тайтл пересобран.
    Updated(i64),
    /// Запись не изменилась.
    Unchanged(i64),
    /// Запись отправлена в карантин.
    Quarantined(QuarantineKind),
}

impl Outcome {
    pub fn title_id(self) -> Option<i64> {
        match self {
            Self::Created(id) | Self::Linked(id) | Self::Updated(id) | Self::Unchanged(id) => {
                Some(id)
            }
            Self::Quarantined(_) => None,
        }
    }
}

mod quarantine;
#[allow(unused_imports)]
pub use quarantine::*;
mod matching;
mod record;
#[allow(unused_imports)]
pub use record::*;
mod rebuild;
#[allow(unused_imports)]
pub use rebuild::*;
mod schedule;
#[allow(unused_imports)]
pub use schedule::*;
mod pins;
#[allow(unused_imports)]
pub use pins::*;
