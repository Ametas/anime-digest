//! Русская озвучка: предлагать ли её человеку. Выбор отдельный от языка сайта: английский интерфейс и русская озвучка бывают нужны вместе
//! (`docs/i18n-design.md`). Всё, что связано с озвучкой, спрашивает [`wanted`] или макрос `ru_dubs!`, а не сравнивает язык само.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::services::catalog::language::Lang;

/// Источники, которые есть только ради русской озвучки и русских данных: без неё в списках им делать нечего.
pub const RU_SOURCES: [&str; 2] = ["anilibria", "yummyanime"];

/// Выбор человека.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Dubs {
    /// Как язык сайта: у русского озвучка есть, у остальных нет.
    Auto,
    /// Русская при любом языке.
    Ru,
    /// Не показывать.
    None,
}

impl Dubs {
    /// Значение колонки `hub.users.dubs`; «как язык» — пусто.
    pub fn column(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Ru => Some("ru"),
            Self::None => Some("none"),
        }
    }

    pub fn from_column(raw: Option<&str>) -> Self {
        match raw {
            Some("ru") => Self::Ru,
            Some(_) => Self::None,
            None => Self::Auto,
        }
    }
}

/// Предлагаем ли озвучку. Гостя в базе нет: на русских открытых страницах она есть, на английских — нет.
pub async fn wanted(db: &PgPool, user_id: i64) -> Result<bool, sqlx::Error> {
    let found: Option<bool> = sqlx::query_scalar(concat!(
        "select ",
        ru_dubs!("u"),
        " from hub.users u where u.id = $1"
    ))
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(found.unwrap_or_else(|| Lang::of_guest(user_id) == Lang::Ru))
}
