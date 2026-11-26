pub mod auth;
pub mod config;
pub mod error;
pub mod events;
pub mod openapi;
pub mod routes;
pub mod state;
pub mod telemetry;

pub use telemetry::{init_tracing, shutdown_signal};

/// Миграции sqlx, вшитые в бинарник.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");
