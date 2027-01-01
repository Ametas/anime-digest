//! «Мнение маскота» на странице тайтла (`docs/mascots.md`): тексты пишет модель по запуску из админки ([`runs`]), владелец их читает, правит и
//! одобряет ([`review`], сразу несколько — [`bulk`]). Кто из маскотов говорит — [`voice`]. Задания и проверка — `anime_mascots::opinion`, карточка тайтла для модели — [`source`].
//! Сам по себе сервер ничего не генерирует: деньги тратятся только по нажатию в админке.

pub mod bulk;
pub mod review;
pub mod runs;
mod source;
pub mod voice;

use anime_mascots::Mascot;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::catalog::language::RUSSIAN;
use crate::error::ApiError;

/// Языки открытых страниц, для которых пишем тексты.
pub const LANGS: [&str; 2] = [RUSSIAN, "en"];

/// Текст маскота о тайтле.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MascotOpinion {
    pub mascot: Mascot,
    pub text: String,
}

/// Состояние текста.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum OpinionStatus {
    /// Ждёт решения владельца.
    Draft,
    /// Виден на сайте.
    Approved,
    /// Не подошёл: следующий запуск напишет заново.
    Rejected,
}

/// Маскот из базы; там только известные ключи (`check`).
fn mascot(key: &str) -> Mascot {
    Mascot::ALL
        .into_iter()
        .find(|m| m.key() == key)
        .unwrap_or_default()
}

/// Одобренный текст на языке читателя.
pub async fn shown(
    db: &PgPool,
    lang: &str,
    title_id: i64,
) -> Result<Option<MascotOpinion>, ApiError> {
    let row: Option<(String, String)> = sqlx::query_as(
        "select mascot, text from catalog.mascot_opinions where title_id = $1 and lang = $2 and status = 'approved'",
    )
    .bind(title_id)
    .bind(lang)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(key, text)| MascotOpinion {
        mascot: mascot(&key),
        text,
    }))
}
