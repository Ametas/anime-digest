//! Подбор (задачи R1–R14 в BACKLOG): профиль вкуса, сходство и порядок, правила выдачи, пул кандидатов, фильтры по тегам, офлайн-оценка и
//! «с этим смотрят». Одно поведение — одно место: профиль вкуса считает только `taste`. Страницы подбора, «Продолжения», «Отложенное» и скрытое
//! (им нужна карточка тайтла каталога) живут в приложении (`services::recommend`) и берут правила отсюда.

#[macro_use]
extern crate anime_core;

pub mod co_watch;
pub mod co_watch_sync;
pub mod diversity;
pub mod evaluation;
pub mod facets;
pub mod filters;
pub mod mood;
pub mod order;
pub mod originals;
pub mod pool;
pub mod rules;
pub mod similar;
pub mod tag_features;
pub mod tag_filters;
pub mod taste;
pub mod taste_export;
pub mod taste_summary;
