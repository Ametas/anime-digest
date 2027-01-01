//! Таблица маршрутов по группам доступа. Слои, общие для групп, навешивает `router_with`.

pub(super) mod admin;
pub(super) mod open;
pub(super) mod services;
pub(super) mod user;
