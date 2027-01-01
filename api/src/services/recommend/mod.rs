//! Персональные рекомендации (задачи R1–R14 в BACKLOG). Правила подбора живут в крейте `anime-recommend` (crates/recommend) и доступны здесь
//! под прежними путями; в приложении — то, что отдаёт карточки каталога: страница подбора, «Продолжения», «Отложенное», скрытое.

pub use anime_recommend::*;

pub mod ai_chat;
pub mod ai_guard;
pub mod ai_history;
pub mod ai_jobs;
pub mod browse;
pub mod cache;
pub mod continuations;
pub mod dismissals;
pub mod on_hold;
pub mod ranking;
