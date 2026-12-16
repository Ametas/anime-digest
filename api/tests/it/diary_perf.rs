//! Замер производительности дневника на ~100 тыс. записей (не жёсткий тест, поэтому `#[ignore]`):
//!
//!     cargo test --features db-tests --test diary_perf -- --ignored --nocapture
//!
//! Набор: 50 тыс. тайтлов (по 3 названия, 3 жанра), 100 пользователей по 1000 записей = 100 тыс. записей и ~300 тыс. событий
//! журнала; один «тяжёлый» пользователь с 10 тыс. записей. Замеряются запросы через полный стек (роутер, авторизация, SQL).
use crate::common;

use std::time::{Duration, Instant};

use common::{TOK_DIARY, TestApp, shiki::MockShiki};
use sqlx::PgPool;

async fn seed(pool: &PgPool) {
    sqlx::query("insert into catalog.genres (shikimori_id, name_ru, name_en) select g, 'Жанр ' || g, 'Genre ' || g from generate_series(1, 20) g").execute(pool).await.unwrap();
    sqlx::query(
        "insert into catalog.titles (shikimori_id, name_orig, name_ru, kind, release_status, episodes_total, episodes_aired, duration_min,
                                     aired_on, score, synced_at, members)
         select g, 'Title ' || md5(g::text), 'Тайтл ' || substr(md5((g * 7)::text), 1, 12), 'tv', 'released', 12 + g % 24, 12 + g % 24, 20 + g % 10,
                date '2000-01-01' + (g % 9000), 5 + (g % 50) / 10.0, now(), (g * 37) % 100000
         from generate_series(1, 50000) g",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into catalog.title_names (title_id, name, kind)
         select id, name_orig, 'orig' from catalog.titles
         union all select id, name_ru, 'main' from catalog.titles
         union all select id, 'Syn ' || substr(md5(id::text), 3, 10), 'synonym' from catalog.titles",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("insert into catalog.title_genres (title_id, genre_id) select t.id, g.id from catalog.titles t join catalog.genres g on g.shikimori_id in (1 + t.id % 20, 1 + (t.id * 3) % 20, 1 + (t.id * 7) % 20)").execute(pool).await.unwrap();
    // пользователи и записи
    sqlx::query(
        "insert into hub.users (display_name) select 'u' || g from generate_series(1, 101) g",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("insert into hub.identities (user_id, provider, external_id) select id, 'telegram', (700000 + id)::text from hub.users").execute(pool).await.unwrap();
    sqlx::query("insert into hub.user_settings (user_id) select id from hub.users")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into diary.entries (user_id, title_id, status, progress, rating, started_at, finished_at)
         select u.id, t.id, (array['planned','watching','completed','on_hold','dropped'])[1 + (t.id + u.id) % 5],
                case when (t.id + u.id) % 5 = 0 then 0 else 1 + (t.id % 10) end,
                case when (t.id + u.id) % 5 = 0 then null else 1 + (t.id + u.id) % 10 end::smallint, null::timestamptz, null::timestamptz
         from (select id from hub.users order by id limit 100) u
         join lateral (select id from catalog.titles where id % 50 = u.id % 50 limit 1000) t on true
         union all
         select u.id, t.id, 'completed', 12, 8, null::timestamptz, null::timestamptz
         from (select id from hub.users order by id desc limit 1) u
         join lateral (select id from catalog.titles order by id limit 10000) t on true
         on conflict do nothing",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into diary.events (user_id, title_id, kind, payload, created_at)
         select user_id, title_id, 'added', jsonb_build_object('status', status, 'progress', progress), now() - make_interval(days => (title_id % 500)::int)
         from diary.entries
         union all
         select user_id, title_id, 'progress', jsonb_build_object('from', 0, 'to', progress), now() - make_interval(days => (title_id % 300)::int)
         from diary.entries where progress > 0",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("analyze").execute(pool).await.unwrap();
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

async fn measure(label: &str, n: usize, mut f: impl AsyncFnMut() -> u16) {
    let mut times = Vec::new();
    for _ in 0..n {
        let started = Instant::now();
        let status = f().await;
        assert_eq!(status, 200, "{label}");
        times.push(started.elapsed());
    }
    times.sort();
    let avg = times.iter().sum::<Duration>() / n as u32;
    println!(
        "{label:<46} avg {:>7.1} ms   p50 {:>7.1} ms   p95 {:>7.1} ms   max {:>7.1} ms",
        avg.as_secs_f64() * 1e3,
        percentile(&times, 0.5).as_secs_f64() * 1e3,
        percentile(&times, 0.95).as_secs_f64() * 1e3,
        times.last().unwrap().as_secs_f64() * 1e3
    );
}

#[sqlx::test]
#[ignore = "замер: запускать вручную"]
async fn measure_diary_on_a_hundred_thousand_entries(pool: PgPool) {
    let started = Instant::now();
    seed(&pool).await;
    let entries: i64 = sqlx::query_scalar("select count(*) from diary.entries")
        .fetch_one(&pool)
        .await
        .unwrap();
    let events: i64 = sqlx::query_scalar("select count(*) from diary.events")
        .fetch_one(&pool)
        .await
        .unwrap();
    let titles: i64 = sqlx::query_scalar("select count(*) from catalog.titles")
        .fetch_one(&pool)
        .await
        .unwrap();
    println!(
        "набор: {titles} тайтлов, {entries} записей, {events} событий журнала (подготовка {:.1} с)",
        started.elapsed().as_secs_f64()
    );

    let mock = MockShiki::start().await;
    // лимит запросов хаба на пользователя (120/мин) замеру не нужен
    let app = TestApp::with_vars(
        pool.clone(),
        &[
            ("SHIKIMORI_BASE_URL", mock.url.as_str()),
            ("RATE_LIMIT_USER_PER_MIN", "1000000"),
        ],
    )
    .await;
    let normal = 700_001; // обычный пользователь (~1000 записей)
    let heavy = 700_101; // тяжёлый (10 тыс. записей)
    let probe = app
        .get("/v1/me/diary/stats?period=all", TOK_DIARY, normal)
        .await;
    assert_eq!(probe.status.as_u16(), 200, "{:?}", probe.body);
    println!("--- обычный пользователь (~1000 записей)");
    measure(
        "список, недавние, 1-я страница (8)",
        30,
        async || {
            app.get("/v1/me/diary/entries?limit=8", TOK_DIARY, normal)
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure(
        "список, по названию, 1-я страница (8)",
        30,
        async || {
            app.get("/v1/me/diary/entries?sort=name&limit=8", TOK_DIARY, normal)
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure(
        "список, статус watching, 1-я страница",
        30,
        async || {
            app.get(
                "/v1/me/diary/entries?status=watching&limit=8",
                TOK_DIARY,
                normal,
            )
            .await
            .status
            .as_u16()
        },
    )
    .await;
    measure(
        "сводка (счётчики по статусам)",
        30,
        async || {
            app.get("/v1/me/diary/summary", TOK_DIARY, normal)
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure(
        "статистика, за всё время",
        30,
        async || {
            app.get("/v1/me/diary/stats?period=all", TOK_DIARY, normal)
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure("статистика, за год", 30, async || {
        app.get("/v1/me/diary/stats?period=year", TOK_DIARY, normal)
            .await
            .status
            .as_u16()
    })
    .await;
    println!("--- тяжёлый пользователь (10 тыс. записей)");
    measure(
        "список, недавние, 1-я страница (8)",
        30,
        async || {
            app.get("/v1/me/diary/entries?limit=8", TOK_DIARY, heavy)
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure(
        "список, по названию, 1-я страница (8)",
        30,
        async || {
            app.get("/v1/me/diary/entries?sort=name&limit=8", TOK_DIARY, heavy)
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure(
        "сводка (счётчики по статусам)",
        30,
        async || {
            app.get("/v1/me/diary/summary", TOK_DIARY, heavy)
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure(
        "статистика, за всё время",
        30,
        async || {
            app.get("/v1/me/diary/stats?period=all", TOK_DIARY, heavy)
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure("статистика, за год", 30, async || {
        app.get("/v1/me/diary/stats?period=year", TOK_DIARY, heavy)
            .await
            .status
            .as_u16()
    })
    .await;
    println!("--- поиск по {titles} тайтлам ({} названий)", titles * 3);
    let first_title: String =
        sqlx::query_scalar("select name_ru from catalog.titles order by id limit 1 offset 777")
            .fetch_one(&pool)
            .await
            .unwrap();
    let typo = format!("{}ъ", &first_title[..first_title.len() - 2]);
    for (label, q) in [
        ("точное название", first_title.clone()),
        ("с опечаткой", typo),
        ("префикс «тайтл a»", "тайтл a".to_string()),
        ("английское", "title 0f".to_string()),
    ] {
        let enc: String = q.bytes().map(|b| format!("%{b:02X}")).collect();
        measure(&format!("поиск: {label}"), 20, async || {
            app.get(&format!("/v1/catalog/search?q={enc}"), TOK_DIARY, normal)
                .await
                .status
                .as_u16()
        })
        .await;
    }
}
