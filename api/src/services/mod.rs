//! Сервисный слой: бизнес-правила хаба. Хендлеры в `routes` только разбирают запрос и зовут эти функции;
//! ботам и будущему сайту не нужно дублировать логику.

/// Колонки `SubscriptionInfo`. Макрос, а не const, чтобы SQL оставался литералом (sqlx 0.9 не принимает динамические строки).
macro_rules! sub_cols {
    () => {
        "id, plan_code, status, source, starts_at, ends_at, auto_renew"
    };
}

pub mod admin;
pub mod billing;
pub mod bots;
pub mod entitlements;
pub mod events;
pub mod payload;
pub mod referrals;
pub mod users;
