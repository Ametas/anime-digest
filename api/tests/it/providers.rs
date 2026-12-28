//! Контрактные тесты источников: адаптеры, шлюз (лимитер, выключатель, повторы), реестр. В CI реальной сети нет:
//! вместо источников локальный HTTP-сервер с записанными ответами (`tests/fixtures/providers`) и настоящий Redis.
//! Нужен TEST_REDIS_URL.

use crate::common;

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anime_api::services::providers::{
    BreakerState, Call, Class, Gate, GateConfig, ProviderError, ProviderLimiter, ProvidersConfig,
    Rates, Registry,
};
use common::mock::{Mock, Reply};
use redis::aio::ConnectionManager;
use uuid::Uuid;

const SHIKI_SEARCH: &str = include_str!("../fixtures/providers/shikimori_search.json");
const ANILIST_SEARCH: &str = include_str!("../fixtures/providers/anilist_search.json");
const ANILIST_AIRING: &str = include_str!("../fixtures/providers/anilist_airing.json");
const MAL_SEARCH: &str = include_str!("../fixtures/providers/mal_search.json");
const MAL_LIST: &str = include_str!("../fixtures/providers/mal_user_list.json");
const LIBERTY_SEARCH: &str = include_str!("../fixtures/providers/anilibria_search.json");
const ANNICT_WORKS: &str = include_str!("../fixtures/providers/annict_works.json");
const LIBERTY_LATEST: &str = include_str!("../fixtures/providers/anilibria_latest.json");

// ---------- окружение ----------

async fn redis() -> ConnectionManager {
    let url = std::env::var("TEST_REDIS_URL").expect("TEST_REDIS_URL is required");
    ConnectionManager::new(redis::Client::open(url).unwrap())
        .await
        .unwrap()
}

pub fn prefix() -> String {
    format!("provtest:{}:", Uuid::new_v4().simple())
}

/// Конфигурация: все четыре источника смотрят на один сервер-заглушку; лимиты — на пределе допустимого, выключатель короткий.
fn config(mock: &Mock, enabled: &str, extra: &[(&str, &str)]) -> ProvidersConfig {
    let mut vars: Vec<(String, String)> = vec![
        ("CATALOG_PROVIDERS".into(), enabled.into()),
        ("CATALOG_ALLOW_UNCONFIRMED".into(), "true".into()),
        ("SHIKIMORI_BASE_URL".into(), mock.url.clone()),
        ("ANILIST_BASE_URL".into(), mock.url.clone()),
        ("MAL_BASE_URL".into(), mock.url.clone()),
        ("ANILIBRIA_BASE_URL".into(), mock.url.clone()),
        ("MAL_CLIENT_ID".into(), "test-client-id".into()),
        ("ANNICT_BASE_URL".into(), mock.url.clone()),
        ("KITSU_BASE_URL".into(), mock.url.clone()),
        ("ANNICT_TOKEN".into(), "test-annict-token".into()),
        ("ANNICT_RPS".into(), "5".into()),
        ("ANNICT_RPM_WORKER".into(), "600".into()),
        ("ANNICT_RPM_API".into(), "600".into()),
        ("SHIKIMORI_RPS".into(), "5".into()),
        ("SHIKIMORI_RPM_WORKER".into(), "90".into()),
        ("SHIKIMORI_RPM_API".into(), "90".into()),
        ("ANILIST_RPS".into(), "2".into()),
        ("ANILIST_RPM_WORKER".into(), "90".into()),
        ("ANILIST_RPM_API".into(), "90".into()),
        ("MAL_RPS".into(), "3".into()),
        ("MAL_RPM_WORKER".into(), "60".into()),
        ("MAL_RPM_API".into(), "60".into()),
        ("ANILIBRIA_RPS".into(), "5".into()),
        ("ANILIBRIA_RPM_WORKER".into(), "120".into()),
        ("ANILIBRIA_RPM_API".into(), "120".into()),
        ("PROVIDER_BREAKER_FAILURES".into(), "2".into()),
        ("PROVIDER_BREAKER_WINDOW_SECS".into(), "30".into()),
        ("PROVIDER_BREAKER_OPEN_SECS".into(), "1".into()),
        ("PROVIDER_RETRIES".into(), "0".into()),
    ];
    for (k, v) in extra {
        vars.retain(|(key, _)| key != k);
        vars.push((k.to_string(), v.to_string()));
    }
    ProvidersConfig::from_lookup(&|key| vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
        .unwrap()
}

pub async fn registry(
    mock: &Mock,
    enabled: &str,
    extra: &[(&str, &str)],
    prefix: &str,
) -> Registry {
    Registry::build(config(mock, enabled, extra), redis().await, prefix).unwrap()
}

fn call() -> Call {
    Call {
        class: Class::Worker,
        wait: Duration::from_secs(5),
    }
}

// ---------- 1. нормальные ответы всех четырёх источников ----------

#[tokio::test]
async fn every_provider_parses_a_normal_response_over_http() {
    let mock = Mock::start().await;
    mock.on("POST /api/graphql", vec![Reply::json(SHIKI_SEARCH)])
        .on("POST /", vec![Reply::json(ANILIST_SEARCH)])
        .on("GET /anime", vec![Reply::json(MAL_SEARCH)])
        .on(
            "GET /app/search/releases",
            vec![Reply::json(LIBERTY_SEARCH)],
        );
    let reg = registry(&mock, "shikimori,anilist,mal,anilibria", &[], &prefix()).await;
    let mut found = std::collections::HashMap::new();
    for p in reg.all() {
        let page = p
            .search(call(), "solo leveling", 5)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", p.code()));
        assert!(!page.items.is_empty(), "{}", p.code());
        assert!(
            page.items.iter().all(|t| t.provider == p.code()),
            "{}",
            p.code()
        );
        found.insert(p.code(), page);
    }
    assert_eq!(found.len(), 4);
    // обязательные заголовки: User-Agent у всех, X-MAL-CLIENT-ID у MAL, у Shikimori — название приложения
    let seen = mock.seen();
    assert!(seen.iter().all(|s| {
        s.headers
            .iter()
            .any(|(k, v)| k == "user-agent" && !v.is_empty())
    }));
    let mal = seen.iter().find(|s| s.path == "/anime").unwrap();
    assert!(
        mal.headers
            .iter()
            .any(|(k, v)| k == "x-mal-client-id" && v == "test-client-id")
    );
    assert!(mal.query.contains("q=solo") && mal.query.contains("fields="));
    let shiki = seen.iter().find(|s| s.path == "/api/graphql").unwrap();
    assert!(
        shiki
            .headers
            .iter()
            .any(|(k, v)| k == "user-agent" && v.starts_with("anime-hub-diary/"))
    );
    assert!(
        shiki.body.contains("animes(search:") && shiki.body.contains("solo leveling"),
        "запрос Shikimori содержит поиск: {}",
        shiki.body
    );
    // AniLiberty просит только нужные поля: потоков и торрентов в запросе нет
    let lib = seen
        .iter()
        .find(|s| s.path == "/app/search/releases")
        .unwrap();
    assert!(lib.query.contains("include="));
    let include = lib
        .query
        .split('&')
        .find_map(|kv| kv.strip_prefix("include="))
        .unwrap()
        .replace("%2C", ",");
    for field in include.split(',') {
        assert!(
            !field.starts_with("episodes") || field == "episodes_total",
            "эпизоды не запрашиваются: {field}"
        );
        for forbidden in ["hls", "torrent", "player", "rutube", "youtube", "magnet"] {
            assert!(!field.contains(forbidden), "{forbidden}: {field}");
        }
    }
}

// ---------- 2. пустые и постраничные ответы ----------

#[tokio::test]
async fn empty_and_paginated_responses_are_handled() {
    let mock = Mock::start().await;
    let page1 = format!(
        r#"{{"data": {}, "meta": {{"pagination": {{"current_page": 1, "total_pages": 2}}}}}}"#,
        "[]"
    );
    mock.on("GET /app/search/releases", vec![Reply::json("[]")])
        .on("GET /anime/catalog/releases", vec![Reply::json(&page1)])
        .on(
            "POST /api/graphql",
            vec![Reply::json(r#"{"data": {"animes": []}}"#)],
        )
        .on(
            "POST /",
            vec![Reply::json(
                r#"{"data": {"Page": {"pageInfo": {"hasNextPage": false}, "media": []}}}"#,
            )],
        );
    let reg = registry(&mock, "shikimori,anilist,anilibria", &[], &prefix()).await;
    for p in reg.all() {
        let page = p.search(call(), "zzzqqq", 5).await.unwrap();
        assert!(page.items.is_empty() && page.bad.is_empty(), "{}", p.code());
    }
    let lib = reg.get("anilibria").unwrap();
    let ongoing = lib.list_ongoing(call(), 1).await.unwrap();
    assert!(ongoing.has_more, "есть вторая страница");
    let seen = mock.seen();
    let q = &seen
        .iter()
        .find(|s| s.path == "/anime/catalog/releases")
        .unwrap()
        .query;
    assert!(q.contains("IS_ONGOING") && q.contains("page=1"), "{q}");
}

// ---------- 3. 429 и Retry-After ----------

#[tokio::test]
async fn too_many_requests_quarantines_the_provider_for_every_process() {
    let mock = Mock::start().await;
    mock.on(
        "POST /",
        vec![Reply::too_many(2), Reply::json(ANILIST_SEARCH)],
    );
    let prefix = prefix();
    let first = registry(&mock, "anilist", &[], &prefix).await;
    let err = first
        .get("anilist")
        .unwrap()
        .search(call(), "x", 3)
        .await
        .unwrap_err();
    assert!(
        matches!(err, ProviderError::RateLimited(d) if d == Duration::from_secs(2)),
        "{err:?}"
    );
    assert_eq!(mock.count("POST /"), 1);

    // другой «процесс» с тем же Redis не стучится в источник, пока идёт карантин
    let second = registry(&mock, "anilist", &[], &prefix).await;
    let err = second
        .get("anilist")
        .unwrap()
        .search(
            Call {
                class: Class::Api,
                wait: Duration::from_millis(100),
            },
            "x",
            3,
        )
        .await
        .unwrap_err();
    assert!(matches!(err, ProviderError::Busy(_)), "{err:?}");
    assert_eq!(mock.count("POST /"), 1, "запрос до источника не дошёл");
    let health = second.get("anilist").unwrap().gate().health().await;
    assert!(health.quarantine_secs.is_some());
    assert_eq!(health.last_error.as_deref(), Some("429 too many requests"));

    // после Retry-After работа возобновляется
    let page = second
        .get("anilist")
        .unwrap()
        .search(call(), "x", 3)
        .await
        .unwrap();
    assert!(!page.items.is_empty());
}

#[tokio::test]
async fn a_rate_limit_without_retry_after_uses_the_default_pause() {
    let mock = Mock::start().await;
    mock.on("GET /app/search/releases", vec![Reply::status(429)]);
    let reg = registry(&mock, "anilibria", &[], &prefix()).await;
    let err = reg
        .get("anilibria")
        .unwrap()
        .search(call(), "x", 3)
        .await
        .unwrap_err();
    assert!(
        matches!(err, ProviderError::RateLimited(d) if d == Duration::from_secs(30)),
        "{err:?}"
    );
}

// ---------- 4. 5xx, выключатель, повторы ----------

#[tokio::test]
async fn server_errors_open_the_breaker_and_it_recovers() {
    let mock = Mock::start().await;
    mock.on(
        "POST /api/graphql",
        vec![
            Reply::status(500),
            Reply::status(503),
            Reply::json(SHIKI_SEARCH),
        ],
    );
    let reg = registry(&mock, "shikimori", &[], &prefix()).await;
    let p = reg.get("shikimori").unwrap();
    for _ in 0..2 {
        assert!(matches!(
            p.search(call(), "x", 3).await.unwrap_err(),
            ProviderError::Unavailable(_)
        ));
    }
    // выключатель разомкнут: источник не получает запросов
    let err = p.search(call(), "x", 3).await.unwrap_err();
    assert!(matches!(err, ProviderError::BreakerOpen(_)), "{err:?}");
    assert_eq!(mock.count("POST /api/graphql"), 2);
    let health = p.gate().health().await;
    assert_eq!(health.breaker, BreakerState::Open);
    assert_eq!(health.opened_count, 1);
    assert!(
        health.error_count >= 2
            && health
                .last_error
                .as_deref()
                .is_some_and(|e| e.contains("status"))
    );

    // через open_for выключатель пропускает пробный запрос, успех замыкает его
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(p.gate().health().await.breaker, BreakerState::HalfOpen);
    let page = p.search(call(), "x", 3).await.unwrap();
    assert!(!page.items.is_empty());
    let health = p.gate().health().await;
    assert_eq!(health.breaker, BreakerState::Closed);
    assert!(health.last_ok_at.is_some() && health.ok_count >= 1);
}

#[tokio::test]
async fn a_failed_probe_reopens_the_breaker_at_once() {
    let mock = Mock::start().await;
    mock.on("GET /app/search/releases", vec![Reply::status(500)]);
    let reg = registry(&mock, "anilibria", &[], &prefix()).await;
    let p = reg.get("anilibria").unwrap();
    for _ in 0..2 {
        let _ = p.search(call(), "x", 3).await;
    }
    assert!(matches!(
        p.search(call(), "x", 3).await.unwrap_err(),
        ProviderError::BreakerOpen(_)
    ));
    tokio::time::sleep(Duration::from_millis(1200)).await;
    // пробный запрос снова неудачен: достаточно одного отказа, чтобы разомкнуть выключатель заново
    assert!(matches!(
        p.search(call(), "x", 3).await.unwrap_err(),
        ProviderError::Unavailable(_)
    ));
    assert!(matches!(
        p.search(call(), "x", 3).await.unwrap_err(),
        ProviderError::BreakerOpen(_)
    ));
    assert_eq!(p.gate().health().await.opened_count, 2);
}

#[tokio::test]
async fn background_requests_are_retried_with_backoff() {
    let mock = Mock::start().await;
    mock.on(
        "GET /app/search/releases",
        vec![
            Reply::status(502),
            Reply::status(502),
            Reply::json(LIBERTY_SEARCH),
        ],
    );
    let reg = registry(
        &mock,
        "anilibria",
        &[
            ("PROVIDER_RETRIES", "2"),
            ("PROVIDER_BREAKER_FAILURES", "10"),
        ],
        &prefix(),
    )
    .await;
    let page = reg
        .get("anilibria")
        .unwrap()
        .search(call(), "x", 3)
        .await
        .unwrap();
    assert_eq!(page.items.len(), 2);
    assert_eq!(mock.count("GET /app/search/releases"), 3);
}

fn interactive() -> Call {
    Call {
        class: Class::Api,
        wait: Duration::from_secs(2),
    }
}

#[tokio::test]
async fn an_interactive_request_makes_a_few_short_attempts_before_reporting_unavailable() {
    // случайный сбой источника (502, затем таймаут) человек не видит: третья попытка успешна
    let mock = Mock::start().await;
    mock.on(
        "GET /app/search/releases",
        vec![
            Reply::status(502),
            Reply::json(LIBERTY_SEARCH).slow(Duration::from_secs(5)),
            Reply::json(LIBERTY_SEARCH),
        ],
    );
    let reg = registry(
        &mock,
        "anilibria",
        &[
            ("PROVIDER_BREAKER_FAILURES", "10"),
            ("PROVIDER_API_ATTEMPT_TIMEOUT_MS", "700"),
        ],
        &prefix(),
    )
    .await;
    let p = reg.get("anilibria").unwrap();
    let started = Instant::now();
    let page = p.search(interactive(), "x", 3).await.unwrap();
    assert_eq!(page.items.len(), 2);
    assert_eq!(mock.count("GET /app/search/releases"), 3);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "таймаут попытки короткий, медленный ответ не ждём: {:?}",
        started.elapsed()
    );

    // источник лежит: ровно три попытки, потом «недоступен», и всё это укладывается в бюджет человека
    let down = Mock::start().await;
    down.on("GET /app/search/releases", vec![Reply::status(502)]);
    let reg = registry(
        &down,
        "anilibria",
        &[("PROVIDER_BREAKER_FAILURES", "10")],
        &prefix(),
    )
    .await;
    let started = Instant::now();
    let err = reg
        .get("anilibria")
        .unwrap()
        .search(interactive(), "x", 3)
        .await
        .unwrap_err();
    assert!(matches!(err, ProviderError::Unavailable(_)), "{err:?}");
    assert_eq!(down.count("GET /app/search/releases"), 3);
    assert!(started.elapsed() < Duration::from_secs(8));
}

#[tokio::test]
async fn ten_simultaneous_searches_wait_for_their_slots_instead_of_failing() {
    // очереди нет: каждый запрос сам ждёт слот; при 3 запросах в секунду десять одновременных проходят за ~3 секунды
    let mock = Mock::start().await;
    mock.on(
        "GET /app/search/releases",
        vec![Reply::json(LIBERTY_SEARCH)],
    );
    let reg = registry(
        &mock,
        "anilibria",
        &[("ANILIBRIA_RPS", "3"), ("ANILIBRIA_RPM_API", "60")],
        &prefix(),
    )
    .await;
    let p = reg.get("anilibria").unwrap();
    let started = Instant::now();
    let tasks: Vec<_> = (0..10)
        .map(|_| {
            let p = p.clone();
            tokio::spawn(async move { p.search(Call::api(), "x", 3).await })
        })
        .collect();
    let mut results = Vec::new();
    for t in tasks {
        results.push(t.await.unwrap());
    }
    assert!(results.iter().all(Result::is_ok), "{results:?}");
    assert_eq!(mock.count("GET /app/search/releases"), 10);
    assert!(
        started.elapsed() > Duration::from_millis(2500),
        "лимит 3 в секунду соблюдён: {:?}",
        started.elapsed()
    );
    assert!(
        started.elapsed() < Duration::from_secs(6),
        "{:?}",
        started.elapsed()
    );
}

/// Сервер, который в первый раз присылает заголовки и начало тела и зависает, а во второй отвечает целиком.
async fn stalling_body_server(json: &'static str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let mut n = 0;
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            n += 1;
            let stall = n == 1;
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    json.len()
                );
                let _ = sock.write_all(head.as_bytes()).await;
                if stall {
                    let _ = sock.write_all(&json.as_bytes()[..5]).await;
                    tokio::time::sleep(Duration::from_secs(30)).await;
                } else {
                    let _ = sock.write_all(json.as_bytes()).await;
                    let _ = sock.shutdown().await;
                }
            });
        }
    });
    url
}

#[tokio::test]
async fn a_body_that_stalls_after_the_headers_is_retried_like_a_timeout() {
    let url = stalling_body_server(LIBERTY_SEARCH).await;
    let mock = Mock::start().await;
    let reg = registry(
        &mock,
        "anilibria",
        &[
            ("ANILIBRIA_BASE_URL", url.as_str()),
            ("PROVIDER_API_ATTEMPT_TIMEOUT_MS", "700"),
            ("PROVIDER_BREAKER_FAILURES", "10"),
        ],
        &prefix(),
    )
    .await;
    let started = Instant::now();
    let page = reg
        .get("anilibria")
        .unwrap()
        .search(interactive(), "x", 3)
        .await
        .unwrap();
    assert_eq!(page.items.len(), 2);
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn the_attempts_of_an_interactive_request_fit_into_its_budget() {
    // бюджет 1 с: первая попытка зависает и обрывается по остатку бюджета, повтор уже не успевает
    let mock = Mock::start().await;
    mock.on(
        "GET /app/search/releases",
        vec![Reply::json(LIBERTY_SEARCH).slow(Duration::from_secs(5))],
    );
    let reg = registry(
        &mock,
        "anilibria",
        &[
            ("PROVIDER_API_TIMEOUT_SECS", "1"),
            ("PROVIDER_BREAKER_FAILURES", "10"),
        ],
        &prefix(),
    )
    .await;
    let started = Instant::now();
    let err = reg
        .get("anilibria")
        .unwrap()
        .search(interactive(), "x", 3)
        .await
        .unwrap_err();
    assert!(matches!(err, ProviderError::Unavailable(_)), "{err:?}");
    assert_eq!(mock.count("GET /app/search/releases"), 1);
    assert!(
        started.elapsed() < Duration::from_millis(2500),
        "{:?}",
        started.elapsed()
    );
}

// ---------- 5. таймауты, заглушка защиты, дрейф формата ----------

#[tokio::test]
async fn timeouts_and_bot_protection_stubs_are_failures_not_results() {
    let mock = Mock::start().await;
    mock.on(
        "POST /",
        vec![Reply::json(ANILIST_SEARCH).slow(Duration::from_secs(3))],
    )
    .on("GET /anime/ranking", vec![Reply::html()]);
    let reg = registry(
        &mock,
        "anilist,mal",
        &[
            ("ANILIST_TIMEOUT_SECS", "1"),
            ("PROVIDER_BREAKER_FAILURES", "10"),
        ],
        &prefix(),
    )
    .await;
    let started = Instant::now();
    let err = reg
        .get("anilist")
        .unwrap()
        .search(call(), "x", 3)
        .await
        .unwrap_err();
    assert!(matches!(err, ProviderError::Unavailable(_)), "{err:?}");
    assert!(
        started.elapsed() < Duration::from_millis(2500),
        "таймаут сработал"
    );
    let err = reg
        .get("mal")
        .unwrap()
        .list_ongoing(call(), 1)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ProviderError::Unavailable(m) if m.contains("not json")),
        "{err:?}"
    );
    assert!(reg.get("mal").unwrap().gate().health().await.error_count >= 1);
}

#[tokio::test]
async fn unexpected_missing_and_new_fields_do_not_break_a_page() {
    let mock = Mock::start().await;
    let drift = r#"{"data": {"animes": [
        {"id": "1", "name": "Good", "status": "released", "futureField": {"a": [1, 2, 3]}},
        {"id": "2"},
        {"name": "no id"},
        {"id": "3", "name": "Odd", "status": "something-new", "score": "n/a", "poster": 42, "genres": "none"}
    ]}}"#;
    mock.on("POST /api/graphql", vec![Reply::json(drift)])
        .on("GET /anime/ranking", vec![Reply::json(r#"{"data": [{"node": {"id": 5, "title": "Ok", "status": "currently_airing", "extra": 1}}, {"node": {"title": "no id"}}, 7], "paging": {}}"#)]);
    let reg = registry(&mock, "shikimori,mal", &[], &prefix()).await;
    let page = reg
        .get("shikimori")
        .unwrap()
        .search(call(), "x", 5)
        .await
        .unwrap();
    assert_eq!(page.items.len(), 2);
    assert_eq!(
        page.bad.len(),
        2,
        "битые записи отдельно: на карантин, а не падение"
    );
    let page = reg
        .get("mal")
        .unwrap()
        .list_ongoing(call(), 1)
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.bad.len(), 2);
    // сбой самого GraphQL (ошибка в теле при HTTP 200) — отказ источника
    let mock2 = Mock::start().await;
    mock2.on(
        "POST /api/graphql",
        vec![Reply::json(
            r#"{"errors": [{"message": "Field 'franchise' doesn't exist"}]}"#,
        )],
    );
    let reg2 = registry(
        &mock2,
        "shikimori",
        &[("PROVIDER_BREAKER_FAILURES", "1")],
        &prefix(),
    )
    .await;
    let err = reg2
        .get("shikimori")
        .unwrap()
        .search(call(), "x", 5)
        .await
        .unwrap_err();
    assert!(matches!(&err, ProviderError::Unavailable(m) if m.contains("doesn't exist")));
    assert_eq!(
        reg2.get("shikimori").unwrap().gate().health().await.breaker,
        BreakerState::Open,
        "изменение схемы источника размыкает выключатель"
    );
}

// ---------- 6. списки пользователей и расписание через источники ----------

#[tokio::test]
async fn user_lists_work_where_the_source_provides_them() {
    let mock = Mock::start().await;
    mock.on("POST /", vec![Reply::json(
        r#"{"data": {"MediaListCollection": {"lists": [{"entries": [{"status": "COMPLETED", "progress": 12, "score": 9.0, "media": {"id": 151807, "isAdult": false}}]}]}}}"#,
    )])
    .on("GET /users/", vec![Reply::json(MAL_LIST)])
    .on("GET /api/users/morr", vec![Reply::json(r#"{"id": 1, "nickname": "morr"}"#)])
    .on("GET /api/users/1/anime_rates", vec![Reply::json(r#"[{"anime": {"id": 202}, "status": "planned", "score": 0, "episodes": 0}, {"anime": {"id": 203}, "status": "completed", "score": 8, "episodes": 12}]"#)]);
    let reg = registry(&mock, "shikimori,anilist,mal,anilibria", &[], &prefix()).await;
    let al = reg
        .get("anilist")
        .unwrap()
        .user_list(call(), "someone")
        .await
        .unwrap();
    assert_eq!(al.items.len(), 1);
    assert_eq!(al.items[0].external_id, "151807");
    let mal = reg
        .get("mal")
        .unwrap()
        .user_list(call(), "someone")
        .await
        .unwrap();
    assert_eq!((mal.items.len(), mal.bad.len()), (6, 1));
    let shiki = reg
        .get("shikimori")
        .unwrap()
        .user_list(call(), "morr")
        .await
        .unwrap();
    assert_eq!(shiki.items.len(), 2);
    // жанров в списке нет: 18+ решают детали тайтла при импорте
    assert!(shiki.items.iter().all(|e| e.adult.is_none()));
    assert_eq!(
        mock.seen()
            .iter()
            .filter(|s| s.path == "/api/users/1/anime_rates")
            .count(),
        1
    );
    // у AniLiberty публичных списков нет — это заявлено, а не угадывается
    assert!(!reg.get("anilibria").unwrap().capabilities().user_lists);
    let err = reg
        .get("anilibria")
        .unwrap()
        .user_list(call(), "x")
        .await
        .unwrap_err();
    assert!(matches!(err, ProviderError::Unsupported("user_lists")));
}

#[tokio::test]
async fn private_and_missing_users_are_distinguished() {
    let mock = Mock::start().await;
    mock.on(
        "POST /",
        vec![Reply {
            status: 404,
            body: r#"{"errors": [{"message": "User not found", "status": 404}]}"#.into(),
            ..Reply::json("")
        }],
    )
    .on("GET /users/closed", vec![Reply::status(403)])
    .on("GET /users/ghost", vec![Reply::status(404)]);
    let reg = registry(&mock, "anilist,mal", &[], &prefix()).await;
    assert!(matches!(
        reg.get("anilist")
            .unwrap()
            .user_list(call(), "ghost")
            .await
            .unwrap_err(),
        ProviderError::NotFound
    ));
    assert!(matches!(
        reg.get("mal")
            .unwrap()
            .user_list(call(), "closed")
            .await
            .unwrap_err(),
        ProviderError::Forbidden
    ));
    assert!(matches!(
        reg.get("mal")
            .unwrap()
            .user_list(call(), "ghost")
            .await
            .unwrap_err(),
        ProviderError::NotFound
    ));
}

#[tokio::test]
async fn schedule_events_have_the_right_kind_per_source() {
    let mock = Mock::start().await;
    mock.on("POST /", vec![Reply::json(ANILIST_AIRING)])
        .on("GET /anime/schedule/week", vec![Reply::json("[]")])
        .on(
            "GET /anime/releases/latest",
            vec![Reply::json(LIBERTY_LATEST)],
        );
    let reg = registry(&mock, "anilist,anilibria", &[], &prefix()).await;
    let jp = reg.get("anilist").unwrap().schedule(call()).await.unwrap();
    assert!(!jp.is_empty() && jp.iter().all(|e| e.kind.as_str() == "air_jp"));
    let ru = reg
        .get("anilibria")
        .unwrap()
        .schedule(call())
        .await
        .unwrap();
    assert!(!ru.is_empty() && ru.iter().all(|e| e.kind.as_str() == "dub_ru"));
    // заявленные возможности: AniList знает японский эфир, AniLiberty — русскую озвучку
    let (a, b) = (
        reg.get("anilist").unwrap().capabilities(),
        reg.get("anilibria").unwrap().capabilities(),
    );
    assert!(a.schedule_jp && !a.schedule_ru_dub && b.schedule_ru_dub && !b.schedule_jp);
}

/// AniList отвергает запрос с объявленной, но не использованной переменной (HTTP 400): мок обязан проверять то же,
/// иначе такая ошибка проходит тесты и всплывает только на живом источнике (так нашлась при первом живом смоуке).
#[tokio::test]
async fn every_anilist_query_declares_exactly_the_variables_it_uses() {
    let mock = Mock::start().await;
    mock.on("POST /", vec![Reply::json(ANILIST_SEARCH)]);
    let reg = registry(&mock, "anilist", &[], &prefix()).await;
    let p = reg.get("anilist").unwrap();
    p.search(call(), "bebop", 5).await.unwrap();
    p.get_many(call(), &["1".to_string()]).await.unwrap();
    p.list_ongoing(call(), 1).await.unwrap();
    p.schedule(call()).await.ok();
    p.user_list(call(), "someone").await.ok();
    let seen = mock.seen();
    assert!(
        seen.len() >= 5,
        "ожидались запросы всех видов, было {}",
        seen.len()
    );
    for s in seen.iter().filter(|s| s.method == "POST") {
        let body: serde_json::Value = serde_json::from_str(&s.body).unwrap();
        let query = body["query"].as_str().unwrap();
        let (head, rest) = query.split_once(')').expect("query(...) header");
        let declared: std::collections::BTreeSet<&str> = head
            .split('$')
            .skip(1)
            .map(|v| v.split(':').next().unwrap().trim())
            .collect();
        let used: std::collections::BTreeSet<&str> = rest
            .split('$')
            .skip(1)
            .map(|v| v.split(|c: char| !c.is_alphanumeric()).next().unwrap())
            .collect();
        assert_eq!(
            declared, used,
            "объявлено и использовано расходится: {query}"
        );
        // и в переменных нет лишнего сверх объявленного
        for key in body["variables"].as_object().unwrap().keys() {
            assert!(
                declared.contains(key.as_str()),
                "переменная {key} не объявлена: {query}"
            );
        }
    }
}

// ---------- 7. лимитер и реестр ----------

#[tokio::test]
async fn limiter_never_exceeds_the_threshold_with_parallel_workers_and_isolates_providers() {
    let rates = Rates {
        per_sec: 5,
        rpm_worker: 8,
        rpm_api: 8,
    };
    let prefix = prefix();
    let conn = redis().await;
    let granted = Arc::new(Mutex::new(Vec::<Instant>::new()));
    // Два раунда по секунде: в каждом шесть «воркеров» с отдельными экземплярами лимитера и общим Redis пытаются взять слот без ожидания.
    for round in 0..2 {
        let mut tasks = Vec::new();
        for _ in 0..6 {
            let l = ProviderLimiter::new("anilist", conn.clone(), prefix.clone(), rates);
            let granted = granted.clone();
            tasks.push(tokio::spawn(async move {
                for _ in 0..10 {
                    if l.acquire(Class::Worker, Duration::ZERO).await.is_ok() {
                        granted.lock().unwrap().push(Instant::now());
                    }
                }
            }));
        }
        for t in tasks {
            t.await.unwrap();
        }
        let n = granted.lock().unwrap().len();
        if round == 0 {
            assert_eq!(n, 5, "в первую секунду не больше порога за секунду");
            tokio::time::sleep(Duration::from_millis(1100)).await;
        } else {
            assert_eq!(
                n, 8,
                "за минуту выдано ровно столько, сколько разрешает порог в минуту"
            );
        }
    }
    let times = granted.lock().unwrap().clone();
    assert!(times.iter().all(|t| {
        times
            .iter()
            .filter(|u| u.duration_since(*t) < Duration::from_millis(1000) && **u >= *t)
            .count()
            <= 5
    }));
    // у другого источника свой бюджет
    let other = ProviderLimiter::new("mal", conn.clone(), prefix.clone(), rates);
    assert!(other.acquire(Class::Worker, Duration::ZERO).await.is_ok());
}

#[tokio::test]
async fn registry_works_with_every_subset_of_sources_including_none() {
    let mock = Mock::start().await;
    mock.on("POST /api/graphql", vec![Reply::json(SHIKI_SEARCH)])
        .on("POST /", vec![Reply::json(ANILIST_SEARCH)])
        .on("GET /anime", vec![Reply::json(MAL_SEARCH)])
        .on(
            "GET /app/search/releases",
            vec![Reply::json(LIBERTY_SEARCH)],
        );
    mock.on("GET /v1/works", vec![Reply::json(ANNICT_WORKS)]);
    let all = ["shikimori", "anilist", "mal", "anilibria", "annict"];
    for mask in 0..32u32 {
        let subset: Vec<&str> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, c)| *c)
            .collect();
        let before = mock.seen().len();
        let reg = registry(&mock, &subset.join(","), &[], &prefix()).await;
        // CATALOG_PROVIDERS="" означает значение по умолчанию (shikimori), пустой реестр строится явно
        let expected: Vec<&str> = if subset.is_empty() {
            vec!["shikimori"]
        } else {
            subset.clone()
        };
        let mut codes: Vec<&str> = reg.all().iter().map(|p| p.code()).collect();
        codes.sort();
        let mut want = expected.clone();
        want.sort();
        assert_eq!(codes, want, "mask {mask}");
        for p in reg.all() {
            assert!(
                !p.search(call(), "solo", 3).await.unwrap().items.is_empty(),
                "{} в наборе {subset:?}",
                p.code()
            );
        }
        assert_eq!(
            mock.seen().len() - before,
            expected.len(),
            "выключенные источники не получают запросов ({subset:?})"
        );
        assert!(reg.with(|c| c.search).len() == expected.len());
    }
    // полностью пустой реестр (оффлайн-стенд): ничего не падает
    let empty = Registry::empty(ProvidersConfig::defaults());
    assert!(empty.all().is_empty() && empty.get("shikimori").is_none());
    assert!(empty.with(|c| c.search).is_empty());
    let health = empty.health().await;
    assert_eq!(health.len(), 8);
    assert!(health.iter().all(|h| !h.enabled && h.health.is_none()));
}

#[tokio::test]
async fn unsupported_capabilities_are_reported_not_guessed() {
    let mock = Mock::start().await;
    let reg = registry(
        &mock,
        "shikimori,anilist,mal,anilibria,annict,kitsu,yummyanime,mangaupdates",
        &[("MANGAUPDATES_CONTACT", "https://hub.example")],
        &prefix(),
    )
    .await;
    // AniList и MAL по умолчанию без массового обхода (условия использования); Shikimori с ним
    assert!(matches!(
        reg.get("anilist")
            .unwrap()
            .list_popular(call(), 1)
            .await
            .unwrap_err(),
        ProviderError::Unsupported("bulk_crawl")
    ));
    assert!(matches!(
        reg.get("mal")
            .unwrap()
            .list_popular(call(), 1)
            .await
            .unwrap_err(),
        ProviderError::Unsupported("bulk_crawl")
    ));
    assert!(matches!(
        reg.get("mal").unwrap().schedule(call()).await.unwrap_err(),
        ProviderError::Unsupported("schedule")
    ));
    assert!(reg.get("shikimori").unwrap().capabilities().bulk_crawl);
    assert_eq!(mock.seen().len(), 0, "неподдерживаемое не доходит до сети");
    let health = reg.health().await;
    assert!(health.iter().all(|h| {
        h.enabled
            && h.capabilities.is_some()
            && h.health
                .as_ref()
                .is_some_and(|x| x.breaker == BreakerState::Closed)
    }));
}

#[tokio::test]
async fn health_is_visible_and_free_of_secrets() {
    let mock = Mock::start().await;
    mock.on("GET /anime", vec![Reply::status(500)]);
    let reg = registry(
        &mock,
        "mal",
        &[("PROVIDER_BREAKER_FAILURES", "10")],
        &prefix(),
    )
    .await;
    let _ = reg.get("mal").unwrap().search(call(), "solo", 3).await;
    let json = serde_json::to_string(&reg.health().await).unwrap();
    assert!(json.contains("\"provider\":\"mal\"") && json.contains("error_count"));
    assert!(
        !json.contains("test-client-id"),
        "учётные данные не попадают в здоровье"
    );
    let gate = Gate::new(
        "mal",
        redis().await,
        prefix(),
        GateConfig::new(Rates {
            per_sec: 1,
            rpm_worker: 1,
            rpm_api: 1,
        }),
    );
    assert_eq!(gate.health().await.ok_count, 0);
}

// ---------- Annict ----------

#[tokio::test]
async fn annict_sends_the_token_and_the_right_query_and_parses_english_and_japanese_names() {
    let mock = Mock::start().await;
    mock.on("GET /v1/works", vec![Reply::json(ANNICT_WORKS)]);
    let reg = registry(&mock, "annict", &[], &prefix()).await;
    let p = reg.get("annict").unwrap();
    let page = p.search_page(call(), "solo leveling", 2, 8).await.unwrap();
    assert_eq!(
        (page.items.len(), page.bad.len(), page.has_more),
        (4, 0, false)
    );
    let seen = mock.seen();
    let req = seen.iter().find(|s| s.path == "/v1/works").unwrap();
    assert!(
        req.query.contains("filter_title=solo+leveling")
            || req.query.contains("filter_title=solo%20leveling"),
        "{}",
        req.query
    );
    assert!(
        req.query.contains("per_page=8")
            && req.query.contains("page=2")
            && req.query.contains("sort_watchers_count=desc"),
        "{}",
        req.query
    );
    let auth = req
        .headers
        .iter()
        .find(|(k, _)| k == "authorization")
        .map(|(_, v)| v.as_str());
    assert_eq!(auth, Some("Bearer test-annict-token"));
    let solo = &page.items[0];
    assert_eq!(solo.external_id, "9001");
    assert!(
        solo.names
            .iter()
            .any(|n| n.name == "Solo Leveling" && n.lang.as_deref() == Some("en")),
        "английское название есть: {:?}",
        solo.names
    );
    assert!(
        solo.names
            .iter()
            .any(|n| n.name == "俺だけレベルアップな件" && n.lang.as_deref() == Some("ja"))
    );
    assert_eq!(solo.cross_id("mal"), Some("52299"));
    assert!(
        solo.poster_url.is_none(),
        "изображения Annict не используются"
    );
    // пакет по идентификаторам
    p.get_many(call(), &["9001".into(), "x".into(), "9004".into()])
        .await
        .unwrap();
    let seen = mock.seen();
    let last = seen.last().unwrap();
    assert!(
        last.query.contains("filter_ids=9001%2C9004")
            || last.query.contains("filter_ids=9001,9004"),
        "{}",
        last.query
    );
    // пустой список идентификаторов источник не трогает
    let before = mock.seen().len();
    assert!(
        p.get_many(call(), &["abc".into()])
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert_eq!(mock.seen().len(), before);
}

#[tokio::test]
async fn annict_failures_are_unavailable_and_a_revoked_token_does_not_leak() {
    let mock = Mock::start().await;
    mock.on("GET /v1/works", vec![Reply::status(401)]);
    let reg = registry(&mock, "annict", &[], &prefix()).await;
    let p = reg.get("annict").unwrap();
    let err = p.search(call(), "x", 3).await.unwrap_err();
    assert!(matches!(err, ProviderError::Unavailable(_)), "{err:?}");
    assert!(!format!("{err:?}").contains("test-annict-token"));
    let rl = Mock::start().await;
    rl.on("GET /v1/works", vec![Reply::too_many(11)]);
    let reg = registry(&rl, "annict", &[], &prefix()).await;
    assert!(matches!(
        reg.get("annict").unwrap().search(call(), "x", 3).await.unwrap_err(),
        ProviderError::RateLimited(d) if d.as_secs() == 11
    ));
}

// ---------- франшизы ----------

const SHIKI_FRANCHISE: &str = include_str!("../fixtures/providers/shikimori_franchise.json");

#[tokio::test]
async fn shikimori_anilibria_and_annict_declare_franchises_and_shikimori_returns_members_in_release_order()
 {
    let mock = Mock::start().await;
    mock.on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(SHIKI_FRANCHISE)],
    );
    let reg = registry(
        &mock,
        "shikimori,anilist,mal,anilibria,annict",
        &[],
        &prefix(),
    )
    .await;
    for p in reg.all() {
        assert_eq!(
            p.capabilities().franchises,
            matches!(
                p.code(),
                "shikimori" | "anilibria" | "annict" | "anilist" | "mal"
            ),
            "{}",
            p.code()
        );
        // ключ франшизы в результатах поиска есть только у Shikimori
        assert_eq!(
            p.capabilities().franchise_in_search,
            p.code() == "shikimori",
            "{}",
            p.code()
        );
        if !matches!(
            p.code(),
            "shikimori" | "anilibria" | "annict" | "anilist" | "mal"
        ) {
            let err = p.franchise(call(), "1").await.unwrap_err();
            assert!(
                matches!(err, ProviderError::Unsupported(_)),
                "{}: {err}",
                p.code()
            );
        }
    }
    let shiki = reg.get("shikimori").unwrap();
    let fr = shiki.franchise(call(), "52299").await.unwrap();
    let ids: Vec<&str> = fr.members.iter().map(|m| m.external_id.as_str()).collect();
    assert_eq!(ids, ["51321", "52299", "58224", "59841", "58567", "64546"]);
    // «вес» источника: у основной серии он самый большой
    let main = fr.members.iter().max_by_key(|m| m.weight).unwrap();
    assert_eq!(main.external_id, "52299");
    assert!(
        mock.seen()
            .iter()
            .any(|s| s.path == "/api/animes/52299/franchise")
    );
}

#[tokio::test]
async fn a_franchise_of_an_unknown_title_is_not_found_and_garbage_is_a_bad_response() {
    let mock = Mock::start().await;
    mock.on("GET /api/animes/1/franchise", vec![Reply::status(404)])
        .on(
            "GET /api/animes/2/franchise",
            vec![Reply::json(r#"{"unexpected": true}"#)],
        )
        .on("GET /api/animes/3/franchise", vec![Reply::status(503)]);
    let reg = registry(&mock, "shikimori", &[], &prefix()).await;
    let p = reg.get("shikimori").unwrap();
    assert!(matches!(
        p.franchise(call(), "1").await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        p.franchise(call(), "2").await,
        Err(ProviderError::BadResponse(_))
    ));
    assert!(matches!(
        p.franchise(call(), "3").await,
        Err(ProviderError::Unavailable(_))
    ));
    // идентификатор не из цифр до источника не доходит
    assert!(p.franchise(call(), "../x").await.is_err());
    assert!(
        !mock.seen().iter().any(|s| s.path.contains("..")),
        "мусорный идентификатор не уходит в запрос"
    );
}

const LIBERTY_FRANCHISE: &str = include_str!("../fixtures/providers/anilibria_franchise.json");

#[tokio::test]
async fn anilibria_franchise_comes_in_watch_order_with_full_records_and_the_franchise_name() {
    let mock = Mock::start().await;
    mock.on(
        "GET /anime/franchises/release/9000",
        vec![Reply::json(LIBERTY_FRANCHISE)],
    )
    .on("GET /anime/franchises/release/1", vec![Reply::json("[]")])
    .on("GET /anime/franchises/release/2", vec![Reply::json("{}")]);
    let reg = registry(&mock, "anilibria", &[], &prefix()).await;
    let p = reg.get("anilibria").unwrap();
    let fr = p.franchise(call(), "9000").await.unwrap();
    assert_eq!(fr.name.as_deref(), Some("Истории монстров"));
    assert_eq!(
        fr.key.as_deref(),
        Some("00651e7c-edaa-46b8-a095-804cc428f69d"),
        "ключ франшизы — её uuid"
    );
    // порядок просмотра — по sort_order, а не в порядке ответа
    let ids: Vec<&str> = fr.members.iter().map(|m| m.external_id.as_str()).collect();
    assert_eq!(ids, ["8896", "8998", "9000", "6180"]);
    let rec: Vec<&str> = fr.records.iter().map(|t| t.external_id.as_str()).collect();
    assert_eq!(
        rec, ids,
        "полные записи уже в ответе: второй запрос не нужен"
    );
    assert!(
        fr.records
            .iter()
            .all(|t| t.provider == "anilibria" && !t.names.is_empty())
    );
    assert!(
        fr.records
            .iter()
            .any(|t| t.cross_id("mal") == Some("35247")),
        "перекрёстные id сохранены"
    );
    // у релиза без франшизы список пуст; нестандартный ответ — ошибка источника; мусорный id до источника не доходит
    assert!(p.franchise(call(), "1").await.unwrap().members.is_empty());
    assert!(matches!(
        p.franchise(call(), "2").await,
        Err(ProviderError::BadResponse(_))
    ));
    assert!(matches!(
        p.franchise(call(), "../x").await,
        Err(ProviderError::NotFound)
    ));
    let text = serde_json::to_string(&fr.records).unwrap().to_lowercase();
    assert!(!text.contains("hls") && !text.contains("torrent") && !text.contains("player"));
}

const ANNICT_FRANCHISE: &str = include_str!("../fixtures/providers/annict_franchise.json");

#[tokio::test]
async fn annict_franchise_is_read_from_graphql_series_with_the_token_and_the_working_edge_field() {
    let mock = Mock::start().await;
    mock.on("POST /graphql", vec![Reply::json(ANNICT_FRANCHISE)]);
    let reg = registry(&mock, "annict", &[], &prefix()).await;
    let p = reg.get("annict").unwrap();
    let fr = p.franchise(call(), "5056").await.unwrap();
    // порядок сезонов из ответа живого API; название серии — английское
    let ids: Vec<&str> = fr.members.iter().map(|m| m.external_id.as_str()).collect();
    assert_eq!(ids, ["5056", "5118", "5674", "8645", "17643", "8632"]);
    assert_eq!(fr.name.as_deref(), Some("Youjo Senki"));
    assert_eq!(fr.key.as_deref(), Some("444"), "ключ франшизы — id серии");
    assert!(fr.records.is_empty(), "записи берёт пакет REST, не GraphQL");
    // запрос: токен, граф серий, поле ребра `item` (документированное `node` у живого API отвечает 500), идентификатор из цифр
    let seen = mock.seen();
    let req = seen.iter().find(|s| s.path == "/graphql").unwrap();
    assert_eq!(
        req.headers
            .iter()
            .find(|(k, _)| k == "authorization")
            .map(|(_, v)| v.as_str()),
        Some("Bearer test-annict-token")
    );
    let body = req.body.clone();
    assert!(
        body.contains("seriesList")
            && body.contains("item {")
            && body.contains("annictIds: [5056]")
            && !body.contains("node {"),
        "{body}"
    );
    assert!(
        !body.contains("variables"),
        "с переменными живой сервер отвечает 500"
    );
}

#[tokio::test]
async fn annict_franchise_edge_cases_and_failures() {
    let mock = Mock::start().await;
    mock.on(
        "POST /graphql",
        vec![
            Reply::json(
                r#"{"data":{"searchWorks":{"nodes":[{"annictId":1,"seriesList":{"nodes":[]}}]}}}"#,
            ),
            Reply::json(r#"{"data":{"searchWorks":{"nodes":[]}}}"#),
            Reply::json(r#"{"errors":[{"message":"boom"}]}"#),
            Reply::status(500),
        ],
    );
    let reg = registry(&mock, "annict", &[], &prefix()).await;
    let p = reg.get("annict").unwrap();
    // у работы нет серии: пустой состав, не ошибка
    assert!(p.franchise(call(), "1").await.unwrap().members.is_empty());
    // работы нет у источника — «франшизы нет»; ошибки GraphQL — сбой ответа; 500 — недоступность источника
    assert!(matches!(
        p.franchise(call(), "2").await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        p.franchise(call(), "3").await,
        Err(ProviderError::BadResponse(_))
    ));
    assert!(matches!(
        p.franchise(call(), "4").await,
        Err(ProviderError::Unavailable(_))
    ));
    // идентификатор не из цифр до источника не доходит
    assert!(matches!(
        p.franchise(call(), "1) { x } #").await,
        Err(ProviderError::NotFound)
    ));
    assert_eq!(mock.seen().len(), 4);
}

// ---------- франшизы AniList ----------

const AL_FR1: &str = include_str!("../fixtures/providers/anilist_franchise_l1.json");
const AL_FR2: &str = include_str!("../fixtures/providers/anilist_franchise_l2.json");
const AL_FR3: &str = include_str!("../fixtures/providers/anilist_franchise_l3.json");

#[tokio::test]
async fn anilist_franchise_walks_the_relations_level_by_level_and_orders_by_release() {
    let mock = Mock::start().await;
    // три уровня обхода: сам тайтл → продолжение и сводка → следующий сезон без даты
    mock.on(
        "POST /",
        vec![
            Reply::json(AL_FR1),
            Reply::json(AL_FR2),
            Reply::json(AL_FR3),
        ],
    );
    let reg = registry(&mock, "anilist", &[], &prefix()).await;
    let p = reg.get("anilist").unwrap();
    let fr = p.franchise(call(), "151807").await.unwrap();
    // в порядке выхода (дата, затем id); у тайтла без даты место в конце; манга и связи не из франшизы не попали
    let ids: Vec<&str> = fr.members.iter().map(|m| m.external_id.as_str()).collect();
    assert_eq!(ids, ["151807", "184694", "176496", "213846"]);
    assert_eq!(
        fr.key.as_deref(),
        Some("151807"),
        "ключ — наименьший id франшизы"
    );
    // основная история — цепочка TV → TV → фильм по продолжениям; фильм-пересказ (184694, связь SUMMARY) побочный
    assert_eq!(
        fr.main.as_deref(),
        Some(
            [
                "151807".to_string(),
                "176496".to_string(),
                "213846".to_string()
            ]
            .as_slice()
        ),
        "{:?}",
        fr.main
    );
    assert!(
        fr.records.is_empty() && fr.name.is_none(),
        "записи берёт пакет по id, названия у франшизы нет"
    );
    // три пакетных запроса (по одному на уровень), а не по запросу на тайтл
    let seen = mock.seen();
    assert_eq!(seen.len(), 3, "{seen:?}");
    assert!(seen[0].body.contains("id_in") && seen[0].body.contains("151807"));
    assert!(seen[1].body.contains("176496") && seen[1].body.contains("184694"));
    // тот же ключ из любого тайтла франшизы
    let again = Mock::start().await;
    again.on(
        "POST /",
        vec![
            Reply::json(AL_FR2),
            Reply::json(AL_FR1),
            Reply::json(AL_FR3),
        ],
    );
    let reg2 = registry(&again, "anilist", &[], &prefix()).await;
    let fr2 = reg2
        .get("anilist")
        .unwrap()
        .franchise(call(), "176496")
        .await
        .unwrap();
    assert_eq!(fr2.key, fr.key);
}

#[tokio::test]
async fn anilist_franchise_edge_cases_stop_at_the_caps_and_report_failures() {
    use anime_api::services::providers::anilist::parse_relations;
    // манга, CHARACTER и OTHER не считаются; пустая дата — без времени
    let json: serde_json::Value = serde_json::from_str(
        r#"{"data":{"Page":{"media":[{"id":1,"startDate":{"year":null,"month":null,"day":null},"relations":{"edges":[
            {"relationType":"CHARACTER","node":{"id":2,"type":"ANIME"}},
            {"relationType":"OTHER","node":{"id":3,"type":"ANIME"}},
            {"relationType":"SEQUEL","node":{"id":4,"type":"MANGA"}},
            {"relationType":"SIDE_STORY","node":{"id":5,"type":"ANIME"}}]}}]}}}"#,
    )
    .unwrap();
    let nodes = parse_relations(&json).unwrap();
    assert_eq!(
        (nodes.len(), nodes[0].related.clone(), nodes[0].at),
        (1, vec![5], None)
    );
    assert!(parse_relations(&serde_json::json!({"data": {}})).is_err());
    // тайтла нет у источника — «франшизы нет»; мусорный id до источника не доходит; сбой источника — недоступность
    let mock = Mock::start().await;
    mock.on(
        "POST /",
        vec![
            Reply::json(r#"{"data":{"Page":{"media":[]}}}"#),
            Reply::status(500),
        ],
    );
    let reg = registry(&mock, "anilist", &[], &prefix()).await;
    let p = reg.get("anilist").unwrap();
    assert!(matches!(
        p.franchise(call(), "5").await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        p.franchise(call(), "6").await,
        Err(ProviderError::Unavailable(_))
    ));
    assert!(matches!(
        p.franchise(call(), "x; drop").await,
        Err(ProviderError::NotFound)
    ));
    assert_eq!(mock.seen().len(), 2);
}

// ---------- франшизы MyAnimeList (по документации API v2: живой проверки нет) ----------

const MAL_REL_52299: &str = include_str!("../fixtures/providers/mal_related_52299.json");
const MAL_REL_58567: &str = include_str!("../fixtures/providers/mal_related_58567.json");
const MAL_REL_59841: &str = include_str!("../fixtures/providers/mal_related_59841.json");

#[tokio::test]
async fn mal_franchise_walks_related_anime_with_the_client_id_and_orders_by_release() {
    let mock = Mock::start().await;
    mock.on("GET /anime/52299", vec![Reply::json(MAL_REL_52299)])
        .on("GET /anime/58567", vec![Reply::json(MAL_REL_58567)])
        .on("GET /anime/59841", vec![Reply::json(MAL_REL_59841)]);
    let reg = registry(&mock, "mal", &[], &prefix()).await;
    let p = reg.get("mal").unwrap();
    let fr = p.franchise(call(), "58567").await.unwrap();
    // связи character и other не сшивают франшизы; порядок — по дате выхода (у 59841 только год-месяц), ключ — наименьший id
    let ids: Vec<&str> = fr.members.iter().map(|m| m.external_id.as_str()).collect();
    assert_eq!(ids, ["52299", "59841", "58567"], "{ids:?}");
    assert_eq!(fr.key.as_deref(), Some("52299"));
    // основная история: сезоны 52299 и 58567 по `sequel`/`prequel`; 59841 связан как `parent_story` (пересказ) и в цепочку не входит
    assert_eq!(
        fr.main.as_deref(),
        Some(["52299".to_string(), "58567".to_string()].as_slice())
    );
    // по запросу на аниме, заголовок Client ID и нужные поля
    let seen = mock.seen();
    assert_eq!(seen.len(), 3, "{seen:?}");
    assert!(seen.iter().all(|s| {
        s.headers
            .iter()
            .any(|(k, v)| k == "x-mal-client-id" && v == "test-client-id")
    }));
    assert!(seen[0].query.contains("related_anime"), "{}", seen[0].query);
    // из любого участника тот же ключ
    let again = p.franchise(call(), "59841").await.unwrap();
    assert_eq!(again.key, fr.key);
}

#[tokio::test]
async fn mal_franchise_edge_cases() {
    use anime_api::services::providers::mal::parse_related;
    assert!(parse_related(&serde_json::json!({"title": "x"})).is_err());
    let one = parse_related(&serde_json::json!({"id": 5, "related_anime": []})).unwrap();
    assert_eq!((one.id, one.at, one.related.len()), (5, None, 0));
    let mock = Mock::start().await;
    mock.on("GET /anime/1", vec![Reply::status(404)])
        .on("GET /anime/2", vec![Reply::status(503)]);
    let reg = registry(&mock, "mal", &[], &prefix()).await;
    let p = reg.get("mal").unwrap();
    assert!(matches!(
        p.franchise(call(), "1").await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        p.franchise(call(), "2").await,
        Err(ProviderError::Unavailable(_))
    ));
    assert!(matches!(
        p.franchise(call(), "../x").await,
        Err(ProviderError::NotFound)
    ));
}

// ---------- основная история и побочные (Shikimori) ----------

const SHIKI_STORY: &str = include_str!("../fixtures/providers/shikimori_story.json");

#[tokio::test]
async fn shikimori_franchise_separates_the_main_story_by_sequel_chain_from_recap_special_and_promo()
{
    let mock = Mock::start().await;
    mock.on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(SHIKI_FRANCHISE)],
    )
    .on("POST /api/graphql", vec![Reply::json(SHIKI_STORY)]);
    let reg = registry(&mock, "shikimori", &[], &prefix()).await;
    let fr = reg
        .get("shikimori")
        .unwrap()
        .franchise(call(), "52299")
        .await
        .unwrap();
    // Solo Leveling: сезон 1 → сезон 2 → фильм-продолжение; фильм-пересказ ReAwakening, спешл «How to Get Stronger» и промо «Эхо» — побочные
    assert_eq!(
        fr.main.as_deref(),
        Some(
            [
                "52299".to_string(),
                "58567".to_string(),
                "64546".to_string()
            ]
            .as_slice()
        ),
        "{:?}",
        fr.main
    );
    // связи запрошены одним запросом GraphQL с видом и `relationKind`
    let seen = mock.seen();
    let q = seen.iter().find(|s| s.path == "/api/graphql").unwrap();
    assert!(
        q.body.contains("relationKind") && q.body.contains("kind"),
        "{}",
        q.body
    );
    // без связей (сбой запроса) состав всё равно отдаётся: правило по виду применит вызывающий
    let broken = Mock::start().await;
    broken
        .on(
            "GET /api/animes/52299/franchise",
            vec![Reply::json(SHIKI_FRANCHISE)],
        )
        .on("POST /api/graphql", vec![Reply::status(500)]);
    let reg2 = registry(&broken, "shikimori", &[], &prefix()).await;
    let fr2 = reg2
        .get("shikimori")
        .unwrap()
        .franchise(call(), "52299")
        .await
        .unwrap();
    assert!(fr2.main.is_none() && fr2.members.len() == 6);
}

#[sqlx::test]
async fn dub_history_fills_only_missing_episodes_and_unlocks_editorial(db: sqlx::PgPool) {
    use anime_api::{
        jobs::catalog::sync_dub_history,
        services::editorial::{EditorialGenerate, EditorialRubric, generate},
    };
    use chrono::{Duration as Days, Utc};
    let mock = Mock::start().await;
    let now = Utc::now();
    let data = serde_json::json!({"id":9600,"episodes":[
        {"ordinal":1,"published_at":now-Days::days(10)},
        {"ordinal":1,"published_at":now-Days::days(9)},
        {"ordinal":2,"published_at":now-Days::days(5)},
        {"ordinal":3,"published_at":now-Days::days(3)},
        {"ordinal":1.5,"published_at":now},
        {"ordinal":4,"published_at":now},
        {"ordinal":2,"published_at":now-Days::days(500)}
    ]});
    let path = "GET /anime/releases/9600";
    mock.on(path, vec![Reply::json(&data.to_string())]);
    let reg = registry(&mock, "anilibria", &[], &prefix()).await;
    sqlx::query("insert into catalog.titles (shikimori_id,name_orig,release_status,episodes_total,synced_at,is_hidden,aired_on)
        values (100,'Binge','released',3,now(),false,null),(101,'Hidden','released',3,now(),true,current_date)")
        .execute(&db).await.unwrap();
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,external_id)
        select id,'anilibria',(shikimori_id+9500)::text from catalog.titles where shikimori_id in (100,101)")
        .execute(&db).await.unwrap();
    sqlx::query("insert into catalog.schedule_events(title_id,provider,kind,episode,at)
        select id,'anilibria','dub_ru',3,now()-interval '1 day' from catalog.titles where shikimori_id=100")
        .execute(&db).await.unwrap();
    let (a, b) = tokio::join!(sync_dub_history(&db, &reg), sync_dub_history(&db, &reg));
    assert_eq!(a.unwrap() + b.unwrap(), 2);
    assert_eq!(mock.seen().len(), 1);
    assert_eq!(mock.count(path), 1);
    assert_eq!(
        mock.seen()[0].query.replace("%2C", ","),
        "include=id,episodes.ordinal,episodes.published_at"
    );
    let ages: Vec<i32> = sqlx::query_scalar(
        "select extract(day from now()-at)::int from catalog.schedule_events
         where provider='anilibria' order by episode",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(ages, [10, 5, 1]);
    sqlx::query("update catalog.title_external_ids set dub_history_after=null")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(sync_dub_history(&db, &reg).await.unwrap(), 0);
    assert_eq!(mock.seen().len(), 1);
    generate(
        &db,
        EditorialRubric::Binge,
        "test",
        EditorialGenerate {
            test: false,
            day: None,
            now: false,
        },
        Some(-123),
    )
    .await
    .unwrap();
}

#[sqlx::test]
async fn dub_history_retries_incomplete_seasons_without_guessing(db: sqlx::PgPool) {
    use anime_api::jobs::catalog::sync_dub_history;
    let mock = Mock::start().await;
    let path = "GET /anime/releases/9700";
    mock.on(
        path,
        vec![
            Reply::status(503),
            Reply::json(r#"{"id":9701,"episodes":[]}"#),
            Reply::json(
                &serde_json::json!({"id":9700,"episodes":[
                    {"ordinal":1,"published_at":chrono::Utc::now()+chrono::Duration::days(1)},
                    {"ordinal":2,"published_at":"invalid"},
                    {"ordinal":3,"published_at":chrono::Utc::now()}
                ]})
                .to_string(),
            ),
        ],
    );
    let reg = registry(
        &mock,
        "anilibria",
        &[("PROVIDER_BREAKER_FAILURES", "10")],
        &prefix(),
    )
    .await;
    sqlx::query("insert into catalog.titles(shikimori_id,name_orig,release_status,episodes_total,synced_at,aired_on)
        values(200,'Incomplete','released',3,now(),current_date)").execute(&db).await.unwrap();
    sqlx::query(
        "insert into catalog.title_external_ids(title_id,provider,external_id)
        select id,'anilibria','9700' from catalog.titles where shikimori_id=200",
    )
    .execute(&db)
    .await
    .unwrap();
    for (i, expected) in [0, 0, 1].into_iter().enumerate() {
        sqlx::query(
            "update catalog.title_external_ids set dub_history_after=now()-interval '1 minute'",
        )
        .execute(&db)
        .await
        .unwrap();
        assert_eq!(sync_dub_history(&db, &reg).await.unwrap(), expected);
        assert_eq!(sync_dub_history(&db, &reg).await.unwrap(), 0);
        assert_eq!(mock.count(path), i + 1);
    }
}
