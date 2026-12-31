//! Сервисы публикаций: редакция рубрик и утренний дайджест. Общее с API (каталог, модели, события, боты) берётся из `anime_api`
//! под теми же путями `crate::services::…`.
pub use anime_api::services::{
    arena, bots, catalog, channel, channel_feed, dubs, events, images, llm, mascot_picks,
    providers, shots,
};

pub mod channel_digest;
pub mod channel_memory;
mod channel_pose;
pub mod channel_posts;
pub mod channel_reaction;
mod channel_role;
mod channel_runtime;
mod channel_site;
mod channel_style;
mod channel_table;
mod channel_voice;
pub mod editorial;
pub mod editorial_flow;
