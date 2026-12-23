//! Интеграционные тесты схемы БД. Запуск: `make test-db` (нужен PostgreSQL, переменная DATABASE_URL).
//! Каждый тест получает свежую базу с применёнными миграциями (`#[sqlx::test]`).

use std::path::PathBuf;

use chrono::Datelike;

use anime_api::MIGRATOR;
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

// ---------- помощники ----------

async fn exec(pool: &PgPool, sql: &str) {
    // Тесты: SQL собираем из доверенных литералов и чисел.
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}\n=> {e}"));
}

async fn scalar_i64(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string()))
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}\n=> {e}"))
}

async fn ensure_user(pool: &PgPool, telegram_id: &str) -> i64 {
    sqlx::query_scalar("select hub.ensure_user('telegram', $1, null, null)")
        .bind(telegram_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn new_title(pool: &PgPool, shikimori_id: i64) -> i64 {
    sqlx::query_scalar(
        "insert into catalog.titles (shikimori_id, name_orig, release_status) values ($1, $2, 'released') returning id",
    )
    .bind(shikimori_id)
    .bind(format!("Title {shikimori_id}"))
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn new_entry(pool: &PgPool, user_id: i64, title_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("insert into diary.entries (user_id, title_id, status) values ($1, $2, 'planned')")
        .bind(user_id)
        .bind(title_id)
        .execute(pool)
        .await
        .map(|_| ())
}

/// SQLSTATE ошибки БД. Нарушение ссылочной целостности для разных версий Postgres приходит разным кодом:
/// 23503 (foreign_key_violation) на 16, а на 18 и новее ON DELETE RESTRICT даёт 23001 (restrict_violation).
/// Для тестов это одно и то же, поэтому сводим к 23503; API при маппинге ошибок обязан принимать оба кода.
fn code<T: std::fmt::Debug>(res: Result<T, sqlx::Error>) -> String {
    let err = res.expect_err("ожидалась ошибка БД");
    let code = err
        .as_database_error()
        .unwrap_or_else(|| panic!("не ошибка БД: {err}"))
        .code()
        .expect("нет SQLSTATE")
        .to_string();
    if code == "23001" {
        RESTRICT_VIOLATION.to_string()
    } else {
        code
    }
}

const CHECK_VIOLATION: &str = "23514";
const UNIQUE_VIOLATION: &str = "23505";
const RESTRICT_VIOLATION: &str = "23503";

async fn plan_of(pool: &PgPool, user_id: i64) -> (String, Option<bool>) {
    // второе значение: бессрочный ли план (plan_ends_at IS NULL)
    let row: (String, bool) = sqlx::query_as(
        "select plan_code, plan_ends_at is null from billing.v_user_plan where user_id = $1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .unwrap();
    (row.0, Some(row.1))
}

async fn feature(pool: &PgPool, user_id: i64, key: &str) -> (bool, Option<i64>) {
    sqlx::query_as("select enabled, int_limit from billing.v_user_features where user_id = $1 and feature_key = $2")
        .bind(user_id)
        .bind(key)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn grant(pool: &PgPool, user_id: i64, plan: &str, starts: &str, ends: Option<&str>) {
    let ends = ends.map_or("null".to_string(), |e| format!("now() + interval '{e}'"));
    exec(
        pool,
        &format!(
            "insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at)
             values ({user_id}, '{plan}', 'active', 'grant', now() + interval '{starts}', {ends})"
        ),
    )
    .await;
}

// ---------- 1. ensure_user ----------

#[sqlx::test]
async fn ensure_user_is_idempotent_and_updates_username(pool: PgPool) {
    let id: i64 = sqlx::query_scalar("select hub.ensure_user('telegram', '100', 'alice', 'Alice')")
        .fetch_one(&pool)
        .await
        .unwrap();
    let again: i64 = sqlx::query_scalar("select hub.ensure_user('telegram', '100')")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(id, again);

    // NULL не затирает username
    let username: Option<String> =
        sqlx::query_scalar("select username from hub.identities where external_id = '100'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(username.as_deref(), Some("alice"));

    // новое значение обновляет username, пользователь тот же
    let third: i64 = sqlx::query_scalar("select hub.ensure_user('telegram', '100', 'alice2')")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(id, third);
    let username: Option<String> =
        sqlx::query_scalar("select username from hub.identities where external_id = '100'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(username.as_deref(), Some("alice2"));

    assert_eq!(scalar_i64(&pool, "select count(*) from hub.users").await, 1);
    assert_eq!(
        scalar_i64(&pool, "select count(*) from hub.identities").await,
        1
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from hub.user_settings").await,
        1
    );
    let display: Option<String> =
        sqlx::query_scalar("select display_name from hub.users where id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(display.as_deref(), Some("Alice"));

    // у пользователя автоматически появился короткий уникальный referral_code
    let referral: String = sqlx::query_scalar("select referral_code from hub.users where id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(referral.len(), 10);
}

async fn parallel_pool(opts: PgConnectOptions) -> PgPool {
    PgPoolOptions::new()
        .max_connections(30)
        .connect_with(opts)
        .await
        .unwrap()
}

/// Запускает `ensure_user` в `n` задачах строго одновременно: у каждой своё соединение, старт по барьеру.
async fn ensure_user_concurrently(
    pool: &PgPool,
    n: usize,
    external_id: impl Fn(usize) -> String,
) -> Vec<i64> {
    let barrier = std::sync::Arc::new(tokio::sync::Barrier::new(n));
    let mut tasks = Vec::new();
    for i in 0..n {
        let mut conn = pool.acquire().await.unwrap();
        let barrier = barrier.clone();
        let external_id = external_id(i);
        tasks.push(tokio::spawn(async move {
            barrier.wait().await;
            sqlx::query_scalar::<_, i64>("select hub.ensure_user('telegram', $1, 'racer', 'Racer')")
                .bind(external_id)
                .fetch_one(&mut *conn)
                .await
                .expect("ensure_user упал при параллельном вызове")
        }));
    }
    let mut ids = Vec::new();
    for t in tasks {
        ids.push(t.await.unwrap());
    }
    ids
}

#[sqlx::test]
async fn ensure_user_parallel_first_visit_creates_exactly_one_user(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let pool = parallel_pool(opts).await;
    let ids = ensure_user_concurrently(&pool, 30, |_| "777".to_string()).await;
    assert!(
        ids.windows(2).all(|w| w[0] == w[1]),
        "разные user_id: {ids:?}"
    );

    assert_eq!(scalar_i64(&pool, "select count(*) from hub.users").await, 1);
    assert_eq!(
        scalar_i64(&pool, "select count(*) from hub.identities").await,
        1
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from hub.user_settings").await,
        1
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from hub.users u where not exists (select 1 from hub.identities i where i.user_id = u.id)"
        )
        .await,
        0,
        "осиротевшие users без identity"
    );
}

#[sqlx::test]
async fn ensure_user_parallel_different_people_do_not_block_each_other(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let pool = parallel_pool(opts).await;
    // 10 разных людей, каждый заходит по 3 раза одновременно
    ensure_user_concurrently(&pool, 30, |i| (i % 10).to_string()).await;
    assert_eq!(
        scalar_i64(&pool, "select count(*) from hub.users").await,
        10
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from hub.identities").await,
        10
    );
}

// ---------- 2–3. тарифы, фичи, исключения ----------

#[sqlx::test]
async fn user_without_subscriptions_is_on_free_with_free_limits(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    assert_eq!(plan_of(&pool, u).await.0, "free");
    assert_eq!(
        feature(&pool, u, "diary.max_entries").await,
        (true, Some(300))
    );
    assert_eq!(feature(&pool, u, "diary.import").await, (false, None));
}

#[sqlx::test]
async fn active_pro_subscription_gives_pro_limits(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    grant(&pool, u, "pro", "-1 day", Some("10 days")).await;
    assert_eq!(plan_of(&pool, u).await.0, "pro");
    assert_eq!(
        feature(&pool, u, "diary.max_entries").await,
        (true, None),
        "pro: безлимит"
    );
    assert_eq!(feature(&pool, u, "diary.import").await, (true, None));
}

#[sqlx::test]
async fn expired_canceled_and_future_subscriptions_do_not_count(pool: PgPool) {
    let expired = ensure_user(&pool, "1").await;
    grant(&pool, expired, "pro", "-20 days", Some("-10 days")).await; // status active, но срок вышел
    assert_eq!(plan_of(&pool, expired).await.0, "free");

    let canceled = ensure_user(&pool, "2").await;
    grant(&pool, canceled, "pro", "-1 day", Some("10 days")).await;
    exec(
        &pool,
        &format!("update billing.subscriptions set status = 'canceled' where user_id = {canceled}"),
    )
    .await;
    assert_eq!(plan_of(&pool, canceled).await.0, "free");

    let future = ensure_user(&pool, "3").await;
    grant(&pool, future, "pro", "1 day", Some("10 days")).await; // ещё не началась
    assert_eq!(plan_of(&pool, future).await.0, "free");

    // подписка истекает «на лету»: сначала pro, после сдвига окончания в прошлое — free
    let flip = ensure_user(&pool, "4").await;
    grant(&pool, flip, "pro", "-2 days", Some("1 day")).await;
    assert_eq!(plan_of(&pool, flip).await.0, "pro");
    exec(&pool, &format!("update billing.subscriptions set ends_at = now() - interval '1 second', starts_at = now() - interval '1 day' where user_id = {flip}")).await;
    assert_eq!(plan_of(&pool, flip).await.0, "free");
}

#[sqlx::test]
async fn perpetual_subscription_wins_at_equal_rank(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    grant(&pool, u, "pro", "-1 day", Some("10 days")).await;
    grant(&pool, u, "pro", "-1 day", None).await;
    grant(&pool, u, "pro", "-1 day", Some("20 days")).await;
    let (plan, perpetual) = plan_of(&pool, u).await;
    assert_eq!(
        (plan.as_str(), perpetual),
        ("pro", Some(true)),
        "бессрочная выше всех"
    );
}

#[sqlx::test]
async fn later_ending_subscription_wins_at_equal_rank(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    grant(&pool, u, "pro", "-1 day", Some("10 days")).await;
    grant(&pool, u, "pro", "-1 day", Some("20 days")).await;
    let days: f64 = sqlx::query_scalar("select (extract(epoch from plan_ends_at - now()) / 86400)::float8 from billing.v_user_plan where user_id = $1")
        .bind(u)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        (19.0..=20.0).contains(&days),
        "ожидалась подписка на 20 дней, получили {days}"
    );
}

#[sqlx::test]
async fn higher_rank_beats_perpetual_lower_rank(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    grant(&pool, u, "free", "-1 day", None).await; // бессрочная, но rank 0
    grant(&pool, u, "pro", "-1 day", Some("5 days")).await;
    assert_eq!(plan_of(&pool, u).await.0, "pro");
}

#[sqlx::test]
async fn personal_override_replaces_plan_value(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    exec(&pool, &format!("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit, reason) values ({u}, 'diary.max_entries', true, 1000, 'compensation')")).await;
    assert_eq!(
        feature(&pool, u, "diary.max_entries").await,
        (true, Some(1000))
    );

    // исключение с NULL-лимитом — безлимит, полностью заменяет значение тарифа (300)
    exec(
        &pool,
        &format!("update billing.user_feature_overrides set int_limit = null where user_id = {u}"),
    )
    .await;
    assert_eq!(feature(&pool, u, "diary.max_entries").await, (true, None));

    // флаг, выданный вручную на free
    exec(&pool, &format!("insert into billing.user_feature_overrides (user_id, feature_key, enabled) values ({u}, 'diary.import', true)")).await;
    assert_eq!(feature(&pool, u, "diary.import").await, (true, None));

    // исключение может и отобрать фичу у pro
    let p = ensure_user(&pool, "2").await;
    grant(&pool, p, "pro", "-1 day", Some("10 days")).await;
    exec(&pool, &format!("insert into billing.user_feature_overrides (user_id, feature_key, enabled) values ({p}, 'diary.import', false)")).await;
    assert_eq!(feature(&pool, p, "diary.import").await, (false, None));

    // чужие пользователи не затронуты
    let other = ensure_user(&pool, "3").await;
    assert_eq!(
        feature(&pool, other, "diary.max_entries").await,
        (true, Some(300))
    );
}

#[sqlx::test]
async fn expired_override_is_ignored(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    exec(&pool, &format!("insert into billing.user_feature_overrides (user_id, feature_key, enabled, int_limit, expires_at) values ({u}, 'diary.max_entries', true, 1000, now() - interval '1 minute')")).await;
    assert_eq!(
        feature(&pool, u, "diary.max_entries").await,
        (true, Some(300)),
        "истёкшее исключение игнорируется"
    );

    exec(&pool, &format!("update billing.user_feature_overrides set expires_at = now() + interval '1 hour' where user_id = {u}")).await;
    assert_eq!(
        feature(&pool, u, "diary.max_entries").await,
        (true, Some(1000)),
        "действующее применяется"
    );
}

// ---------- 4. ограничения ----------

#[sqlx::test]
async fn diary_constraints(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    let t = new_title(&pool, 1).await;
    new_entry(&pool, u, t).await.unwrap();

    assert_eq!(
        code(new_entry(&pool, u, t).await),
        UNIQUE_VIOLATION,
        "дубль (user_id, title_id)"
    );

    let t2 = new_title(&pool, 2).await;
    let insert = |extra_cols: &'static str, extra_vals: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query(sqlx::AssertSqlSafe(format!("insert into diary.entries (user_id, title_id, status {extra_cols}) values ($1, $2, 'watching' {extra_vals})")))
                .bind(u)
                .bind(t2)
                .execute(&pool)
                .await
        }
    };
    assert_eq!(
        code(insert(", rating", ", 0").await),
        CHECK_VIOLATION,
        "оценка 0"
    );
    assert_eq!(
        code(insert(", rating", ", 11").await),
        CHECK_VIOLATION,
        "оценка 11"
    );
    assert_eq!(
        code(insert(", progress", ", -1").await),
        CHECK_VIOLATION,
        "отрицательный прогресс"
    );
    assert_eq!(
        code(
            sqlx::query(
                "insert into diary.entries (user_id, title_id, status) values ($1, $2, 'finished')"
            )
            .bind(u)
            .bind(t2)
            .execute(&pool)
            .await
        ),
        CHECK_VIOLATION,
        "неверный статус"
    );

    let long = "x".repeat(1001);
    let res = sqlx::query("insert into diary.entries (user_id, title_id, status, note) values ($1, $2, 'planned', $3)").bind(u).bind(t2).bind(&long).execute(&pool).await;
    assert_eq!(code(res), CHECK_VIOLATION, "заметка 1001 символ");
    let ok = "я".repeat(1000); // 1000 символов (в байтах больше): считаем символы
    sqlx::query("insert into diary.entries (user_id, title_id, status, note, rating) values ($1, $2, 'planned', $3, 10)").bind(u).bind(t2).bind(&ok).execute(&pool).await.unwrap();

    // события и импорт
    assert_eq!(
        code(
            sqlx::query(
                "insert into diary.events (user_id, title_id, kind) values ($1, $2, 'watched')"
            )
            .bind(u)
            .bind(t)
            .execute(&pool)
            .await
        ),
        CHECK_VIOLATION
    );
    // источник импорта — внешний ключ на реестр провайдеров (миграция 0010), а не фиксированный CHECK
    assert_eq!(code(sqlx::query("insert into diary.import_jobs (user_id, source, external_username) values ($1, 'bogus', 'x')").bind(u).execute(&pool).await), RESTRICT_VIOLATION);

    // удаление тайтла с записями пользователей падает; без записей — проходит
    assert_eq!(
        code(
            sqlx::query("delete from catalog.titles where id = $1")
                .bind(t)
                .execute(&pool)
                .await
        ),
        RESTRICT_VIOLATION
    );
    let lonely = new_title(&pool, 3).await;
    sqlx::query("delete from catalog.titles where id = $1")
        .bind(lonely)
        .execute(&pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn billing_and_hub_constraints(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;

    // ends_at <= starts_at
    for ends in ["now()", "now() - interval '1 day'"] {
        let res = sqlx::query(sqlx::AssertSqlSafe(format!("insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at) values ($1, 'pro', 'active', 'grant', now(), {ends})")))
            .bind(u)
            .execute(&pool)
            .await;
        assert_eq!(code(res), CHECK_VIOLATION, "ends_at = {ends}");
    }
    assert_eq!(code(sqlx::query("insert into billing.subscriptions (user_id, plan_code, status, source) values ($1, 'pro', 'paused', 'grant')").bind(u).execute(&pool).await), CHECK_VIOLATION);

    // платёж: дубль (provider, provider_charge_id), отрицательная сумма
    let pay = "insert into billing.payments (user_id, bot_code, provider_charge_id, amount, status) values ($1, 'diary', 'ch-1', $2, 'paid')";
    sqlx::query(pay)
        .bind(u)
        .bind(299_i64)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        code(sqlx::query(pay).bind(u).bind(299_i64).execute(&pool).await),
        UNIQUE_VIOLATION
    );
    assert_eq!(code(sqlx::query("insert into billing.payments (bot_code, provider_charge_id, amount, status) values ('diary', 'ch-2', -1, 'paid')").execute(&pool).await), CHECK_VIOLATION);

    // тарифы и фичи
    assert_eq!(code(sqlx::query("insert into billing.plans (code, name, rank, price_stars) values ('pro2', 'Pro 2', 10, 1)").execute(&pool).await), UNIQUE_VIOLATION, "rank уникален");
    assert_eq!(code(sqlx::query("insert into billing.plans (code, name, rank, price_stars) values ('bad', 'Bad', 99, -1)").execute(&pool).await), CHECK_VIOLATION);
    assert_eq!(
        code(
            sqlx::query("insert into billing.features (key, kind) values ('nodot', 'flag')")
                .execute(&pool)
                .await
        ),
        CHECK_VIOLATION,
        "формат ключа"
    );
    assert_eq!(code(sqlx::query("insert into billing.features (key, bot_code, kind) values ('other.x', 'diary', 'flag')").execute(&pool).await), CHECK_VIOLATION, "префикс ключа = бот");
    assert_eq!(code(sqlx::query("insert into billing.plan_features (plan_code, feature_key, int_limit) values ('free', 'diary.import', -5)").execute(&pool).await), CHECK_VIOLATION);
    assert_eq!(code(sqlx::query("insert into billing.usage_counters (user_id, feature_key, period_start, used) values ($1, 'diary.max_entries', current_date, -1)").bind(u).execute(&pool).await), CHECK_VIOLATION);

    // identities / users
    assert_eq!(
        code(
            sqlx::query(
                "insert into hub.identities (user_id, provider, external_id) values ($1, 'vk', '1')"
            )
            .bind(u)
            .execute(&pool)
            .await
        ),
        CHECK_VIOLATION,
        "провайдер вне списка"
    );
    assert_eq!(code(sqlx::query("insert into hub.identities (user_id, provider, external_id) values ($1, 'telegram', '1')").bind(u).execute(&pool).await), UNIQUE_VIOLATION);
    assert_eq!(
        code(
            sqlx::query("update hub.users set status = 'banned' where id = $1")
                .bind(u)
                .execute(&pool)
                .await
        ),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(
            sqlx::query("update hub.users set referred_by = id where id = $1")
                .bind(u)
                .execute(&pool)
                .await
        ),
        CHECK_VIOLATION,
        "самореферал"
    );

    // RESTRICT на hub.bots и billing.plans
    assert_eq!(
        code(
            sqlx::query("delete from hub.bots where code = 'diary'")
                .execute(&pool)
                .await
        ),
        RESTRICT_VIOLATION
    );
    grant(&pool, u, "pro", "-1 day", Some("1 day")).await;
    assert_eq!(
        code(
            sqlx::query("delete from billing.plans where code = 'pro'")
                .execute(&pool)
                .await
        ),
        RESTRICT_VIOLATION
    );
}

#[sqlx::test]
async fn updated_at_is_touched_on_update(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    let before: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("select updated_at from hub.users where id = $1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    exec(
        &pool,
        &format!("update hub.users set display_name = 'x' where id = {u}"),
    )
    .await;
    let after: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("select updated_at from hub.users where id = $1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(after > before);
}

// ---------- 5. каскады ----------

#[sqlx::test]
async fn deleting_user_cascades_all_personal_data(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    let friend = ensure_user(&pool, "2").await;
    exec(
        &pool,
        &format!("update hub.users set referred_by = {u} where id = {friend}"),
    )
    .await;
    let t = new_title(&pool, 1).await;

    exec(&pool, &format!(
        "insert into hub.user_bots (user_id, bot_code, chat_id) values ({u}, 'diary', 42);
         insert into billing.user_feature_overrides (user_id, feature_key) values ({u}, 'diary.import');
         insert into billing.usage_counters (user_id, feature_key, period_start, used) values ({u}, 'diary.max_entries', current_date, 3);
         insert into diary.entries (user_id, title_id, status) values ({u}, {t}, 'planned');
         insert into diary.events (user_id, title_id, kind) values ({u}, {t}, 'added');
         insert into diary.settings (user_id) values ({u});
         insert into diary.import_jobs (user_id, source, external_username) values ({u}, 'shikimori', 'someone');
         insert into hub.outbox (topic, payload) values ('user.deleted', '{{}}');
         insert into hub.audit_log (actor_type, action, entity, entity_id) values ('system', 'test', 'user', '{u}');"
    )).await;
    grant(&pool, u, "pro", "-1 day", Some("10 days")).await;
    let sub = scalar_i64(
        &pool,
        &format!("select id from billing.subscriptions where user_id = {u}"),
    )
    .await;
    exec(&pool, &format!("insert into billing.payments (user_id, subscription_id, bot_code, provider_charge_id, amount, status) values ({u}, {sub}, 'diary', 'ch-1', 299, 'paid')")).await;

    let personal = [
        "hub.identities",
        "hub.user_settings",
        "hub.user_bots",
        "billing.subscriptions",
        "billing.user_feature_overrides",
        "billing.usage_counters",
        "diary.entries",
        "diary.events",
        "diary.settings",
        "diary.import_jobs",
    ];
    for table in personal {
        assert_eq!(
            scalar_i64(
                &pool,
                &format!("select count(*) from {table} where user_id = {u}")
            )
            .await,
            1,
            "до удаления: {table}"
        );
    }
    let catalog_before = (
        scalar_i64(&pool, "select count(*) from catalog.titles").await,
        scalar_i64(&pool, "select count(*) from billing.features").await,
        scalar_i64(&pool, "select count(*) from billing.plan_features").await,
        scalar_i64(&pool, "select count(*) from hub.bots").await,
    );

    exec(&pool, &format!("delete from hub.users where id = {u}")).await;

    for table in personal {
        assert_eq!(
            scalar_i64(
                &pool,
                &format!("select count(*) from {table} where user_id = {u}")
            )
            .await,
            0,
            "после удаления: {table}"
        );
    }
    // платёж остаётся обезличенным
    let (payment_user, payment_sub): (Option<i64>, Option<i64>) = sqlx::query_as(
        "select user_id, subscription_id from billing.payments where provider_charge_id = 'ch-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((payment_user, payment_sub), (None, None));
    // приглашённый остаётся, ссылка на удалённого обнулена
    let referred_by: Option<i64> =
        sqlx::query_scalar("select referred_by from hub.users where id = $1")
            .bind(friend)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(referred_by, None);
    // каталог, биллинг-справочники, outbox и аудит не тронуты
    let catalog_after = (
        scalar_i64(&pool, "select count(*) from catalog.titles").await,
        scalar_i64(&pool, "select count(*) from billing.features").await,
        scalar_i64(&pool, "select count(*) from billing.plan_features").await,
        scalar_i64(&pool, "select count(*) from hub.bots").await,
    );
    assert_eq!(catalog_before, catalog_after);
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from hub.outbox where topic = 'user.deleted'"
        )
        .await,
        1
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from hub.audit_log").await,
        1
    );
}

// ---------- 6. триграм-поиск ----------

#[sqlx::test]
async fn trigram_search_finds_typos_and_uses_index(pool: PgPool) {
    // 60 тысяч тайтлов со случайными кириллическими названиями (алфавит 32 буквы, как у настоящих названий) + целевые
    exec(&pool, "
        insert into catalog.titles (shikimori_id, name_orig, release_status)
        select i, 'orig ' || i, 'released' from generate_series(1, 60000) i;
        insert into catalog.title_names (title_id, name, kind)
        select t.id,
               (select string_agg(chr(1072 + (abs(hashtext(t.id::text || ':' || g)) % 32)), '') from generate_series(1, 14) g),
               'main'
        from catalog.titles t;
        insert into catalog.titles (shikimori_id, name_orig, release_status) values (900001, 'Shingeki no Kyojin', 'released'), (900002, 'Naruto', 'released');
        insert into catalog.title_names (title_id, name, kind)
        select id, 'Атака титанов', 'main' from catalog.titles where shikimori_id = 900001;
        insert into catalog.title_names (title_id, name, kind)
        select id, 'Naruto', 'main' from catalog.titles where shikimori_id = 900002;
        analyze catalog.title_names;
    ").await;

    let search = "select t.shikimori_id from catalog.title_names n join catalog.titles t on t.id = n.title_id
                  where lower(n.name) % lower($1) order by similarity(lower(n.name), lower($1)) desc limit 5";

    // опечатка в кириллице: «титонов» вместо «титанов»
    let found: Vec<i64> = sqlx::query_scalar(search)
        .bind("Атака титонов")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        found.first(),
        Some(&900001),
        "кириллица с опечаткой: {found:?}"
    );
    // регистр не важен
    let found: Vec<i64> = sqlx::query_scalar(search)
        .bind("АТАКА ТИТАНОВ")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(found.first(), Some(&900001));
    // латиница с опечаткой
    let found: Vec<i64> = sqlx::query_scalar(search)
        .bind("Narutto")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        found.first(),
        Some(&900002),
        "латиница с опечаткой: {found:?}"
    );

    // план запроса использует GIN-индекс
    let plan: Vec<String> =
        sqlx::query_scalar("explain select title_id from catalog.title_names where lower(name) % lower('Атака титонов')").fetch_all(&pool).await.unwrap();
    let plan = plan.join("\n");
    assert!(
        plan.contains("title_names_name_trgm_idx"),
        "индекс не используется:\n{plan}"
    );
    assert!(
        !plan.contains("Seq Scan on title_names"),
        "полный перебор:\n{plan}"
    );

    // То же, когда запрос идёт prepared statement'ом с generic-планом (так делает sqlx после нескольких вызовов).
    let mut conn = pool.acquire().await.unwrap();
    sqlx::raw_sql("set plan_cache_mode = force_generic_plan; prepare trgm_search (text) as select title_id from catalog.title_names where lower(name) % lower($1)")
        .execute(&mut *conn)
        .await
        .unwrap();
    let plan: Vec<String> = sqlx::query_scalar("explain execute trgm_search ('Атака титонов')")
        .fetch_all(&mut *conn)
        .await
        .unwrap();
    let plan = plan.join("\n");
    assert!(
        plan.contains("title_names_name_trgm_idx"),
        "generic-план не использует индекс:\n{plan}"
    );
}

// ---------- индексы под внешние ключи ----------

/// Каскадное удаление пользователя и RESTRICT-проверки ходят по колонкам внешних ключей.
/// Без индекса с этими колонками первыми каждая такая проверка — полный перебор таблицы.
/// Тест ловит и будущие миграции, где индекс забыли.
#[sqlx::test]
async fn every_foreign_key_has_a_supporting_index(pool: PgPool) {
    let missing: Vec<(String, String)> = sqlx::query_as(
        "select c.conrelid::regclass::text, c.conname
         from pg_constraint c
         where c.contype = 'f'
           and c.connamespace in (select oid from pg_namespace where nspname in ('hub', 'billing', 'catalog', 'diary'))
           and not exists (
               select 1
               from pg_index i
               where i.indrelid = c.conrelid
                 and i.indisvalid
                 -- ведущие колонки индекса совпадают с колонками ключа
                 and (select array_agg(k order by ord)
                      from unnest(i.indkey::int2[]) with ordinality as t(k, ord)
                      where ord <= cardinality(c.conkey)) = c.conkey
                 -- частичный индекс годится, только если он отсекает NULL (запрос ключа `col = $1` его подразумевает)
                 and (i.indpred is null or pg_get_expr(i.indpred, i.indrelid) like '%IS NOT NULL%')
           )
         order by 1, 2",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(missing.is_empty(), "внешние ключи без индекса: {missing:?}");
}

// ---------- франшизы ----------

#[sqlx::test]
async fn franchise_tables_keep_one_franchise_per_title_and_cascade(pool: PgPool) {
    let t1 = new_title(&pool, 1).await;
    let t2 = new_title(&pool, 2).await;
    exec(&pool, "insert into catalog.franchises default values; insert into catalog.franchises default values").await;
    let (a, b): (i64, i64) = sqlx::query_as("select min(id), max(id) from catalog.franchises")
        .fetch_one(&pool)
        .await
        .unwrap();
    exec(&pool, &format!("insert into catalog.franchise_titles (title_id, franchise_id) values ({t1}, {a}), ({t2}, {a})")).await;
    // тайтл состоит не более чем в одной франшизе
    assert_eq!(
        code(
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "insert into catalog.franchise_titles (title_id, franchise_id) values ({t1}, {b})"
            )))
            .execute(&pool)
            .await
        ),
        UNIQUE_VIOLATION
    );
    // ключ источника однозначен; пустой и слишком длинный ключ отклоняются; неизвестный источник — нет
    exec(&pool, &format!("insert into catalog.franchise_keys (provider, key, franchise_id) values ('shikimori', 'k', {a})")).await;
    assert_eq!(
        code(sqlx::query(sqlx::AssertSqlSafe(format!("insert into catalog.franchise_keys (provider, key, franchise_id) values ('shikimori', 'k', {b})"))).execute(&pool).await),
        UNIQUE_VIOLATION
    );
    assert_eq!(
        code(sqlx::query(sqlx::AssertSqlSafe(format!("insert into catalog.franchise_keys (provider, key, franchise_id) values ('shikimori', '', {b})"))).execute(&pool).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(sqlx::query(sqlx::AssertSqlSafe(format!("insert into catalog.franchise_keys (provider, key, franchise_id) values ('nope', 'x', {b})"))).execute(&pool).await),
        RESTRICT_VIOLATION
    );
    // блокировка автопривязки: одна на тайтл, уходит вместе с тайтлом
    exec(
        &pool,
        &format!("insert into catalog.franchise_blocks (title_id) values ({t2})"),
    )
    .await;
    assert_eq!(
        code(
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "insert into catalog.franchise_blocks (title_id) values ({t2})"
            )))
            .execute(&pool)
            .await
        ),
        UNIQUE_VIOLATION
    );
    // удаление франшизы убирает её ключи и членство; удаление тайтла — только его членство
    exec(
        &pool,
        &format!("delete from catalog.titles where id = {t2}"),
    )
    .await;
    assert_eq!(
        scalar_i64(&pool, "select count(*) from catalog.franchise_titles").await,
        1
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from catalog.franchise_blocks").await,
        0,
        "блокировка уходит вместе с тайтлом"
    );
    exec(
        &pool,
        &format!("delete from catalog.franchises where id = {a}"),
    )
    .await;
    assert_eq!(
        scalar_i64(&pool, "select count(*) from catalog.franchise_titles").await,
        0
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from catalog.franchise_keys").await,
        0
    );
}

#[sqlx::test]
async fn diary_settings_get_grouping_on_and_a_known_preferred_source(pool: PgPool) {
    let u = ensure_user(&pool, "77").await;
    exec(
        &pool,
        &format!("insert into diary.settings (user_id) values ({u})"),
    )
    .await;
    assert_eq!(
        scalar_i64(
            &pool,
            &format!(
                "select group_franchises::int::bigint from diary.settings where user_id = {u}"
            )
        )
        .await,
        1
    );
    exec(
        &pool,
        &format!("update diary.settings set preferred_source = 'anilibria' where user_id = {u}"),
    )
    .await;
    assert_eq!(
        code(
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "update diary.settings set preferred_source = 'nope' where user_id = {u}"
            )))
            .execute(&pool)
            .await
        ),
        RESTRICT_VIOLATION
    );
}

// ---------- миграции и роли ----------

async fn create_empty_db(admin: &PgPool, name: &str, owner: Option<&str>) {
    exec(
        admin,
        &format!("drop database if exists {name} with (force)"),
    )
    .await;
    let owner = owner.map_or(String::new(), |o| format!("owner {o}"));
    exec(
        admin,
        &format!("create database {name} template template0 encoding 'UTF8' {owner}"),
    )
    .await;
}

#[sqlx::test]
async fn migrations_apply_twice_on_an_empty_database(_: PgPoolOptions, opts: PgConnectOptions) {
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await
        .unwrap();
    create_empty_db(&admin, "empty_twice", None).await;

    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(opts.database("empty_twice"))
        .await
        .unwrap();
    MIGRATOR
        .run(&pool)
        .await
        .expect("первый прогон на пустой базе");
    MIGRATOR
        .run(&pool)
        .await
        .expect("повторный прогон на мигрированной базе");
    assert_eq!(
        scalar_i64(&pool, "select count(*) from _sqlx_migrations where success").await,
        MIGRATOR.iter().count() as i64
    );

    pool.close().await;
    exec(&admin, "drop database empty_twice").await;
}

/// Миграции не должны требовать суперпользователя: pg_trgm — trusted-расширение (PG13+), его может создать владелец БД.
/// Так приложению можно выдать отдельную роль-мигратор вместо суперпользователя.
#[sqlx::test]
async fn migrations_apply_as_non_superuser_database_owner(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await
        .unwrap();
    exec(&admin, "drop database if exists owner_run with (force)").await;
    exec(&admin, "drop role if exists migrator_role").await;
    exec(
        &admin,
        "create role migrator_role login password 'migrator' nosuperuser nocreatedb nocreaterole",
    )
    .await;
    create_empty_db(&admin, "owner_run", Some("migrator_role")).await;

    let owner_opts = opts
        .clone()
        .username("migrator_role")
        .password("migrator")
        .database("owner_run");
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(owner_opts)
        .await
        .unwrap();
    let is_super: bool =
        sqlx::query_scalar("select rolsuper from pg_roles where rolname = current_user")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!is_super, "роль должна быть без прав суперпользователя");
    MIGRATOR
        .run(&pool)
        .await
        .expect("миграции от имени владельца БД без суперпользователя");
    assert_eq!(
        scalar_i64(&pool, "select count(*) from billing.plans").await,
        2
    );

    pool.close().await;
    exec(&admin, "drop database owner_run").await;
    exec(&admin, "drop role migrator_role").await;
}

// ---------- referral_code ----------

#[sqlx::test]
async fn referral_codes_are_short_and_unique(pool: PgPool) {
    exec(
        &pool,
        "insert into hub.users (display_name) select 'u' || i from generate_series(1, 5000) i",
    )
    .await;
    assert_eq!(
        scalar_i64(&pool, "select count(distinct referral_code) from hub.users").await,
        5000
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from hub.users where referral_code !~ '^[0-9a-f]{10}$'"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn migration_refuses_database_with_c_locale(_: PgPoolOptions, opts: PgConnectOptions) {
    // В локали C триграммы кириллицы пустые; миграция catalog должна упасть понятной ошибкой, а не молча.
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await
        .unwrap();
    exec(&admin, "drop database if exists trgm_c_locale_guard").await;
    exec(
        &admin,
        "create database trgm_c_locale_guard template template0 encoding 'UTF8' locale 'C'",
    )
    .await;

    let c_pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(opts.database("trgm_c_locale_guard"))
        .await
        .unwrap();
    let err = MIGRATOR
        .run(&c_pool)
        .await
        .expect_err("миграции не должны проходить в локали C");
    assert!(
        err.to_string().contains("pg_trgm не видит кириллицу"),
        "неожиданная ошибка: {err}"
    );

    c_pool.close().await;
    exec(&admin, "drop database trgm_c_locale_guard").await;
}

// ---------- правило «view только с user_id» ----------

#[sqlx::test]
async fn views_push_user_id_filter_down(pool: PgPool) {
    exec(
        &pool,
        "
        insert into hub.users (display_name) select 'u' || i from generate_series(1, 20000) i;
        insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at)
        select id, 'pro', 'active', 'grant', now() - interval '1 day', now() + interval '10 days'
        from hub.users where id % 10 = 0;
        analyze hub.users; analyze billing.subscriptions; analyze billing.user_feature_overrides;
    ",
    )
    .await;

    for sql in [
        "explain select * from billing.v_user_plan where user_id = 12345",
        "explain select * from billing.v_user_features where user_id = 12345",
    ] {
        let plan: Vec<String> = sqlx::query_scalar(sql).fetch_all(&pool).await.unwrap();
        let plan = plan.join("\n");
        assert!(
            plan.contains("users_pkey"),
            "фильтр по user_id не дошёл до hub.users:\n{plan}"
        );
        assert!(
            !plan.contains("Seq Scan on users"),
            "полный перебор пользователей:\n{plan}"
        );
    }
}

// ---------- 7. миграции ----------

fn migration_files() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "sql"))
        .collect();
    files.sort();
    files
}

#[sqlx::test]
async fn migrations_are_idempotent(_: PgPoolOptions, opts: PgConnectOptions) {
    // Сырой повтор каждого файла сразу после его применения не ломается и не меняет данные.
    // (Повторять старый файл после более поздних нельзя: например, 0008 расширил представление из 0003,
    // и старый DDL его «усёк» бы. Для уже мигрированной базы повтор — это sqlx: он ничего не делает.)
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await
        .unwrap();
    create_empty_db(&admin, "idem_raw", None).await;
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(opts.database("idem_raw"))
        .await
        .unwrap();

    for file in migration_files() {
        let sql = std::fs::read_to_string(&file).unwrap();
        // 0001 — стартовая таблица первого этапа (CREATE TABLE без IF NOT EXISTS), её повтор не поддерживается.
        let passes = if file
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("0001_"))
        {
            1
        } else {
            2
        };
        for pass in 1..=passes {
            sqlx::raw_sql(sqlx::AssertSqlSafe(sql.clone()))
                .execute(&pool)
                .await
                .unwrap_or_else(|e| panic!("{} (прогон {pass}): {e}", file.display()));
        }
    }
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from hub.bots where visible = (code in ('diary', 'hub'))
             and code in ('diary', 'hub', 'moderation', 'announcer')"
        )
        .await,
        4,
        "служебные боты скрыты, остальные видны"
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from billing.plans").await,
        2
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from billing.plan_features").await,
        18,
        "два тарифа × (лимит записей, импорт, подписки на озвучку, подписки на выход серий, свой момент уведомления, друзья, приглашения в сутки, отправки в сутки, вопросы ИИ-маскоту в сутки)"
    );

    // стартовая таблица из 0001 заменена hub.users
    let legacy: Option<String> = sqlx::query_scalar("select to_regclass('public.users')::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(legacy, None);

    pool.close().await;
    exec(&admin, "drop database idem_raw").await;
}

#[sqlx::test]
async fn sqlx_rerun_on_migrated_database_is_a_noop(pool: PgPool) {
    let bots = scalar_i64(&pool, "select count(*) from hub.bots").await;
    MIGRATOR.run(&pool).await.unwrap();
    assert_eq!(
        scalar_i64(&pool, "select count(*) from hub.bots").await,
        bots
    );
}

#[sqlx::test]
async fn schemas_and_seed_are_in_place(pool: PgPool) {
    let schemas: Vec<String> = sqlx::query_scalar("select schema_name from information_schema.schemata where schema_name in ('hub','billing','catalog','diary') order by 1").fetch_all(&pool).await.unwrap();
    assert_eq!(schemas, ["billing", "catalog", "diary", "hub"]);

    // enum-типов нет: статусы — text + CHECK
    assert_eq!(scalar_i64(&pool, "select count(*) from pg_type t join pg_namespace n on n.oid = t.typnamespace where t.typtype = 'e' and n.nspname in ('hub','billing','catalog','diary')").await, 0);

    let plans: Vec<(String, i32, i32, Option<i32>)> = sqlx::query_as(
        "select code, rank, price_stars, period_days from billing.plans order by rank",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        plans,
        [
            ("free".to_string(), 0, 0, None),
            ("pro".to_string(), 10, 299, Some(30))
        ]
    );
}

// ---------- 0008: hub-домен ----------

#[sqlx::test]
async fn referral_is_attributed_only_when_the_user_is_created(pool: PgPool) {
    let referrer = ensure_user(&pool, "1").await;
    let code: String = sqlx::query_scalar("select referral_code from hub.users where id = $1")
        .bind(referrer)
        .fetch_one(&pool)
        .await
        .unwrap();

    // новый пользователь с кодом: привязан
    let (invitee, created): (i64, bool) = sqlx::query_as(
        "select uid, was_created from hub.ensure_user_ex('telegram', '2', null, null, $1)",
    )
    .bind(&code)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(created);
    let by: Option<i64> = sqlx::query_scalar("select referred_by from hub.users where id = $1")
        .bind(invitee)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(by, Some(referrer));

    // тот же пользователь заходит снова с чужим кодом: не создан, не перепривязан
    let other = ensure_user(&pool, "3").await;
    let other_code: String =
        sqlx::query_scalar("select referral_code from hub.users where id = $1")
            .bind(other)
            .fetch_one(&pool)
            .await
            .unwrap();
    let (again, created): (i64, bool) = sqlx::query_as(
        "select uid, was_created from hub.ensure_user_ex('telegram', '2', null, null, $1)",
    )
    .bind(&other_code)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((again, created), (invitee, false));
    let by: Option<i64> = sqlx::query_scalar("select referred_by from hub.users where id = $1")
        .bind(invitee)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        by,
        Some(referrer),
        "повторный вход не перезаписывает приглашающего"
    );

    // существующий пользователь без реферала не получает его задним числом
    sqlx::query("select * from hub.ensure_user_ex('telegram', '3', null, null, $1)")
        .bind(&code)
        .execute(&pool)
        .await
        .unwrap();
    let by: Option<i64> = sqlx::query_scalar("select referred_by from hub.users where id = $1")
        .bind(other)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(by, None);

    // неизвестный код и неактивный приглашающий игнорируются
    let (stranger, _): (i64, bool) =
        sqlx::query_as("select uid, was_created from hub.ensure_user_ex('telegram', '4', null, null, 'ffffffffff')").fetch_one(&pool).await.unwrap();
    exec(
        &pool,
        &format!("update hub.users set status = 'blocked' where id = {referrer}"),
    )
    .await;
    let (blocked_ref, _): (i64, bool) = sqlx::query_as(
        "select uid, was_created from hub.ensure_user_ex('telegram', '5', null, null, $1)",
    )
    .bind(&code)
    .fetch_one(&pool)
    .await
    .unwrap();
    for u in [stranger, blocked_ref] {
        let by: Option<i64> = sqlx::query_scalar("select referred_by from hub.users where id = $1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(by, None);
    }

    // события: user.created на каждого, referral.attributed ровно один
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from hub.outbox where topic = 'user.created'"
        )
        .await,
        5
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from hub.outbox where topic = 'referral.attributed'"
        )
        .await,
        1
    );
}

#[sqlx::test]
async fn emit_event_writes_a_versioned_envelope(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    let id: uuid::Uuid =
        sqlx::query_scalar("select hub.emit_event('demo.happened', $1, '{\"a\": 1}')")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    let (topic, payload): (String, serde_json::Value) =
        sqlx::query_as("select topic, payload from hub.outbox where payload->>'id' = $1")
            .bind(id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(topic, "demo.happened");
    assert_eq!(payload["v"], 1);
    assert_eq!(payload["topic"], "demo.happened");
    assert_eq!(payload["user_id"], u);
    assert_eq!(payload["data"]["a"], 1);
    assert!(payload["ts"].as_str().unwrap().ends_with('Z'));
}

#[sqlx::test]
async fn auto_renewing_subscription_keeps_access_during_renewal_grace(pool: PgPool) {
    let renewing = ensure_user(&pool, "1").await;
    let insert = |user: i64, ends: &'static str, auto: bool| {
        let pool = pool.clone();
        async move {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "insert into billing.subscriptions (user_id, plan_code, status, source, starts_at, ends_at, auto_renew)
                 values ($1, 'pro', 'active', 'payment', now() - interval '40 days', now() - interval '{ends}', $2)"
            )))
            .bind(user)
            .bind(auto)
            .execute(&pool)
            .await
            .unwrap();
        }
    };
    insert(renewing, "30 minutes", true).await;
    assert_eq!(
        plan_of(&pool, renewing).await.0,
        "pro",
        "в пределах запаса автопродляемая ещё действует"
    );

    let late = ensure_user(&pool, "2").await;
    insert(late, "2 hours", true).await;
    assert_eq!(
        plan_of(&pool, late).await.0,
        "free",
        "за пределами запаса — free"
    );

    let manual = ensure_user(&pool, "3").await;
    insert(manual, "1 minute", false).await;
    assert_eq!(
        plan_of(&pool, manual).await.0,
        "free",
        "без автопродления запаса нет"
    );
}

#[sqlx::test]
async fn period_start_follows_the_users_timezone(pool: PgPool) {
    let today: chrono::NaiveDate =
        sqlx::query_scalar("select (now() at time zone 'Europe/Moscow')::date")
            .fetch_one(&pool)
            .await
            .unwrap();
    let day: chrono::NaiveDate =
        sqlx::query_scalar("select billing.current_period_start('day', 'Europe/Moscow')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(day, today);
    let month: chrono::NaiveDate =
        sqlx::query_scalar("select billing.current_period_start('month', 'Europe/Moscow')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        month,
        chrono::NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap()
    );
    let none: chrono::NaiveDate =
        sqlx::query_scalar("select billing.current_period_start('none', 'UTC')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(none, chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap());
}

#[sqlx::test]
async fn integrity_indexes_prevent_double_auto_renew_and_double_referral_reward(pool: PgPool) {
    let u = ensure_user(&pool, "1").await;
    let auto = "insert into billing.subscriptions (user_id, plan_code, status, source, auto_renew) values ($1, 'pro', 'active', 'payment', true)";
    sqlx::query(auto).bind(u).execute(&pool).await.unwrap();
    assert_eq!(
        code(sqlx::query(auto).bind(u).execute(&pool).await),
        UNIQUE_VIOLATION,
        "вторая автопродляемая на тот же тариф"
    );

    let referral = "insert into billing.subscriptions (user_id, plan_code, status, source, provider_subscription_id) values ($1, 'pro', 'active', 'referral', 'referral:42')";
    let other = ensure_user(&pool, "2").await;
    sqlx::query(referral)
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        code(sqlx::query(referral).bind(other).execute(&pool).await),
        UNIQUE_VIOLATION,
        "награда за одного приглашённого только раз"
    );
}

// ---------- 8. миграция 0010 на заполненной базе ----------

/// Применяет миграции до 0010 (не включая): состояние 0009, в которое потом накатывается 0010 (и следующие), как на живой базе.
async fn db_at_0009(admin: &PgPool, opts: &PgConnectOptions, name: &str) -> PgPool {
    create_empty_db(admin, name, None).await;
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(opts.clone().database(name))
        .await
        .unwrap();
    for file in migration_files() {
        // имена файлов начинаются с номера из четырёх цифр: всё, что не меньше «0010», в состояние 0009 не входит
        if file
            .file_name()
            .is_some_and(|n| n.to_string_lossy().as_ref() >= "0010")
        {
            continue;
        }
        exec(&pool, &std::fs::read_to_string(&file).unwrap()).await;
    }
    pool
}

fn migration_0010() -> String {
    let file = migration_files()
        .into_iter()
        .find(|f| {
            f.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("0010_"))
        })
        .expect("миграция 0010");
    std::fs::read_to_string(file).unwrap()
}

/// Заполняет базу в состоянии 0009: `titles` тайтлов (каждый второй с `mal_id`), по два названия, жанры, записи дневника, задача импорта.
async fn seed_0009(pool: &PgPool, titles: i64) {
    exec(
        pool,
        "insert into catalog.genres (shikimori_id, name_ru, name_en, is_adult) values
            (1, 'Экшен', 'Action', false), (12, 'Хентай', 'Hentai', true), (59, 'Хентай', 'Hentai', true), (34, 'Юри', 'Yuri', true)",
    )
    .await;
    exec(
        pool,
        &format!(
            "insert into catalog.titles (shikimori_id, mal_id, name_orig, name_ru, kind, release_status, episodes_total, episodes_aired,
                                         aired_on, score, synced_at, members, is_adult)
             select g, case when g % 2 = 0 then g end, 'Title ' || g, 'Тайтл ' || g, 'tv', 'released', 12, 12,
                    date '2010-01-01' + (g % 3000), 7.5, case when g % 10 = 9 then null else now() end, g % 1000, g % 97 = 0
             from generate_series(1, {titles}) g"
        ),
    )
    .await;
    exec(
        pool,
        "insert into catalog.title_names (title_id, name, kind, lang)
         select id, name_orig, 'orig', null from catalog.titles
         union all select id, name_ru, 'main', 'ru' from catalog.titles",
    )
    .await;
    exec(
        pool,
        "insert into catalog.title_genres (title_id, genre_id)
         select t.id, g.id from catalog.titles t join catalog.genres g on g.shikimori_id = case when t.id % 3 = 0 then 12 else 1 end",
    )
    .await;
    let user = ensure_user(pool, "mig-user").await;
    exec(
        pool,
        &format!(
            "insert into diary.entries (user_id, title_id, status, progress)
             select {user}, id, 'watching', 3 from catalog.titles where id % 5 = 0"
        ),
    )
    .await;
    exec(
        pool,
        &format!(
            "insert into diary.import_jobs (user_id, source, external_username, status) values ({user}, 'shikimori', 'nick', 'done')"
        ),
    )
    .await;
    exec(
        pool,
        "insert into diary.import_items (job_id, shikimori_id, status, progress, state)
         select (select id from diary.import_jobs limit 1), g, 'watching', 1, 'added' from generate_series(1, 50) g",
    )
    .await;
}

#[sqlx::test]
async fn catalog_providers_migration_keeps_ids_links_and_data(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await
        .unwrap();
    let pool = db_at_0009(&admin, &opts, "mig_filled").await;
    seed_0009(&pool, 2000).await;
    // две записи с одним mal_id (в старой схеме индекс по mal_id не уникален): миграция не должна падать
    exec(
        &pool,
        "update catalog.titles set mal_id = 4 where shikimori_id = 6",
    )
    .await;

    let before_ids = scalar_i64(
        &pool,
        "select coalesce(sum(id), 0)::bigint from catalog.titles",
    )
    .await;
    let before_titles = scalar_i64(&pool, "select count(*) from catalog.titles").await;
    let before_entries = scalar_i64(&pool, "select count(*) from diary.entries").await;
    let before_names = scalar_i64(&pool, "select count(*) from catalog.title_names").await;
    let before_links = scalar_i64(&pool, "select count(*) from catalog.title_genres").await;

    let sql = migration_0010();
    exec(&pool, &sql).await;

    // идентификаторы и связи не изменились
    assert_eq!(
        scalar_i64(
            &pool,
            "select coalesce(sum(id), 0)::bigint from catalog.titles"
        )
        .await,
        before_ids
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from catalog.titles").await,
        before_titles
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from diary.entries").await,
        before_entries
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from catalog.title_names").await,
        before_names
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from catalog.title_genres").await,
        before_links
    );
    assert_eq!(
        scalar_i64(&pool, "select count(*) from diary.entries e left join catalog.titles t on t.id = e.title_id where t.id is null").await,
        0,
        "записи дневника по-прежнему ссылаются на существующие тайтлы"
    );

    // соответствия внешних id перенесены
    assert_eq!(
        scalar_i64(&pool, "select count(*) from catalog.title_external_ids where provider = 'shikimori' and origin = 'legacy'").await,
        before_titles
    );
    let mal_titles = scalar_i64(
        &pool,
        "select count(distinct mal_id) from catalog.titles where mal_id is not null",
    )
    .await;
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from catalog.title_external_ids where provider = 'mal'"
        )
        .await,
        mal_titles,
        "дубль mal_id не создаёт второго соответствия и не роняет миграцию"
    );

    // записи Shikimori синтезированы только для тайтлов с деталями и пересобираемы без сети
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from catalog.source_records where provider = 'shikimori'"
        )
        .await,
        scalar_i64(
            &pool,
            "select count(*) from catalog.titles where synced_at is not null"
        )
        .await
    );
    let payload: serde_json::Value = sqlx::query_scalar(
        "select payload from catalog.source_records where provider = 'shikimori' and external_id = '10'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(payload["names"].as_array().unwrap().len(), 2);
    assert_eq!(payload["release_status"], "released");
    assert_eq!(payload["cross_ids"][0]["provider"], "mal");
    assert_eq!(payload["genres"].as_array().unwrap().len(), 1);
    assert!(!payload.to_string().contains("hls") && !payload.to_string().contains("magnet"));

    // жанры: канонические коды, дубль Hentai (12 и 59) указывает на один жанр
    let hentai_aliases = scalar_i64(
        &pool,
        "select count(distinct genre_id) from catalog.genre_aliases where provider = 'shikimori' and key in ('12', '59')",
    )
    .await;
    assert_eq!(hentai_aliases, 1);
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from catalog.genres where code = 'hentai'"
        )
        .await,
        1
    );

    // импорт: ключ строки — external_id, источник проверяется по реестру
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from diary.import_items where external_id = shikimori_id::text"
        )
        .await,
        50
    );
    let pk: String = sqlx::query_scalar(
        "select pg_get_constraintdef(oid) from pg_constraint where conname = 'import_items_pkey' and conrelid = 'diary.import_items'::regclass",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        pk.contains("external_id") && !pk.contains("shikimori_id"),
        "{pk}"
    );
    let bad = sqlx::query(
        "insert into diary.import_jobs (user_id, source, external_username) select user_id, 'bogus', 'x' from diary.import_jobs limit 1",
    )
    .execute(&pool)
    .await;
    assert!(
        bad.is_err(),
        "источник импорта обязан быть в реестре провайдеров"
    );
    exec(&pool, "insert into diary.import_jobs (user_id, source, external_username, status) select user_id, 'anilist', 'x', 'done' from diary.import_jobs limit 1").await;

    // повторный прогон безопасен и ничего не меняет
    let counts = |p: &PgPool| {
        let p = p.clone();
        async move {
            scalar_i64(
                &p,
                "select (select count(*) from catalog.title_external_ids) * 1000003 + (select count(*) from catalog.source_records) * 1009
                        + (select count(*) from catalog.genre_aliases)",
            )
            .await
        }
    };
    let first = counts(&pool).await;
    exec(&pool, &sql).await;
    assert_eq!(counts(&pool).await, first);

    // шов для новых источников: тайтл без Shikimori допустим
    exec(&pool, "insert into catalog.titles (shikimori_id, name_orig, release_status) values (null, 'No Shiki', 'anons'), (null, 'No Shiki 2', 'anons')").await;
    // но два одинаковых соответствия внешнего id запрещены
    let t = scalar_i64(
        &pool,
        "select id from catalog.titles where name_orig = 'No Shiki'",
    )
    .await;
    let t2 = scalar_i64(
        &pool,
        "select id from catalog.titles where name_orig = 'No Shiki 2'",
    )
    .await;
    exec(&pool, &format!("insert into catalog.title_external_ids (title_id, provider, external_id) values ({t}, 'anilist', '777')")).await;
    assert!(
        sqlx::query(sqlx::AssertSqlSafe(format!("insert into catalog.title_external_ids (title_id, provider, external_id) values ({t2}, 'anilist', '777')")))
            .execute(&pool)
            .await
            .is_err(),
        "один внешний тайтл — в одном каноническом"
    );
    assert!(
        sqlx::query(sqlx::AssertSqlSafe(format!("insert into catalog.title_external_ids (title_id, provider, external_id) values ({t}, 'anilist', '778')")))
            .execute(&pool)
            .await
            .is_err(),
        "у канонического тайтла один id на провайдера"
    );

    pool.close().await;
    exec(&admin, "drop database if exists mig_filled with (force)").await;
}

/// Замер: миграция на 300 тыс. тайтлов (не часть обычного прогона). Запуск:
///   cargo test --features db-tests --test db catalog_providers_migration_timing -- --ignored --nocapture
#[sqlx::test]
#[ignore]
async fn catalog_providers_migration_timing_on_300k_titles(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await
        .unwrap();
    let pool = db_at_0009(&admin, &opts, "mig_300k").await;
    let seed_started = std::time::Instant::now();
    seed_0009(&pool, 300_000).await;
    exec(&pool, "analyze").await;
    println!("seed 300k titles: {:?}", seed_started.elapsed());

    let sql = migration_0010();
    let started = std::time::Instant::now();
    exec(&pool, &sql).await;
    let first = started.elapsed();
    let started = std::time::Instant::now();
    exec(&pool, &sql).await;
    let second = started.elapsed();
    println!("migration 0010 on 300k titles: first run {first:?}, repeat run {second:?}");
    assert!(
        first < std::time::Duration::from_secs(120),
        "миграция слишком долгая: {first:?}"
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "select count(*) from catalog.title_external_ids where provider = 'shikimori'"
        )
        .await,
        300_000
    );
    pool.close().await;
    exec(&admin, "drop database if exists mig_300k with (force)").await;
}

/// Миграция 0011: происхождение соответствия расширено значением `diary_add` (тайтл добавлен из результата живого поиска), прочее по-прежнему отвергается.
#[sqlx::test]
async fn external_id_origin_accepts_diary_add_and_rejects_unknown_values(pool: PgPool) {
    exec(&pool, "insert into catalog.titles (shikimori_id, name_orig, release_status) values (null, 'Origin Test', 'anons')").await;
    let t = scalar_i64(
        &pool,
        "select id from catalog.titles where name_orig = 'Origin Test'",
    )
    .await;
    for origin in ["provider", "crossref", "manual", "legacy", "diary_add"] {
        exec(
            &pool,
            &format!("insert into catalog.title_external_ids (title_id, provider, external_id, origin) values ({t}, 'anilist', 'o-{origin}', '{origin}') on conflict do nothing"),
        )
        .await;
    }
    // уникально «один id на провайдера у тайтла», поэтому проверяем именно ограничение значения на отдельном тайтле
    exec(&pool, "insert into catalog.titles (shikimori_id, name_orig, release_status) values (null, 'Origin Test 2', 'anons')").await;
    let t2 = scalar_i64(
        &pool,
        "select id from catalog.titles where name_orig = 'Origin Test 2'",
    )
    .await;
    let res = sqlx::query(sqlx::AssertSqlSafe(format!(
        "insert into catalog.title_external_ids (title_id, provider, external_id, origin) values ({t2}, 'anilist', 'bogus', 'bogus')"
    )))
    .execute(&pool)
    .await;
    assert_eq!(code(res), CHECK_VIOLATION, "неизвестное происхождение");
    let ok = sqlx::query(sqlx::AssertSqlSafe(format!(
        "insert into catalog.title_external_ids (title_id, provider, external_id, origin) values ({t2}, 'anilist', 'added', 'diary_add')"
    )))
    .execute(&pool)
    .await;
    assert!(ok.is_ok(), "diary_add допустим");
}

#[sqlx::test]
async fn morning_digest_separates_episodes_and_keeps_tests_private(pool: PgPool) {
    use anime_api::services::channel_digest::{
        DigestRequest, DigestTest, enqueue, exchange, status,
    };
    let title = new_title(&pool, 987654).await;
    sqlx::query("update catalog.titles set synced_at=now() where id=$1")
        .bind(title)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into catalog.schedule_events(title_id,provider,kind,episode,at) values
    ($1,'shikimori','air_jp',1,'2020-03-01 21:00Z'),
    ($1,'anilibria','dub_ru',1,'2020-03-02 01:00Z'),
    ($1,'shikimori','air_jp',2,'2020-03-02 05:00Z'),
    ($1,'shikimori','air_jp',3,'2020-03-02 21:00Z')",
    )
    .bind(title)
    .execute(&pool)
    .await
    .unwrap();
    let test = DigestTest {
        day: Some("2020-03-02".parse().unwrap()),
        author: Some("Рэй".into()),
    };
    enqueue(&pool, "test", test).await.unwrap();
    let req = |action: &str, id| DigestRequest {
        action: action.into(),
        channel: -123,
        id,
        message_id: 7,
        refused: false,
    };
    assert!(
        exchange(&pool, req("poll", 0))
            .await
            .unwrap()
            .task
            .is_none()
    );
    crate::common::prepare_digest(&pool).await;
    let task = exchange(&pool, req("poll", 0)).await.unwrap().task.unwrap();
    assert_eq!(task.state, "testing");
    assert_eq!(task.caption.matches("Title 987654").count(), 2);
    assert!(task.caption.contains("• Title 987654 — 1"));
    assert!(task.caption.contains("08:00 Title 987654 — 2"));
    assert!(
        !exchange(&pool, req("approve", task.id))
            .await
            .unwrap()
            .accepted
    );
    assert!(
        exchange(&pool, req("poll", 0))
            .await
            .unwrap()
            .task
            .is_none()
    );
    assert!(
        exchange(&pool, req("testing", task.id))
            .await
            .unwrap()
            .accepted
    );
    assert_eq!(
        status(&pool).await.unwrap().test_state.as_deref(),
        Some("tested")
    );
}

#[sqlx::test]
async fn morning_digest_requires_approval_and_replaces_only_its_pin(pool: PgPool) {
    use anime_api::services::channel_digest::{DigestRequest, DigestSettings, exchange_at, save};
    let title = new_title(&pool, 987654).await;
    sqlx::query("update catalog.titles set synced_at=now() where id=$1")
        .bind(title)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into catalog.schedule_events(title_id,provider,kind,episode,at) values
    ($1,'shikimori','air_jp',1,'2020-03-02 05:00Z')",
    )
    .bind(title)
    .execute(&pool)
    .await
    .unwrap();
    exec(&pool,"insert into hub.channel_digest(day,channel,state,message_id,author,caption) values('2020-03-01',-123,'published',31,'Ая','вчера')").await;
    save(&pool, "test", DigestSettings { enabled: true })
        .await
        .unwrap();
    let run = |action: &str, id, clock: &str| {
        exchange_at(
            &pool,
            DigestRequest {
                action: action.into(),
                channel: -123,
                id,
                message_id: 42,
                refused: false,
            },
            format!("2020-03-02T{clock}:00+03:00").parse().unwrap(),
        )
    };
    assert!(run("poll", 0, "08:39").await.unwrap().task.is_none());
    let refresh = |clock: &str| {
        anime_api::services::channel_digest::refresh(
            &pool,
            Some(-123),
            format!("2020-03-02T{clock}:00+03:00").parse().unwrap(),
        )
    };
    refresh("08:40").await.unwrap();
    crate::common::prepare_digest(&pool).await;
    let review = run("poll", 0, "08:40").await.unwrap().task.unwrap();
    assert_eq!(review.state, "reviewing");
    let id = review.id;
    assert!(run("reviewing", id, "08:40").await.unwrap().accepted);
    assert!(run("poll", 0, "09:00").await.unwrap().task.is_none());
    assert!(run("approve", id, "09:01").await.unwrap().accepted);
    assert!(!run("reject", id, "09:01").await.unwrap().accepted);
    for (action, message) in [("publishing", 0), ("pinning", 42), ("unpinning", 31)] {
        let task = run("poll", 0, "09:02").await.unwrap().task.unwrap();
        assert_eq!(task.state, action);
        assert_eq!(task.message_id, message);
        assert!(run("poll", 0, "09:02").await.unwrap().task.is_none());
        assert!(run(action, id, "09:02").await.unwrap().accepted);
    }
    sqlx::query("update hub.channel_digest set checked_at=now()-interval '16 minutes' where id=$1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("insert into catalog.schedule_events(title_id,provider,kind,episode,at) values ($1,'anilibria','dub_ru',1,'2020-03-02 06:00Z')").bind(title).execute(&pool).await.unwrap();
    refresh("10:15").await.unwrap();
    let edit = run("poll", 0, "10:15").await.unwrap().task.unwrap();
    assert_eq!(edit.state, "editing");
    assert_eq!(edit.message_id, 42);
    assert_ne!(edit.caption, review.caption);
    assert!(review.cover_base64.is_some());
    assert_eq!(edit.cover_base64, review.cover_base64);
}

#[sqlx::test]
async fn digest_clock_wakes_once_per_slot_and_manual_test_wakes_immediately(pool: PgPool) {
    use anime_api::{
        jobs::digest,
        services::channel_digest::{DigestTest, enqueue},
    };
    assert!(!digest::tick(&pool).await.unwrap());
    enqueue(
        &pool,
        "test",
        DigestTest {
            day: None,
            author: None,
        },
    )
    .await
    .unwrap();
    let count = "select count(*) from hub.outbox where topic='digest.ready'";
    assert_eq!(scalar_i64(&pool, count).await, 0);
    let (first, second) = tokio::join!(digest::tick(&pool), digest::tick(&pool));
    assert_ne!(first.unwrap(), second.unwrap());
    assert_eq!(scalar_i64(&pool, count).await, 0);
    exec(&pool,"update hub.channel_digest set state='preparing', started_at=now()-interval '7 minutes', revision=1").await;
    crate::common::prepare_digest(&pool).await;
    assert_eq!(scalar_i64(&pool, count).await, 1);
    assert_eq!(
        scalar_i64(&pool, "select revision from hub.channel_digest").await,
        2
    );
}
