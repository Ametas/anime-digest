//! Сервисный слой: бизнес-правила хаба. Хендлеры в `routes` только разбирают запрос и зовут эти функции;
//! ботам и будущему сайту не нужно дублировать логику.

/// Колонки `SubscriptionInfo`. Макрос, а не const, чтобы SQL оставался литералом (sqlx 0.9 не принимает динамические строки).
macro_rules! sub_cols {
    () => {
        "id, plan_code, status, source, starts_at, ends_at, auto_renew"
    };
}

/// SQL-предикат «тайтл видим пользователю» (псевдоним таблицы `catalog.titles` — аргумент). Единственное место правила 18+/скрытых:
/// подставляется во ВСЕ запросы каталога, дневника, статистики и импорта (см. `catalog::visibility`). Тайтл без деталей
/// (`synced_at is null`) не виден, пока воркер не проверил его возрастной рейтинг и жанры.
macro_rules! visible {
    ($t:literal) => {
        concat!(
            "(not ",
            $t,
            ".is_adult and not ",
            $t,
            ".is_hidden and ",
            $t,
            ".synced_at is not null)"
        )
    };
}

pub mod admin;
pub mod billing;
pub mod bots;
pub mod catalog;
pub mod diary;
pub mod entitlements;
pub mod events;
pub mod friends;
pub mod notify;
pub mod payload;
pub mod providers;
pub mod referrals;
pub mod users;
