//! Разделы списка жанров: у источника жанры, темы и аудитория лежат вперемешку, а в одном списке из семидесяти слов нужное не найти.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Жанры в узком смысле; деление — как у MyAnimeList, откуда эти слова и пришли в источники.
const GENRES: [&str; 18] = [
    "action",
    "adventure",
    "avant-garde",
    "award-winning",
    "comedy",
    "drama",
    "ecchi",
    "erotica",
    "fantasy",
    "gourmet",
    "horror",
    "mystery",
    "romance",
    "sci-fi",
    "slice-of-life",
    "sports",
    "supernatural",
    "suspense",
];
const AUDIENCES: [&str; 5] = ["josei", "kids", "seinen", "shoujo", "shounen"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GenreGroup {
    Genre,
    /// Для кого: сёнен, дзёсей.
    Audience,
    /// Всё остальное: исэкай, меха, путешествия во времени.
    Theme,
}

impl GenreGroup {
    /// По слову адреса (`slice-of-life`).
    pub fn of(slug: &str) -> Self {
        if GENRES.contains(&slug) {
            Self::Genre
        } else if AUDIENCES.contains(&slug) {
            Self::Audience
        } else {
            Self::Theme
        }
    }
}
