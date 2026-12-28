//! Сервисный слой: бизнес-правила хаба. Хендлеры в `routes` только разбирают запрос и зовут эти функции;
//! ботам и будущему сайту не нужно дублировать логику.

/// Колонки `SubscriptionInfo`. Макрос, а не const, чтобы SQL оставался литералом (sqlx 0.9 не принимает динамические строки).
macro_rules! sub_cols {
    () => {
        "id, plan_code, status, source, starts_at, ends_at, auto_renew"
    };
}

pub(crate) use anime_core::{
    excluded, in_quiet_hours, local_clock, quiet_hours_end, tracked_titles,
};

pub mod admin;
pub mod admin_overview;
pub mod admin_passkeys;
pub mod admin_payments;
pub mod admin_users;
pub mod arena;
pub mod billing;
pub mod bots;
pub mod catalog;
pub mod channel_digest;
pub mod channel_feed;
pub mod channel_memory;
mod channel_pose;
pub mod channel_posts;
pub mod channel_reaction;
mod channel_role;
mod channel_runtime;
mod channel_site;
mod channel_style;
mod channel_table;
pub mod channel_titles;
mod channel_voice;
pub mod csp;
pub mod diary;
pub mod dubs;
pub mod editorial;
pub mod editorial_flow;
pub mod entitlements;
pub mod events;
pub mod friends;
pub mod identify;
mod images;
pub mod llm;
pub mod mascot_picks;
pub mod notify;
pub mod payload;
pub mod providers;
pub mod recommend;
pub mod referrals;
pub mod schedule;
mod shots;
pub mod site;
pub mod stories;
pub mod support;
pub mod tags;
pub mod users;
pub mod visits;
