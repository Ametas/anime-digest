//! Сервис публикаций канала (`publisher`): редакция рубрик и утренний дайджест, их ручки для бота и админки.
//! Отдельный крейт и контейнер: правка здесь не пересобирает API (`docs/publisher.md`).
#[macro_use]
extern crate anime_core;

pub use anime_api::{auth, config, error, http, state};

pub mod openapi;
pub mod routes;
pub mod services;
