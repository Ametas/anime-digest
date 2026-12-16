//! Шаблон тестовых баз: применяет миграции к `template1` того Postgres, на который указывает DATABASE_URL. `#[sqlx::test]` создаёт базу каждого теста
//! командой `create database` (копия `template1`) и затем запускает мигратор: в копии все миграции уже отмечены применёнными, и вместо ~2–3 с на тест
//! уходит ~0,1 с. Новые миграции мигратор доприменит сам, так что устаревший шаблон только медленнее, но не ломает тесты.
//!
//! Меняет `template1`, поэтому работает только при `TEST_DB_TEMPLATE=1`: его ставят скрипты с одноразовым Postgres (`make test`, `make test-db`, CI).
//! На своём постоянном Postgres не включайте: все новые базы этого сервера будут рождаться со схемой проекта.

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

#[tokio::main]
async fn main() {
    if std::env::var("TEST_DB_TEMPLATE").ok().as_deref() != Some("1") {
        println!("template_db: TEST_DB_TEMPLATE не задан, шаблон тестовых баз не трогаю");
        return;
    }
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL is required");
    let opts: PgConnectOptions = url
        .parse()
        .expect("DATABASE_URL is not a valid Postgres URL");
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(opts.database("template1"))
        .await
        .expect("cannot connect to template1");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("cannot migrate template1");
    // соединение с шаблоном должно закрыться до тестов: копировать базу с открытыми соединениями Postgres не даёт
    pool.close().await;
    println!("template_db: миграции применены к template1");
}
