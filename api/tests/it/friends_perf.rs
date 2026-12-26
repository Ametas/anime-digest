//! Замер производительности друзей (не жёсткий тест, поэтому `#[ignore]`):
//!
//!     cargo test --features db-tests --test friends_perf -- --ignored --nocapture
//!
//! Набор: 20 тыс. тайтлов, 2000 пользователей по 100 записей (200 тыс. записей, ~400 тыс. событий журнала), у каждого ~20 друзей
//! (~20 тыс. связей, уровень `history` в обе стороны), по ожидающей рекомендации и по два уведомления на пользователя.
//! Замеряются запросы через полный стек (роутер, авторизация, SQL) и пакет воркера уведомлений.
use crate::common;

use std::time::{Duration, Instant};

use common::{TOK_DIARY, TestApp};
use serde_json::json;
use sqlx::PgPool;

const USERS: i64 = 2000;
const FRIENDS_EACH: i64 = 10; // у каждого i — связи с i+1..i+10, то есть в среднем 20 друзей

async fn seed(pool: &PgPool) {
    sqlx::query(
        "insert into catalog.titles (shikimori_id, name_orig, name_ru, kind, release_status, episodes_total, episodes_aired, duration_min,
                                     aired_on, score, synced_at, members)
         select g, 'Title ' || md5(g::text), 'Тайтл ' || substr(md5((g * 7)::text), 1, 12), 'tv', 'released', 12 + g % 24, 12 + g % 24, 20 + g % 10,
                date '2000-01-01' + (g % 9000), 5 + (g % 50) / 10.0, now(), (g * 37) % 100000
         from generate_series(1, 20000) g",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("insert into hub.users (display_name, timezone) select 'u' || g, 'UTC' from generate_series(1, $1) g")
        .bind(USERS)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("insert into hub.identities (user_id, provider, external_id) select id, 'telegram', (800000 + id)::text from hub.users")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("insert into hub.user_settings (user_id) select id from hub.users")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("insert into hub.user_bots (user_id, bot_code, chat_id, status) select id, 'diary', 900000 + id, 'active' from hub.users")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into diary.entries (user_id, title_id, status, progress, rating)
         select u.id, t.id, (array['planned','watching','completed','on_hold','dropped'])[1 + (t.id + u.id) % 5],
                case when (t.id + u.id) % 5 = 0 then 0 else 1 + (t.id % 10) end,
                case when (t.id + u.id) % 5 = 0 then null else 1 + (t.id + u.id) % 10 end::smallint
         from hub.users u join lateral (select id from catalog.titles where id % 200 = u.id % 200 limit 100) t on true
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
    // связи: i — (i+d), d = 1..10, по кругу
    sqlx::query(
        "insert into friends.links (user_a, user_b)
         select least(i, j), greatest(i, j) from (
             select i, ((i - 1 + d) % $1) + 1 as j from generate_series(1, $1::int) i cross join generate_series(1, $2::int) d) x
         where i <> j on conflict do nothing",
    )
    .bind(USERS)
    .bind(FRIENDS_EACH)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into friends.grants (owner_id, friend_id, level)
         select user_a, user_b, 'history' from friends.links union all select user_b, user_a, 'history' from friends.links",
    )
    .execute(pool)
    .await
    .unwrap();
    // по ожидающей рекомендации (от соседа) и по два уведомления на пользователя
    sqlx::query(
        "insert into friends.shares (sender_id, recipient_id, title_id, state, expires_at)
         select ((i) % $1) + 1, i, 1 + (i * 13) % 20000, 'pending', now() + interval '30 days' from generate_series(1, $1::int) i",
    )
    .bind(USERS)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("insert into friends.notices (user_id, kind, ref_id) select recipient_id, 'share_received', id from friends.shares")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("insert into friends.notices (user_id, kind, ref_id) select user_a, 'invite_accepted', id from friends.links limit 2000")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("analyze").execute(pool).await.unwrap();
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

async fn measure(label: &str, n: usize, mut f: impl AsyncFnMut(usize) -> u16) {
    let mut times = Vec::new();
    for i in 0..n {
        let started = Instant::now();
        let status = f(i).await;
        assert!(status == 200 || status == 201, "{label}: {status}");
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
async fn measure_friends_on_twenty_thousand_links(pool: PgPool) {
    let started = Instant::now();
    seed(&pool).await;
    let count = |t: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!("select count(*) from {t}")))
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    println!(
        "набор: {} пользователей, {} записей, {} событий журнала, {} связей, {} уровней, {} рекомендаций, {} уведомлений (подготовка {:.1} с)",
        count("hub.users").await,
        count("diary.entries").await,
        count("diary.events").await,
        count("friends.links").await,
        count("friends.grants").await,
        count("friends.shares").await,
        count("friends.notices").await,
        started.elapsed().as_secs_f64()
    );
    let app = TestApp::with_vars(pool.clone(), &[("RATE_LIMIT_USER_PER_MIN", "1000000")]).await;
    let tg = |i: i64| 800_000 + i;
    // у пользователя 1000 связи с 1001..1010 и 990..999: link_id друга 1001 найдём запросом
    let link: i64 =
        sqlx::query_scalar("select id from friends.links where user_a = 1000 and user_b = 1001")
            .fetch_one(&pool)
            .await
            .unwrap();
    println!("--- пользователь с ~20 друзьями");
    measure("список друзей", 30, async |_| {
        app.get("/v1/me/friends", TOK_DIARY, tg(1000))
            .await
            .status
            .as_u16()
    })
    .await;
    for path in ["now", "feed", "feed?limit=30"] {
        measure(
            &format!("экран друзей, {path}"),
            30,
            async |_| {
                app.get(&format!("/v1/me/friends/{path}"), TOK_DIARY, tg(1000))
                    .await
                    .status
                    .as_u16()
            },
        )
        .await;
    }
    measure(
        "дневник друга, 1-я страница (10), уровень history",
        30,
        async |_| {
            app.get(&format!("/v1/me/friends/{link}/diary"), TOK_DIARY, tg(1000))
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure(
        "дневник друга, статус watching",
        30,
        async |_| {
            app.get(
                &format!("/v1/me/friends/{link}/diary?status=watching"),
                TOK_DIARY,
                tg(1000),
            )
            .await
            .status
            .as_u16()
        },
    )
    .await;
    measure(
        "лента друга, 1-я страница (10)",
        30,
        async |_| {
            app.get(
                &format!("/v1/me/friends/{link}/history"),
                TOK_DIARY,
                tg(1000),
            )
            .await
            .status
            .as_u16()
        },
    )
    .await;
    measure(
        "входящие рекомендации",
        30,
        async |_| {
            app.get("/v1/me/friends/shares", TOK_DIARY, tg(1000))
                .await
                .status
                .as_u16()
        },
    )
    .await;
    measure(
        "смена уровня видимости",
        30,
        async |i| {
            let level = ["none", "list", "ratings", "history"][i % 4];
            app.call(
                axum::http::Method::PUT,
                &format!("/v1/me/friends/{link}/prefs"),
                Some(TOK_DIARY),
                Some(tg(1000)),
                Some(json!({"level": level})),
            )
            .await
            .status
            .as_u16()
        },
    )
    .await;
    measure("создать приглашение", 5, async |_| {
        app.post(
            "/v1/me/friends/invites",
            TOK_DIARY,
            tg(1000),
            json!({"max_uses": 10}),
        )
        .await
        .status
        .as_u16()
    })
    .await;
    // принятие приглашения: новый пользователь без связей принимает код пригласившего (создание связи, слоты, уведомление)
    let mut codes = Vec::new();
    for i in 0..20 {
        let r = app
            .post("/v1/me/friends/invites", TOK_DIARY, tg(1 + i), json!({}))
            .await;
        codes.push(r.body["code"].as_str().unwrap().to_string());
    }
    measure(
        "принять приглашение (связь, слоты, уведомление)",
        20,
        async |i| {
            app.post(
                "/v1/me/friends/invites/accept",
                TOK_DIARY,
                tg(1500 + i as i64),
                json!({"code": codes[i]}),
            )
            .await
            .status
            .as_u16()
        },
    )
    .await;
    println!("--- воркер уведомлений");
    for _ in 0..3 {
        let t = Instant::now();
        let n = anime_api::jobs::friends::run(&pool, 100).await.unwrap();
        println!(
            "пакет 100 уведомлений: обработано {n} за {:.1} мс",
            t.elapsed().as_secs_f64() * 1e3
        );
    }
    let pending: i64 =
        sqlx::query_scalar("select count(*) from friends.notices where state = 'pending'")
            .fetch_one(&pool)
            .await
            .unwrap();
    println!("осталось ожидающих: {pending}");
}
