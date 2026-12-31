#[macro_use]
extern crate anime_core;

pub mod auth;
pub mod boot;
pub mod config;
pub mod db;
pub mod error;
pub mod events;
pub mod http;
pub mod jobs;
pub mod openapi;
pub mod routes;
pub mod services;
pub mod state;
pub mod telemetry;

pub use telemetry::{init_tracing, shutdown_signal};

/// Миграции sqlx, вшитые в бинарник.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");
