//! Соединение с Postgres: одно на API и воркер.

use std::{str::FromStr, time::Duration};

use anyhow::{Context, Result};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

/// Пул соединений. JIT выключен: наши запросы короткие, а компиляция большого запроса подбора занимала 2,6 с при 0,3 с самой работы.
pub async fn connect(url: &str, max_connections: u32) -> Result<PgPool> {
    let options = PgConnectOptions::from_str(url)
        .context("parse DATABASE_URL")?
        .options([("jit", "off")]);
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(options)
        .await
        .context("connect to postgres")
}
