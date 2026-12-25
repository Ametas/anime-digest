//! Фильтры выдачи подбора и предел пула кандидатов: общие для выборки пула (`pool`) и страницы подбора в приложении. Настроение (`moods`) пул не сужает,
//! а сдвигает порядок (`mood`).

use anime_core::error::ApiError;

use anime_providers::MediaType;

use crate::{
    mood::{self, Mood},
    tag_filters::TagFilters,
};

pub const MAX_CANDIDATES: i64 = 2000;

/// Жёсткие фильтры.
#[derive(Debug, Clone, Default)]
pub struct Filters {
    /// Раздел: аниме или манга.
    pub media: MediaType,
    pub year_from: Option<i32>,
    pub year_to: Option<i32>,
    /// Виды тайтла (`tv`, `movie`, `ova`…); пусто — любые.
    pub kinds: Vec<String>,
    /// Нужны все перечисленные жанры каталога; пусто — любые.
    pub genres: Vec<i64>,
    /// Фильтры по тегам каталога (R10).
    pub tags: TagFilters,
    /// Настроение (R15): мягкая добавка к порядку, пул не сужает.
    pub moods: Vec<Mood>,
}

impl Filters {
    pub fn validate(&self) -> Result<(), ApiError> {
        if let (Some(a), Some(b)) = (self.year_from, self.year_to)
            && a > b
        {
            return Err(ApiError::invalid("year_from must not exceed year_to"));
        }
        let year_ok = |y: Option<i32>| y.is_none_or(|y| (1900..=2100).contains(&y));
        if !year_ok(self.year_from) || !year_ok(self.year_to) {
            return Err(ApiError::invalid("year must be 1900..2100"));
        }
        if self.kinds.len() > 12 || self.genres.len() > 8 {
            return Err(ApiError::invalid("too many kinds or genres"));
        }
        if self.kinds.iter().any(|k| {
            k.is_empty() || k.len() > 32 || !k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        }) {
            return Err(ApiError::invalid("invalid kind"));
        }
        self.tags.validate()?;
        mood::validate(&self.moods)?;
        Ok(())
    }
}
