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
pub mod channel;
pub mod channel_feed;
pub mod channel_titles;
pub mod csp;
pub mod diary;
pub mod dubs;
pub mod entitlements;
pub mod events;
pub mod friends;
pub mod identify;
pub mod images;
pub mod llm;
pub mod logins;
pub mod mascot_picks;
pub mod merge;
pub mod moderators;
pub mod notify;
pub mod opinions;
pub mod payload;
pub mod providers;
pub mod recommend;
pub mod referrals;
pub mod schedule;
pub mod shots;
pub mod site;
pub mod speech;
pub mod stories;
pub mod support;
pub mod tags;
pub mod users;
pub mod visits;
