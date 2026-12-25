//! M1: каталог. Поиск (опечатки, ё/е, регистр, пагинация, индекс), 18+ и скрытые, карточка, запасной поиск в Shikimori,
//! лимитер и синхронизация воркера. Shikimori замокан локальным HTTP-сервером, реальной сети нет.
use crate::common;

use std::time::{Duration, Instant};

use anime_api::{
    jobs::catalog::{self as sync_jobs, CatalogConfig},
    services::{
        catalog::SEARCH_SQL,
        providers::{Busy, Class, ProviderLimiter, Rates},
    },
};
use axum::http::StatusCode;
use common::{
    TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki},
};
use serde_json::Value;
use sqlx::PgPool;

const USER: i64 = 7001;

async fn search(app: &TestApp, q: &str) -> Value {
    let r = app
        .get(
            &format!("/v1/catalog/search?q={}", urlencode(q)),
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{q}: {:?}", r.body);
    r.body
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Заготовки тайтлов без деталей кладутся напрямую, как их оставляла прежняя синхронизация; соответствие id создаёт миграция
/// 0010 для таких строк на живой базе, а в тестах — этот помощник.
async fn map_legacy(pool: &PgPool) {
    sqlx::query(
        "insert into catalog.title_external_ids (title_id, provider, media_type, external_id, origin)
         select id, 'shikimori', media_type, shikimori_id::text, 'legacy' from catalog.titles where shikimori_id is not null
         on conflict do nothing",
    )
    .execute(pool)
    .await
    .unwrap();
}

fn names(body: &Value) -> Vec<String> {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap().to_string())
        .collect()
}

// ---------- поиск ----------

#[sqlx::test]
async fn search_tolerates_typos_case_yo_and_synonyms(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    app.seed(
        &Fixture::new(16498, "Shingeki no Kyojin", "Атака титанов", "released")
            .synonym("Attack on Titan"),
    )
    .await;
    app.seed(&Fixture::new(
        2,
        "Ezhik v tumane",
        "Ёжик в тумане",
        "released",
    ))
    .await;
    app.seed(&Fixture::new(3, "Death Note", "Тетрадь смерти", "released"))
        .await;

    for q in [
        "атака титанов",
        "Атака Титанов",
        "АТАКА ТИТАНОВ",
        "атака титонов",
        "аттака титанов",
        "attack on titan",
        "Shingeki",
    ] {
        let r = search(&app, q).await;
        assert_eq!(
            names(&r).first().map(String::as_str),
            Some("Атака титанов"),
            "запрос {q:?}: {r}"
        );
    }
    // ё и е взаимозаменяемы в обе стороны
    for q in ["ежик в тумане", "Ёжик в тумане", "ёжик", "ежик"] {
        assert_eq!(
            names(&search(&app, q).await).first().map(String::as_str),
            Some("Ёжик в тумане"),
            "{q}"
        );
    }
    // лишнего не находит
    assert!(names(&search(&app, "zzzzqqqq").await).is_empty());
}

#[sqlx::test]
async fn search_ranks_by_similarity_then_popularity(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    // одинаковая похожесть, разная популярность
    app.seed(&Fixture::new(1, "Naruto A", "Наруто Алфа", "released").members(10))
        .await;
    app.seed(&Fixture::new(2, "Naruto B", "Наруто Бета", "released").members(900_000))
        .await;
    // точное название важнее популярности
    app.seed(&Fixture::new(3, "Naruto", "Наруто", "released").members(5))
        .await;
    let r = names(&search(&app, "наруто").await);
    assert_eq!(r[0], "Наруто", "{r:?}");
    assert!(
        r.iter().position(|n| n == "Наруто Бета") < r.iter().position(|n| n == "Наруто Алфа"),
        "популярный выше при равной похожести: {r:?}"
    );
}

#[sqlx::test]
async fn search_paginates_with_offset_and_has_more(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    for i in 0..19 {
        app.seed(&Fixture::new(
            100 + i,
            &format!("Bleach {i:02}"),
            &format!("Блич {i:02}"),
            "released",
        ))
        .await;
    }
    let mut seen = Vec::new();
    let mut offset = 0;
    loop {
        let r = app
            .get(
                &format!(
                    "/v1/catalog/search?q={}&limit=8&offset={offset}",
                    urlencode("блич")
                ),
                TOK_DIARY,
                USER,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        seen.extend(names(&r.body));
        match r.body["next_offset"].as_i64() {
            Some(next) => {
                assert!(r.body["has_more"].as_bool().unwrap());
                offset = next;
            }
            None => {
                assert!(!r.body["has_more"].as_bool().unwrap());
                break;
            }
        }
    }
    assert_eq!(seen.len(), 19, "{seen:?}");
    let mut dedup = seen.clone();
    dedup.sort();
    dedup.dedup();
    assert_eq!(dedup.len(), 19, "страницы не пересекаются");
}

#[sqlx::test]
async fn search_validates_input(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    for path in [
        "/v1/catalog/search?q=a",
        "/v1/catalog/search?q=%20%20",
        "/v1/catalog/search",
        "/v1/catalog/search?q=abc&limit=0",
        "/v1/catalog/search?q=abc&limit=21",
        "/v1/catalog/search?q=abc&offset=-1",
        "/v1/catalog/search?q=abc&offset=5000",
    ] {
        let r = app.get(path, TOK_DIARY, USER).await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::BAD_REQUEST, "invalid_payload"),
            "{path}"
        );
    }
    let long = "я".repeat(101);
    let r = app
        .get(
            &format!("/v1/catalog/search?q={}", urlencode(&long)),
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

/// Реалистичный объём: 40 тыс. тайтлов и ~120 тыс. названий. План запроса обязан идти по триграммному индексу.
#[sqlx::test]
async fn search_uses_the_trigram_index_on_a_realistic_catalog(pool: PgPool) {
    sqlx::query(
        "insert into catalog.titles (shikimori_id, name_orig, name_ru, release_status, synced_at, members)
         select g, 'Title ' || md5(g::text), 'Тайтл ' || substr(md5((g * 7)::text), 1, 12), 'released', now(), (g % 5000)::int
         from generate_series(1, 40000) g",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into catalog.title_names (title_id, name, kind)
         select id, name_orig, 'orig' from catalog.titles
         union all select id, name_ru, 'main' from catalog.titles
         union all select id, 'Syn ' || substr(md5(id::text), 3, 10), 'synonym' from catalog.titles",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("insert into catalog.titles (shikimori_id, name_orig, name_ru, release_status, synced_at) values (999999, 'Shingeki no Kyojin', 'Атака титанов', 'released', now())")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("insert into catalog.title_names (title_id, name, kind) select id, name_ru, 'main' from catalog.titles where shikimori_id = 999999")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("analyze catalog.titles")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("analyze catalog.title_names")
        .execute(&pool)
        .await
        .unwrap();

    // план: тот же запрос и те же настройки транзакции, что у поиска
    let plan: String = {
        let mut tx = pool.begin().await.unwrap();
        anime_api::services::catalog::apply_search_settings(
            &mut tx,
            "атака титонов".chars().count(),
        )
        .await
        .unwrap();
        let sql = format!("explain (format text) {SEARCH_SQL}");
        let rows: Vec<(String,)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind("атака титонов")
            .bind(1_i64)
            .bind(9_i64)
            .bind(0_i64)
            .bind("anime")
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        rows.into_iter().map(|r| r.0).collect::<Vec<_>>().join("\n")
    };
    assert!(
        plan.contains("title_names_name_norm_trgm_idx"),
        "индекс не используется:\n{plan}"
    );
    assert!(
        !plan.contains("Seq Scan on title_names"),
        "последовательный скан названий:\n{plan}"
    );

    // и сам запрос быстрый, и находит с опечаткой
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let started = Instant::now();
    let r = search(&app, "атака титонов").await;
    assert_eq!(
        names(&r).first().map(String::as_str),
        Some("Атака титанов"),
        "{r}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "поиск занял {:?}",
        started.elapsed()
    );
}

// ---------- 18+ и скрытые ----------

#[sqlx::test]
async fn adult_hidden_and_unverified_titles_are_never_visible(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let ok = app
        .seed(&Fixture::new(1, "Clannad", "Кланнад", "released"))
        .await;
    let rx = app
        .seed(&Fixture::new(2, "Clannad Rx", "Кланнад рх", "released").rating("rx"))
        .await;
    let hentai = app
        .seed(
            &Fixture::new(3, "Clannad Genre", "Кланнад жанр", "released").genre(
                12,
                "Hentai",
                "Хентай",
            ),
        )
        .await;
    let yaoi = app
        .seed(&Fixture::new(4, "Clannad Y", "Кланнад яой", "released").genre(33, "Yaoi", "Яой"))
        .await;
    let hidden = app
        .seed(&Fixture::new(
            5,
            "Clannad Hidden",
            "Кланнад скрытый",
            "released",
        ))
        .await;
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(hidden)
        .execute(&pool)
        .await
        .unwrap();
    // непроверенный (только список, без деталей)
    let unverified: i64 = sqlx::query_scalar(
        "insert into catalog.titles (shikimori_id, name_orig, name_ru, release_status) values (6, 'Clannad Raw', 'Кланнад сырой', 'released') returning id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("insert into catalog.title_names (title_id, name, kind) values ($1, 'Кланнад сырой', 'main')").bind(unverified).execute(&pool).await.unwrap();

    let found = names(&search(&app, "кланнад").await);
    assert_eq!(
        found,
        ["Кланнад"],
        "в поиске только видимый тайтл: {found:?}"
    );
    let flagged: Vec<(i64, bool)> =
        sqlx::query_as("select id, is_adult from catalog.titles where id = any($1) order by id")
            .bind(vec![rx, hentai, yaoi])
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(flagged.iter().all(|(_, adult)| *adult), "{flagged:?}");

    assert_eq!(
        app.get(&format!("/v1/catalog/titles/{ok}"), TOK_DIARY, USER)
            .await
            .status,
        StatusCode::OK
    );
    for id in [rx, hentai, yaoi, hidden, unverified, 999_999] {
        let r = app
            .get(&format!("/v1/catalog/titles/{id}"), TOK_DIARY, USER)
            .await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::NOT_FOUND, "not_found"),
            "карточка {id} не должна отдаваться"
        );
    }
}

#[sqlx::test]
async fn r_plus_is_visible_by_default_and_hidden_by_flag(pool: PgPool) {
    let mock = MockShiki::start().await;
    let f = Fixture::new(1, "Elfen", "Эльфийская песнь", "released").rating("r_plus");
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    app.seed(&f).await;
    assert_eq!(
        names(&search(&app, "эльфийская песнь").await),
        ["Эльфийская песнь"]
    );

    let strict = TestApp::with_vars(
        pool.clone(),
        &[
            ("SHIKIMORI_BASE_URL", mock.url.as_str()),
            ("CATALOG_HIDE_R_PLUS", "true"),
        ],
    )
    .await;
    strict.seed(&f).await; // пересохранение с флагом
    assert!(names(&search(&strict, "эльфийская песнь").await).is_empty());
}

// ---------- карточка ----------

#[sqlx::test]
async fn the_title_card_lists_the_next_episode_exactly_and_the_rest_by_week(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let id = app
        .seed(&Fixture::new(9, "Ongoing", "Идущий", "ongoing").episodes(12, 9))
        .await;
    sqlx::query("update catalog.titles set next_episode_at = timestamptz '2026-12-13 14:30:00+00' where id = $1")
        .bind(id)
        .execute(&app.pool)
        .await
        .unwrap();
    let r = app
        .get(&format!("/v1/catalog/titles/{id}"), TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let list = r.body["title"]["upcoming"].as_array().unwrap();
    let shape: Vec<(i64, bool)> = list
        .iter()
        .map(|e| {
            (
                e["episode"].as_i64().unwrap(),
                e["estimated"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(shape, [(10, false), (11, true), (12, true)], "{list:?}");
    assert_eq!(list[1]["at"], "2026-12-20T14:30:00Z");
}

#[sqlx::test]
async fn card_returns_the_title_and_the_users_entry_in_one_response(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let id = app
        .seed(
            &Fixture::new(7, "Steins;Gate", "Врата Штейна", "released")
                .episodes(24, 24)
                .genre(10, "Sci-Fi", "Фантастика"),
        )
        .await;
    let user_id = app.user_id(USER).await;

    let r = app
        .get(&format!("/v1/catalog/titles/{id}"), TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(r.body["entry"].is_null(), "тайтла нет в дневнике");
    let t = &r.body["title"];
    assert_eq!(t["name"], "Врата Штейна");
    assert_eq!(t["name_orig"], "Steins;Gate");
    assert_eq!(t["episodes_total"], 24);
    assert_eq!(t["year"], 2020);
    assert_eq!(t["duration_min"], 24);
    assert_eq!(t["description"], "Описание тайтла", "BB-коды вычищены");
    assert!(t["poster_url"].as_str().unwrap().starts_with(&mock.url));
    assert_eq!(t["genres"], serde_json::json!(["Фантастика", "Экшен"]));

    sqlx::query("insert into diary.entries (user_id, title_id, status, progress, rating, note) values ($1, $2, 'watching', 5, 9, 'отлично')")
        .bind(user_id)
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let r = app
        .get(&format!("/v1/catalog/titles/{id}"), TOK_DIARY, USER)
        .await;
    assert_eq!(r.body["entry"]["status"], "watching");
    assert_eq!(r.body["entry"]["progress"], 5);
    assert_eq!(r.body["entry"]["rating"], 9);
    // чужая запись не видна другому пользователю
    let other = app
        .get(&format!("/v1/catalog/titles/{id}"), TOK_DIARY, USER + 1)
        .await;
    assert!(other.body["entry"].is_null());
    // а в поиске у владельца записи виден её статус
    assert_eq!(
        search(&app, "врата штейна").await["items"][0]["in_diary"],
        "watching"
    );
}

// ---------- запасной поиск в Shikimori ----------

#[sqlx::test]
async fn remote_fallback_saves_verified_titles_once_and_sends_the_user_agent(pool: PgPool) {
    let mock = MockShiki::start().await;
    mock.add(Fixture::new(500, "Mushishi", "Мастер муси", "released"));
    mock.add(Fixture::new(501, "Mushishi Hentai", "Мастер муси хентай", "released").rating("rx"));
    let app = TestApp::with_shiki(pool.clone(), &mock).await;

    let r = search(&app, "мастер муси").await;
    assert_eq!(names(&r), ["Мастер муси"], "{r}");
    assert!(r["from_shikimori"].as_bool().unwrap());
    assert_eq!(
        mock.count("/api/graphql"),
        1,
        "один запрос GraphQL вместо списка и деталей по одному"
    );
    for req in mock.requests() {
        let ua = req.user_agent.expect("User-Agent обязателен");
        assert!(ua.starts_with("anime-hub-diary/"), "{ua}");
    }
    // повторный такой же запрос в сеть не ходит
    mock.clear_requests();
    let r = search(&app, "мастер муси").await;
    assert_eq!(names(&r), ["Мастер муси"]);
    assert_eq!(mock.requests().len(), 0, "запрос уже спрашивали");
}

/// Сценарий из жизни: сайт Shikimori находит по «Поднятие уровня в одиночку» пять тайтлов, а у нас в каталоге был только один.
/// Запасной поиск обязан добрать остальные одним запросом, даже если локальных результатов уже несколько.
#[sqlx::test]
async fn remote_fallback_completes_a_franchise_when_the_local_catalog_knows_only_part_of_it(
    pool: PgPool,
) {
    let mock = MockShiki::start().await;
    for (id, ru, orig, kind, status) in [
        (
            52299,
            "Поднятие уровня в одиночку",
            "Ore dake Level Up na Ken",
            "tv",
            "released",
        ),
        (
            59841,
            "Поднятие уровня в одиночку: Повторное пробуждение",
            "Ore dake Level Up na Ken: ReAwakening",
            "movie",
            "released",
        ),
        (
            64546,
            "Поднятие уровня в одиночку: За гранью системы",
            "Ore dake Level Up na Ken: Beyond the System",
            "movie",
            "anons",
        ),
        (
            58567,
            "Поднятие уровня в одиночку 2: Восстаньте из тени",
            "Ore dake Level Up na Ken Season 2: Arise from the Shadow",
            "tv",
            "released",
        ),
        (
            58224,
            "Поднятие уровня в одиночку: Как стать сильнее",
            "Ore dake Level Up na Ken: How to Get Stronger",
            "tv_special",
            "released",
        ),
    ] {
        let mut f = Fixture::new(id, orig, ru, status).synonym("Solo Leveling");
        f.kind = kind.into();
        mock.add(f);
    }
    let app = TestApp::with_shiki(pool, &mock).await;
    // локально известен только первый сезон (так и было у пользователя)
    app.seed(
        &Fixture::new(
            52299,
            "Ore dake Level Up na Ken",
            "Поднятие уровня в одиночку",
            "released",
        )
        .synonym("Solo Leveling"),
    )
    .await;
    let before = names(&search(&app, "поднятие уровня в одиночку").await);
    assert_eq!(
        before.len(),
        5,
        "после запасного поиска найдены все пять: {before:?}"
    );
    assert!(
        before.iter().any(|n| n.contains("За гранью системы"))
            && before.iter().any(|n| n.contains("Восстаньте из тени"))
    );

    // английское название находит ту же франшизу
    let en = names(&search(&app, "solo leveling").await);
    assert_eq!(en.len(), 5, "{en:?}");
    assert_eq!(
        mock.count("/api/graphql"),
        2,
        "по одному запросу на каждую строку поиска"
    );
}

/// Неудачная попытка не должна «запирать» запрос на долгий срок: пользователь повторит поиск и получит новую попытку.
#[sqlx::test]
async fn a_failed_remote_search_is_retried_soon_and_a_good_one_is_remembered_for_long(
    pool: PgPool,
) {
    let mock = MockShiki::start().await;
    mock.add(Fixture::new(
        700,
        "Bleach TYBW",
        "Блич: Тысячелетняя кровавая война",
        "released",
    ));
    let app = TestApp::with_shiki(pool, &mock).await;
    let pattern = format!("{}catalog:remote:*", app.config.rate.prefix);
    let ttl = |app: &TestApp, pattern: String| {
        let mut conn = app.redis.clone();
        async move {
            let keys: Vec<String> = redis::cmd("KEYS")
                .arg(&pattern)
                .query_async(&mut conn)
                .await
                .unwrap();
            assert_eq!(keys.len(), 1, "{keys:?}");
            redis::cmd("TTL")
                .arg(&keys[0])
                .query_async::<i64>(&mut conn)
                .await
                .unwrap()
        }
    };

    mock.fail_next(3, 500, None); // все три короткие попытки неудачны
    assert!(names(&search(&app, "тысячелетняя кровавая").await).is_empty());
    let short = ttl(&app, pattern.clone()).await;
    assert!(
        short > 0 && short <= 30,
        "после неудачи запрос заперт максимум на 30 секунд: {short}"
    );

    // снимаем короткую блокировку (имитация «прошло 30 секунд») и повторяем: теперь получилось
    let mut conn = app.redis.clone();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(&pattern)
        .query_async(&mut conn)
        .await
        .unwrap();
    let _: () = redis::cmd("DEL")
        .arg(&keys[0])
        .query_async(&mut conn)
        .await
        .unwrap();
    assert_eq!(
        names(&search(&app, "тысячелетняя кровавая").await),
        ["Блич: Тысячелетняя кровавая война"]
    );
    let long = ttl(&app, pattern).await;
    assert!(
        long > 600,
        "после удачи тот же запрос не повторяем долго: {long}"
    );
}

#[sqlx::test]
async fn remote_fallback_hides_adult_titles_by_genre_not_by_the_sources_mark(pool: PgPool) {
    let mock = MockShiki::start().await;
    mock.add(Fixture::new(600, "Zeta Show", "Зета шоу", "released"));
    mock.add(Fixture::new(601, "Zeta Show Rx", "Зета шоу рх", "released").rating("rx"));
    mock.add(
        Fixture::new(602, "Zeta Show Genre", "Зета шоу жанр", "released").genre(34, "Yuri", "Юри"),
    );
    let app = TestApp::with_shiki(pool.clone(), &mock).await;

    // отметка источника стоит, но жанры обычные, как у «Тетради смерти»: показываем
    mock.add(Fixture::new(603, "Zeta Show Note", "Зета шоу тетрадь", "released").marked());

    let r = search(&app, "зета шоу").await;
    let mut shown = names(&r);
    shown.sort();
    assert_eq!(shown, ["Зета шоу", "Зета шоу тетрадь"], "{r}");
    let saved = "select count(*) from catalog.titles where shikimori_id in (601, 602)";
    assert_eq!(app.count(saved).await, 0, "взрослое из поиска не сохраняем");
}

#[sqlx::test]
async fn shikimori_outage_does_not_break_local_search(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    app.seed(&Fixture::new(1, "Cowboy Bebop", "Ковбой Бибоп", "released"))
        .await;

    // 500
    mock.fail_next(5, 500, None);
    let r = search(&app, "ковбой бибап").await;
    assert_eq!(names(&r), ["Ковбой Бибоп"]);
    assert!(!r["from_shikimori"].as_bool().unwrap());

    // 429 с Retry-After: карантин, дальше в сеть не ходим
    mock.fail_next(5, 429, Some(30));
    let r = search(&app, "ковбой бибапп").await;
    assert_eq!(names(&r), ["Ковбой Бибоп"]);
    mock.clear_requests();
    let r = search(&app, "ковбой бибаппп").await;
    assert_eq!(names(&r), ["Ковбой Бибоп"]);
    assert_eq!(
        mock.requests().len(),
        0,
        "во время карантина запросов к Shikimori нет"
    );

    // медленный Shikimori: ответ не дольше жёсткого потолка
    let app2 = TestApp::with_shiki(app.pool.clone(), &mock).await;
    mock.set_delay(Some(Duration::from_secs(30)));
    let started = Instant::now();
    let r = search(&app2, "ковбой бибопп").await;
    assert_eq!(names(&r), ["Ковбой Бибоп"]);
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "поиск ждал Shikimori {:?}",
        started.elapsed()
    );
}

// ---------- лимитер ----------

async fn limiter(rates: Rates, prefix: &str) -> ProviderLimiter {
    let url = std::env::var("TEST_REDIS_URL").unwrap();
    let client = redis::Client::open(url).unwrap();
    let conn = redis::aio::ConnectionManager::new(client).await.unwrap();
    ProviderLimiter::new("shikimori", conn, prefix.to_string(), rates)
}

#[tokio::test]
async fn limiter_enforces_the_per_minute_cap_and_reserves_room_for_the_api() {
    let l = limiter(
        Rates {
            per_sec: 100,
            rpm_worker: 5,
            rpm_api: 8,
        },
        &format!("t{}:", uuid::Uuid::new_v4().simple()),
    )
    .await;
    for _ in 0..5 {
        l.acquire(Class::Worker, Duration::ZERO)
            .await
            .expect("в пределах порога воркера");
    }
    let busy = l
        .acquire(Class::Worker, Duration::from_millis(50))
        .await
        .unwrap_err();
    assert!(
        busy.retry_after > Duration::from_secs(30),
        "ждать почти минуту: {busy:?}"
    );
    // у интерактивного поиска есть запас сверх порога воркера
    for _ in 0..3 {
        l.acquire(Class::Api, Duration::ZERO)
            .await
            .expect("запас для пользователя");
    }
    assert!(matches!(
        l.acquire(Class::Api, Duration::ZERO).await,
        Err(Busy { .. })
    ));
}

#[tokio::test]
async fn limiter_enforces_the_per_second_cap_and_waits_instead_of_failing() {
    let l = limiter(
        Rates {
            per_sec: 3,
            rpm_worker: 90,
            rpm_api: 90,
        },
        &format!("t{}:", uuid::Uuid::new_v4().simple()),
    )
    .await;
    for _ in 0..3 {
        l.acquire(Class::Worker, Duration::ZERO).await.unwrap();
    }
    let busy = l.acquire(Class::Worker, Duration::ZERO).await.unwrap_err();
    assert!(busy.retry_after <= Duration::from_millis(1100), "{busy:?}");
    let started = Instant::now();
    l.acquire(Class::Worker, Duration::from_secs(3))
        .await
        .expect("дождались следующей секунды");
    assert!(
        started.elapsed() >= Duration::from_millis(600),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn limiter_quarantine_after_429_is_shared_between_instances() {
    let prefix = format!("t{}:", uuid::Uuid::new_v4().simple());
    let rates = Rates {
        per_sec: 100,
        rpm_worker: 90,
        rpm_api: 90,
    };
    let a = limiter(rates, &prefix).await;
    let b = limiter(rates, &prefix).await;
    a.penalize(Duration::from_secs(2)).await;
    let busy = b.acquire(Class::Api, Duration::ZERO).await.unwrap_err();
    assert!(
        busy.retry_after > Duration::from_millis(500) && busy.retry_after <= Duration::from_secs(2),
        "{busy:?}"
    );
    tokio::time::sleep(Duration::from_millis(2100)).await;
    b.acquire(Class::Api, Duration::ZERO)
        .await
        .expect("карантин закончился");
}

// ---------- синхронизация (воркер) ----------

fn cfg() -> CatalogConfig {
    CatalogConfig::default()
}

#[sqlx::test]
async fn ongoing_sync_is_idempotent_and_updates_the_next_episode(pool: PgPool) {
    let mock = MockShiki::start().await;
    mock.add(
        Fixture::new(1, "Frieren", "Фрирен", "ongoing")
            .episodes(28, 10)
            .members(900)
            .next_episode("2026-12-05T20:00:00.000+03:00"),
    );
    mock.add(
        Fixture::new(2, "One Piece", "Ван-Пис", "ongoing")
            .episodes(0, 1180)
            .members(800),
    );
    mock.add(
        Fixture::new(3, "Future Show", "Будущее шоу", "anons")
            .episodes(12, 0)
            .members(50),
    );
    mock.add(Fixture::new(4, "Old Show", "Старое шоу", "released"));
    mock.add(
        Fixture::new(5, "Hent", "Хент", "ongoing")
            .rating("rx")
            .members(10),
    );
    // отметка `isCensored` без взрослых жанров тайтл из каталога не убирает
    mock.update(3, |f| f.marked = true);
    let app = TestApp::with_shiki(pool.clone(), &mock).await;

    let n = sync_jobs::sync_ongoing(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(n, 3, "сохранено {n}");
    assert_eq!(
        mock.count("/api/graphql"),
        1,
        "онгоинги и анонсы одним списком: один запрос на 50 тайтлов, без запросов деталей"
    );
    // released не трогаем, 18+ отсеян по жанрам и рейтингу, остальное сохранено сразу с деталями
    type Row = (i64, Option<i32>, i32, bool, bool, Option<String>);
    let rows: Vec<Row> = sqlx::query_as("select shikimori_id, episodes_total, episodes_aired, is_adult, synced_at is not null, release_status from catalog.titles order by shikimori_id")
        .fetch_all(&pool)
        .await
        .unwrap();
    let ids: Vec<i64> = rows.iter().map(|r| r.0).collect();
    assert_eq!(ids, [1, 2, 3], "{rows:?}");
    assert!(
        rows.iter().all(|r| r.4),
        "детали загружены, тайтлы проверены"
    );
    assert_eq!(rows[1].1, None, "0 серий у Ван-Пис = неизвестно");
    assert_eq!(rows[1].2, 1180);
    let next: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("select next_episode_at from catalog.titles where shikimori_id = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(next.unwrap().to_rfc3339(), "2026-12-05T17:00:00+00:00");

    // повторный прогон ничего не дублирует
    let counts = |app: &TestApp| {
        let pool = app.pool.clone();
        async move {
            let t: i64 = sqlx::query_scalar("select count(*) from catalog.titles")
                .fetch_one(&pool)
                .await
                .unwrap();
            let n: i64 = sqlx::query_scalar("select count(*) from catalog.title_names")
                .fetch_one(&pool)
                .await
                .unwrap();
            let g: i64 = sqlx::query_scalar("select count(*) from catalog.title_genres")
                .fetch_one(&pool)
                .await
                .unwrap();
            (t, n, g)
        }
    };
    let before = counts(&app).await;
    sync_jobs::sync_ongoing(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(counts(&app).await, before);

    // вышла серия: число вышедших и время следующей обновляются тем же проходом
    mock.update(1, |f| {
        f.episodes_aired = 11;
        f.next_episode_at = Some("2026-12-12T20:00:00.000+03:00".into());
    });
    mock.clear_requests();
    sync_jobs::sync_ongoing(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    let (aired, next): (i32, Option<chrono::DateTime<chrono::Utc>>) = sqlx::query_as(
        "select episodes_aired, next_episode_at from catalog.titles where shikimori_id = 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(aired, 11);
    assert_eq!(next.unwrap().to_rfc3339(), "2026-12-12T17:00:00+00:00");
    assert_eq!(mock.count("/api/graphql"), 1);
}

#[sqlx::test]
async fn a_lagging_aired_counter_never_leaves_two_upcoming_events_for_one_air_slot(pool: PgPool) {
    let mock = MockShiki::start().await;
    // дата следующей серии уже сдвинулась, а число вышедших у источника ещё прежнее (8): серия посчитается как 9
    mock.add(
        Fixture::new(1, "Frieren", "Фрирен", "ongoing")
            .episodes(12, 8)
            .members(900)
            .next_episode("2099-12-13T20:00:00.000+03:00"),
    );
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let episodes = |pool: PgPool| async move {
        sqlx::query_scalar::<_, f64>(
            "select episode::float8 from catalog.schedule_events where kind = 'air_jp' and at > now() order by episode",
        )
        .fetch_all(&pool)
        .await
        .unwrap()
    };
    sync_jobs::sync_ongoing(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(episodes(pool.clone()).await, [9.0]);

    // счётчик догнал: та же дата теперь у серии 10, а ошибочная «9» из расписания уходит
    mock.update(1, |f| f.episodes_aired = 9);
    sync_jobs::sync_ongoing(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(episodes(pool).await, [10.0]);
}

#[sqlx::test]
async fn sync_marks_adult_titles_by_rating_and_genre_and_keeps_them_invisible(pool: PgPool) {
    let mock = MockShiki::start().await;
    // из списков взрослое отсеивается сразу, поэтому кладём через список ожидающих
    mock.add(Fixture::new(10, "Ok Show", "Нормальное шоу", "ongoing").members(5));
    mock.add(
        Fixture::new(11, "Sneaky", "Хитрое", "ongoing")
            .rating("rx")
            .genre(539, "Erotica", "Эротика")
            .members(4),
    );
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    sqlx::query("insert into catalog.titles (shikimori_id, name_orig, name_ru, release_status) values (11, 'Sneaky', 'Хитрое', 'ongoing')")
        .execute(&pool)
        .await
        .unwrap();
    map_legacy(&pool).await;
    let done = sync_jobs::sync_pending_details(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(done, 1);
    let (adult, synced): (bool, bool) = sqlx::query_as(
        "select is_adult, synced_at is not null from catalog.titles where shikimori_id = 11",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(adult && synced, "проверен и помечен 18+");
    assert!(names(&search(&app, "хитрое").await).is_empty());
}

#[sqlx::test]
async fn sync_respects_the_rate_limit(pool: PgPool) {
    let mock = MockShiki::start().await;
    for i in 1..=8 {
        mock.add(
            Fixture::new(i, &format!("Show {i}"), &format!("Шоу {i}"), "ongoing").members(100 - i),
        );
    }
    let app = TestApp::with_vars(
        pool,
        &[
            ("SHIKIMORI_BASE_URL", mock.url.as_str()),
            ("SHIKIMORI_RPS", "2"),
            ("SHIKIMORI_RPM_WORKER", "90"),
            ("SHIKIMORI_RPM_API", "90"),
        ],
    )
    .await;
    // каждый вызов — один запрос; идут подряд, лимитер растягивает их во времени. Каталог из нескольких тайтлов — это целый круг за один раз,
    // а нам нужны шесть запросов подряд, поэтому пауза после круга выключена
    let cfg = CatalogConfig {
        popular_refresh_secs: 0.0,
        ..cfg()
    };
    for _ in 0..6 {
        sync_jobs::sync_popular_page(&app.pool, &app.providers, &cfg)
            .await
            .unwrap();
    }
    let reqs = mock.requests();
    assert_eq!(reqs.len(), 6);
    // время меряется на заглушке, то есть по приходу запроса, а лимитер считает по выдаче слота: под нагрузкой (тесты идут параллельно) запрос
    // доходит с задержкой в сотни миллисекунд, и окно в целую секунду ловило бы ложные нарушения. Окно 750 мс всё равно ловит сломанный лимитер:
    // без него все шесть запросов приходят за миллисекунды.
    for r in &reqs {
        let in_window = reqs
            .iter()
            .filter(|o| o.at >= r.at && o.at < r.at + Duration::from_millis(750))
            .count();
        assert!(
            in_window <= 2,
            "за секунду {in_window} запросов при лимите 2"
        );
    }
}

#[sqlx::test]
async fn sync_stops_quietly_on_429_and_errors_and_resumes_later(pool: PgPool) {
    let mock = MockShiki::start().await;
    mock.add(Fixture::new(1, "Show", "Шоу", "ongoing"));
    let app = TestApp::with_shiki(pool.clone(), &mock).await;

    mock.fail_next(1, 429, Some(1));
    let n = sync_jobs::sync_ongoing(&app.pool, &app.providers, &cfg())
        .await
        .expect("429 не ошибка воркера");
    assert_eq!(n, 0);
    assert_eq!(app.count("select count(*) from catalog.titles").await, 0);

    // после карантина всё продолжается; единичный сбой источника (500) фоновый запрос переживает повтором с паузой, а стойкий не роняет воркер
    tokio::time::sleep(Duration::from_millis(1200)).await;
    mock.fail_next(3, 500, None);
    assert_eq!(
        sync_jobs::sync_ongoing(&app.pool, &app.providers, &cfg())
            .await
            .unwrap(),
        0,
        "три отказа подряд (попытка и два повтора): прогон остановлен без ошибки"
    );
    sync_jobs::sync_ongoing(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(
        app.count("select count(*) from catalog.titles where synced_at is not null")
            .await,
        1
    );

    // ошибка GraphQL (HTTP 200 с errors) — тоже сбой источника, а не «пустой результат»: тайтлы не скрываются
    sqlx::query("insert into catalog.titles (shikimori_id, name_orig, release_status) values (2, 'Show Two', 'ongoing')").execute(&pool).await.unwrap();
    map_legacy(&pool).await;
    mock.fail_next(3, 500, None);
    sync_jobs::sync_pending_details(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    let (hidden, synced): (bool, bool) = sqlx::query_as(
        "select is_hidden, synced_at is not null from catalog.titles where shikimori_id = 2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        !hidden && !synced,
        "при сбое источника тайтл остаётся ждать, а не прячется"
    );
    let id: i64 = sqlx::query_scalar("select id from catalog.titles where shikimori_id = 2")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        app.get(&format!("/v1/catalog/titles/{id}"), TOK_DIARY, USER)
            .await
            .status,
        StatusCode::NOT_FOUND,
        "непроверенный тайтл невидим"
    );
    // источник ожил (но тайтла на нём нет): тайтл скрывается, а не запрашивается снова и снова
    sync_jobs::sync_pending_details(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(
        app.count("select count(*) from catalog.titles where shikimori_id = 2 and is_hidden")
            .await,
        1
    );
}

#[sqlx::test]
async fn titles_missing_on_shikimori_are_hidden_not_retried_forever(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    sqlx::query("insert into catalog.titles (shikimori_id, name_orig, release_status) values (777, 'Ghost', 'released')").execute(&pool).await.unwrap();
    map_legacy(&pool).await;
    sync_jobs::sync_pending_details(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    let (hidden, synced): (bool, bool) = sqlx::query_as(
        "select is_hidden, synced_at is not null from catalog.titles where shikimori_id = 777",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(hidden && synced);
    mock.clear_requests();
    sync_jobs::sync_pending_details(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(mock.requests().len(), 0, "повторно не спрашиваем");
}

#[sqlx::test]
async fn popular_catalog_is_crawled_in_pages_with_a_persistent_cursor(pool: PgPool) {
    let mock = MockShiki::start().await;
    for i in 1..=120 {
        mock.add(
            Fixture::new(i, &format!("Pop {i}"), &format!("Поп {i}"), "released").members(1000 - i),
        );
    }
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let cfg = CatalogConfig {
        popular_max_pages: 3,
        popular_refresh_secs: 0.0,
        ..cfg()
    };

    assert_eq!(
        sync_jobs::sync_popular_page(&app.pool, &app.providers, &cfg)
            .await
            .unwrap(),
        50
    );
    assert_eq!(app.count("select count(*) from catalog.titles").await, 50);
    let cursor: serde_json::Value =
        sqlx::query_scalar("select value from catalog.sync_state where key = 'popular_page'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(cursor["page"], 2);
    assert_eq!(
        sync_jobs::sync_popular_page(&app.pool, &app.providers, &cfg)
            .await
            .unwrap(),
        50
    );
    assert_eq!(
        sync_jobs::sync_popular_page(&app.pool, &app.providers, &cfg)
            .await
            .unwrap(),
        20
    );
    assert_eq!(app.count("select count(*) from catalog.titles").await, 120);
    // GraphQL отдаёт страницу сразу с деталями: все тайтлы проверены и видимы, отдельных запросов деталей нет
    assert_eq!(
        app.count("select count(*) from catalog.titles where synced_at is null")
            .await,
        0
    );
    assert_eq!(
        mock.count("/api/graphql"),
        3,
        "один запрос на страницу из 50 тайтлов"
    );
    let cursor: serde_json::Value =
        sqlx::query_scalar("select value from catalog.sync_state where key = 'popular_page'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(cursor["page"], 1, "после max_pages возвращаемся к началу");
    // повтор — без дублей
    sync_jobs::sync_popular_page(&app.pool, &app.providers, &cfg)
        .await
        .unwrap();
    assert_eq!(app.count("select count(*) from catalog.titles").await, 120);
}

/// Пока первый круг популярного не пройден, страница берётся каждый прогон; после круга обход идёт не чаще `popular_refresh_secs`.
#[sqlx::test]
async fn popular_crawl_slows_down_after_the_first_full_pass(pool: PgPool) {
    let mock = MockShiki::start().await;
    for i in 1..=120 {
        mock.add(
            Fixture::new(i, &format!("Pop {i}"), &format!("Поп {i}"), "released").members(1000 - i),
        );
    }
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let cfg = CatalogConfig {
        popular_max_pages: 3,
        popular_refresh_secs: 3600.0,
        ..cfg()
    };
    let run = || async {
        sync_jobs::sync_popular_page(&app.pool, &app.providers, &cfg)
            .await
            .unwrap()
    };

    // круг не пройден: каждый прогон берёт страницу, паузы нет
    assert_eq!(run().await, 50);
    assert_eq!(run().await, 50);
    assert_eq!(mock.count("/api/graphql"), 2);
    assert_eq!(
        app.count("select count(*) from catalog.sync_state where key = 'popular_page:filled'")
            .await,
        0,
        "до конца круга признака нет"
    );
    // последняя страница круга: признак ставится, курсор возвращается к началу
    assert_eq!(run().await, 20);
    assert_eq!(mock.count("/api/graphql"), 3);
    assert_eq!(
        app.count("select count(*) from catalog.sync_state where key = 'popular_page:filled'")
            .await,
        1
    );
    // круг пройден, час не прошёл: в источник не ходим
    assert_eq!(run().await, 0);
    assert_eq!(run().await, 0);
    assert_eq!(
        mock.count("/api/graphql"),
        3,
        "после полного круга запросов нет, пока не истёк срок"
    );
    // срок вышел: страница берётся снова и курсор идёт дальше
    sqlx::query("update catalog.sync_state set updated_at = now() - interval '2 hours' where key = 'popular_page'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(run().await, 50);
    assert_eq!(mock.count("/api/graphql"), 4);
    let cursor: serde_json::Value =
        sqlx::query_scalar("select value from catalog.sync_state where key = 'popular_page'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(cursor["page"], 2);
}

/// Остатки прежних записей «из списка» (без деталей) догружаются пачкой по `ids` одним запросом.
#[sqlx::test]
async fn titles_without_details_are_completed_in_one_batched_request(pool: PgPool) {
    let mock = MockShiki::start().await;
    for i in 1..=30 {
        mock.add(Fixture::new(
            i,
            &format!("Raw {i}"),
            &format!("Сырой {i}"),
            "released",
        ));
    }
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    sqlx::query("insert into catalog.titles (shikimori_id, name_orig, release_status) select g, 'Raw ' || g, 'released' from generate_series(1, 30) g").execute(&pool).await.unwrap();
    map_legacy(&pool).await;
    let done = sync_jobs::sync_pending_details(&app.pool, &app.providers, &cfg())
        .await
        .unwrap();
    assert_eq!(done, 30);
    assert_eq!(mock.count("/api/graphql"), 1, "30 тайтлов — один запрос");
    assert_eq!(
        app.count("select count(*) from catalog.titles where synced_at is null")
            .await,
        0
    );
}
