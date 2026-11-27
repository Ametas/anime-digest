//! Контрактные тесты источников: адаптеры, шлюз (лимитер, выключатель, повторы), реестр. В CI реальной сети нет:
//! вместо источников локальный HTTP-сервер с записанными ответами (`tests/fixtures/providers`) и настоящий Redis.
//! Нужен TEST_REDIS_URL.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anime_api::services::providers::{
    BreakerState, Call, Class, Gate, GateConfig, ProviderError, ProviderLimiter, ProvidersConfig,
    Rates, Registry,
};
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::State,
    http::{HeaderValue, Request, StatusCode},
    response::Response,
};
use redis::aio::ConnectionManager;
use uuid::Uuid;

const SHIKI_SEARCH: &str = include_str!("fixtures/providers/shikimori_search.json");
const ANILIST_SEARCH: &str = include_str!("fixtures/providers/anilist_search.json");
const ANILIST_AIRING: &str = include_str!("fixtures/providers/anilist_airing.json");
const MAL_SEARCH: &str = include_str!("fixtures/providers/mal_search.json");
const MAL_LIST: &str = include_str!("fixtures/providers/mal_user_list.json");
const LIBERTY_SEARCH: &str = include_str!("fixtures/providers/anilibria_search.json");
const LIBERTY_LATEST: &str = include_str!("fixtures/providers/anilibria_latest.json");

// ---------- сервер-заглушка источника ----------

#[derive(Clone)]
struct Reply {
    status: u16,
    body: String,
    content_type: &'static str,
    retry_after: Option<u32>,
    delay: Duration,
}

impl Reply {
    fn json(body: &str) -> Self {
        Self {
            status: 200,
            body: body.into(),
            content_type: "application/json",
            retry_after: None,
            delay: Duration::ZERO,
        }
    }
    fn status(status: u16) -> Self {
        Self {
            status,
            body: "{}".into(),
            content_type: "application/json",
            retry_after: None,
            delay: Duration::ZERO,
        }
    }
    fn html() -> Self {
        Self {
            status: 200,
            body: "<html>ddos-guard check</html>".into(),
            content_type: "text/html",
            retry_after: None,
            delay: Duration::ZERO,
        }
    }
    fn too_many(retry_after: u32) -> Self {
        Self {
            status: 429,
            retry_after: Some(retry_after),
            ..Self::status(429)
        }
    }
    fn slow(mut self, d: Duration) -> Self {
        self.delay = d;
        self
    }
}

#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    query: String,
    body: String,
    headers: Vec<(String, String)>,
}

struct Route {
    pattern: String,
    replies: VecDeque<Reply>,
    last: Reply,
}

#[derive(Default)]
struct Inner {
    routes: Mutex<Vec<Route>>,
    seen: Mutex<Vec<Seen>>,
}

struct Mock {
    inner: Arc<Inner>,
    url: String,
}

impl Mock {
    async fn start() -> Self {
        let inner = Arc::new(Inner::default());
        let app = Router::new().fallback(handler).with_state(inner.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { inner, url }
    }

    /// Ответы по порядку для запросов, чья строка «МЕТОД путь» содержит `pattern`; последний ответ повторяется.
    fn on(&self, pattern: &str, replies: Vec<Reply>) -> &Self {
        let last = replies.last().cloned().expect("at least one reply");
        self.inner.routes.lock().unwrap().push(Route {
            pattern: pattern.into(),
            replies: replies.into(),
            last,
        });
        self
    }

    fn seen(&self) -> Vec<Seen> {
        self.inner.seen.lock().unwrap().clone()
    }

    fn count(&self, pattern: &str) -> usize {
        self.seen()
            .iter()
            .filter(|s| format!("{} {}", s.method, s.path).contains(pattern))
            .count()
    }
}

async fn handler(State(inner): State<Arc<Inner>>, req: Request<Body>) -> Response {
    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, 1 << 20).await.unwrap_or_default();
    let key = format!("{} {}", parts.method, parts.uri.path());
    inner.seen.lock().unwrap().push(Seen {
        method: parts.method.to_string(),
        path: parts.uri.path().to_string(),
        query: parts.uri.query().unwrap_or("").to_string(),
        body: String::from_utf8_lossy(&bytes).to_string(),
        headers: parts
            .headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
            .collect(),
    });
    let reply = {
        let mut routes = inner.routes.lock().unwrap();
        routes
            .iter_mut()
            .find(|r| key.contains(&r.pattern))
            .map(|r| r.replies.pop_front().unwrap_or_else(|| r.last.clone()))
    };
    let Some(reply) = reply else {
        return Response::builder()
            .status(404)
            .body(Body::from("{}"))
            .unwrap();
    };
    if !reply.delay.is_zero() {
        tokio::time::sleep(reply.delay).await;
    }
    let mut builder = Response::builder()
        .status(StatusCode::from_u16(reply.status).unwrap())
        .header("content-type", reply.content_type);
    if let Some(ra) = reply.retry_after {
        builder = builder.header(
            "retry-after",
            HeaderValue::from_str(&ra.to_string()).unwrap(),
        );
    }
    builder.body(Body::from(reply.body)).unwrap()
}

// ---------- окружение ----------

async fn redis() -> ConnectionManager {
    let url = std::env::var("TEST_REDIS_URL").expect("TEST_REDIS_URL is required");
    ConnectionManager::new(redis::Client::open(url).unwrap())
        .await
        .unwrap()
}

fn prefix() -> String {
    format!("provtest:{}:", Uuid::new_v4().simple())
}

/// Конфигурация: все четыре источника смотрят на один сервер-заглушку; лимиты — на пределе допустимого, выключатель короткий.
fn config(mock: &Mock, enabled: &str, extra: &[(&str, &str)]) -> ProvidersConfig {
    let mut vars: Vec<(String, String)> = vec![
        ("CATALOG_PROVIDERS".into(), enabled.into()),
        ("SHIKIMORI_BASE_URL".into(), mock.url.clone()),
        ("ANILIST_BASE_URL".into(), mock.url.clone()),
        ("MAL_BASE_URL".into(), mock.url.clone()),
        ("ANILIBRIA_BASE_URL".into(), mock.url.clone()),
        ("MAL_CLIENT_ID".into(), "test-client-id".into()),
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

async fn registry(mock: &Mock, enabled: &str, extra: &[(&str, &str)], prefix: &str) -> Registry {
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
async fn background_requests_are_retried_with_backoff_but_interactive_ones_are_not() {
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
    let p = reg.get("anilibria").unwrap();
    // интерактивный запрос: одна попытка
    let started = Instant::now();
    let err = p
        .search(
            Call {
                class: Class::Api,
                wait: Duration::from_secs(1),
            },
            "x",
            3,
        )
        .await
        .unwrap_err();
    assert!(matches!(err, ProviderError::Unavailable(_)));
    assert_eq!(mock.count("GET /app/search/releases"), 1);
    assert!(started.elapsed() < Duration::from_millis(400));
    // фоновый: ещё одна неудача и успех на третьей попытке
    let page = p.search(call(), "x", 3).await.unwrap();
    assert_eq!(page.items.len(), 2);
    assert_eq!(mock.count("GET /app/search/releases"), 3);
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
    // второй запрос с censored=true: чего в нём нет, то 18+ (здесь мок отдаёт тот же список, поэтому все «не взрослые»)
    assert!(shiki.items.iter().all(|e| e.adult == Some(false)));
    assert_eq!(
        mock.seen()
            .iter()
            .filter(|s| s.path == "/api/users/1/anime_rates")
            .count(),
        2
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
    let all = ["shikimori", "anilist", "mal", "anilibria"];
    for mask in 0..16u32 {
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
    assert_eq!(health.len(), 4);
    assert!(health.iter().all(|h| !h.enabled && h.health.is_none()));
}

#[tokio::test]
async fn unsupported_capabilities_are_reported_not_guessed() {
    let mock = Mock::start().await;
    let reg = registry(&mock, "shikimori,anilist,mal,anilibria", &[], &prefix()).await;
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
