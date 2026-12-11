//! Арена моделей (R6): владелец отправляет запрос, две случайно выбранные модели отвечают, он оценивает ответы вслепую («A», «B»),
//! и только после оценки видно, какая модель что ответила, сколько стоило и как быстро. Диалог можно продолжить до оценки.
//! Нужна админская сессия (дневник владельца берётся от неё); пользователям арена недоступна.

mod battles;
pub mod context;
pub mod settings;
mod stats;

pub use battles::{ArenaBattle, ArenaBattleList, continue_battle, get, list, start, status, vote};
pub use settings::{ArenaModelSetting, ArenaSettings, PutArenaSetting};
pub use stats::{ArenaModelStats, ArenaStats, stats};

use serde::Serialize;
use utoipa::ToSchema;

/// Сколько ходов допускаем в одном диалоге (защита счёта).
pub const MAX_TURNS: i64 = 6;
pub const MAX_PROMPT_CHARS: usize = 4000;

/// Состояние арены.
#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaStatus {
    /// Хватает ли моделей для сравнения (нужно две).
    pub ready: bool,
    /// Сколько моделей подключено (названия не раскрываются: это ломает слепой тест).
    pub models: usize,
    /// Сколько ходов осталось на сегодня.
    pub turns_left_today: i64,
    pub max_turns_per_battle: i64,
}
