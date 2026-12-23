//! Клиенты языковых моделей: код в крейте `anime-llm` (crates/llm), здесь — реэкспорт под прежним путём `services::llm`.

pub use anime_llm::*;

pub mod registry;
mod rename;
pub mod usage;
