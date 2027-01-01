//! Каркас интеграционных тестов хаба: приложение целиком (роутер, конфиг, Postgres, Redis).
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL; изоляция в Redis — префиксы ключей и имена стримов на каждый тест.
#![allow(dead_code)]

use std::sync::Arc;

use anime_api::{
    config::Config,
    http::rate_limit::RateLimiter,
    routes,
    services::{
        payload::{InvoicePayload, Kind},
        providers::{Registry, shikimori as shikimori_provider},
    },
    state::AppState,
};
use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header::HeaderMap},
};
use redis::aio::ConnectionManager;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub mod admin_rig;
pub mod admin_session;
pub mod authenticator;
pub mod commands;
pub mod mock;
pub mod shiki;
pub mod tags;

pub const SECRET: &str = "test-secret-test-secret-test-secret-123";
pub const TOK_DIARY: &str = "tok-diary";
pub const TOK_SUBS: &str = "tok-subs";
pub const TOK_HUB: &str = "tok-hub";
pub const TOK_ADMIN: &str = "tok-admin";
pub const TOK_MODERATION: &str = "tok-moderation";

pub struct TestApp {
    pub router: Router,
    pub pool: PgPool,
    pub redis: ConnectionManager,
    pub config: Arc<Config>,
    pub providers: Registry,
    /// Префикс доменных стримов этого теста.
    pub stream_prefix: String,
}

pub struct Resp {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

impl Resp {
    pub fn code(&self) -> &str {
        self.body["code"].as_str().unwrap_or("")
    }
}

pub fn base_vars(unique: &str) -> Vec<(String, String)> {
    let redis_url =
        std::env::var("TEST_REDIS_URL").expect("TEST_REDIS_URL is required for db-tests");
    [
        ("DATABASE_URL", "postgres://unused".to_string()),
        ("REDIS_URL", redis_url),
        ("SERVICE_TOKEN_DIARY", TOK_DIARY.to_string()),
        ("SERVICE_TOKEN_SUBS", TOK_SUBS.to_string()),
        ("SERVICE_TOKEN_HUB", TOK_HUB.to_string()),
        ("SERVICE_TOKEN_MODERATION", TOK_MODERATION.to_string()),
        ("ADMIN_TOKEN_OPS", TOK_ADMIN.to_string()),
        ("PAYMENT_PAYLOAD_SECRET", SECRET.to_string()),
        ("RATE_LIMIT_PREFIX", format!("{unique}:")),
        ("EVENTS_STREAM_PREFIX", format!("ev-{unique}")),
        ("EVENTS_STREAM", format!("legacy-{unique}")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

impl TestApp {
    /// Копия для параллельных задач: роутер и пул клонируются дёшево, состояние общее.
    pub fn clone_for_tasks(&self) -> Self {
        Self {
            router: self.router.clone(),
            pool: self.pool.clone(),
            redis: self.redis.clone(),
            config: self.config.clone(),
            providers: self.providers.clone(),
            stream_prefix: self.stream_prefix.clone(),
        }
    }

    pub async fn new(pool: PgPool) -> Self {
        Self::with_vars(pool, &[]).await
    }

    /// Приложение с настоящим клиентом Shikimori, направленным на мок; лимиты верхние из допустимых (тесты не ждут лимитер).
    pub async fn with_shiki(pool: PgPool, mock: &shiki::MockShiki) -> Self {
        Self::with_vars(
            pool,
            &[
                ("SHIKIMORI_BASE_URL", mock.url.as_str()),
                ("SHIKIMORI_RPS", "5"),
                ("SHIKIMORI_RPM_WORKER", "90"),
                ("SHIKIMORI_RPM_API", "90"),
                // тесты запасного поиска проверяют прежнее поведение; по умолчанию оно выключено
                ("CATALOG_REMOTE_FILL", "true"),
            ],
        )
        .await
    }

    /// Кладёт тайтл в каталог тем же кодом, что и воркер (разбор записи Shikimori, приём в каталог). Возвращает id тайтла.
    pub async fn seed(&self, f: &shiki::Fixture) -> i64 {
        let base = self
            .providers
            .config()
            .settings("shikimori")
            .unwrap()
            .base_url
            .clone();
        let rec = shikimori_provider::parse_title(&f.graphql_json(), &base).unwrap();
        let enabled = |p: &str| self.providers.is_enabled(p);
        anime_api::services::catalog::ingest::ingest_title(
            &self.pool,
            self.providers.config(),
            &enabled,
            &rec,
        )
        .await
        .unwrap()
        .title_id()
        .expect("seeded title must be linked")
    }

    /// `extra` перекрывает переменные окружения (например, `BILLING_MODE`, `REFERRAL_REWARD_ENABLED`).
    pub async fn with_vars(pool: PgPool, extra: &[(&str, &str)]) -> Self {
        let unique = Uuid::new_v4().simple().to_string();
        let mut vars = base_vars(&unique);
        for (k, v) in extra {
            vars.retain(|(key, _)| key != k);
            vars.push((k.to_string(), v.to_string()));
        }
        let config = Arc::new(Config::from_vars(vars).expect("test config"));
        let client = redis::Client::open(config.redis_url.as_str()).unwrap();
        let redis = ConnectionManager::new(client).await.unwrap();
        let limiter = RateLimiter::new(redis.clone(), config.rate.prefix.clone());
        let providers =
            Registry::build(config.providers.clone(), redis.clone(), &config.rate.prefix).unwrap();
        let state = AppState {
            db: pool.clone(),
            redis: redis.clone(),
            config: config.clone(),
            limiter,
            providers: providers.clone(),
            llm: anime_api::services::llm::Llm::new(config.llm.clone())
                .with_meter(anime_api::services::llm::usage::meter(pool.clone())),
            public_cache: Default::default(),
            recommend_cache: Default::default(),
        };
        Self {
            router: routes::router_with(state, anime_publisher::routes::routes()),
            pool,
            redis,
            stream_prefix: config.stream_prefix.clone(),
            providers,
            config,
        }
    }

    pub async fn call(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        on_behalf: Option<i64>,
        body: Option<Value>,
    ) -> Resp {
        self.call_with(method, path, token, on_behalf, body, &[])
            .await
    }

    pub async fn call_with(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        on_behalf: Option<i64>,
        body: Option<Value>,
        extra: &[(&str, &str)],
    ) -> Resp {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(t) = token {
            builder = builder.header("x-service-token", t);
        }
        if let Some(u) = on_behalf {
            builder = builder.header("x-on-behalf-of", u.to_string());
        }
        for (k, v) in extra {
            builder = builder.header(*k, *v);
        }
        let request = match body {
            Some(b) => builder
                .header("content-type", "application/json")
                .body(Body::from(b.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Resp {
            status: parts.status,
            headers: parts.headers,
            body,
        }
    }

    /// POST с сырым телом (загрузка файла).
    /// Запрос с телом-файлом и ответ как есть (байты): загрузка файлов и ответы не в JSON.
    pub async fn raw(
        &self,
        method: Method,
        path: &str,
        token: &str,
        user: Option<i64>,
        body: Vec<u8>,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("x-service-token", token)
            .header("content-type", "application/octet-stream");
        if let Some(user) = user {
            request = request.header("x-on-behalf-of", user.to_string());
        }
        let response = self
            .router
            .clone()
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        (
            parts.status,
            parts.headers,
            axum::body::to_bytes(body, usize::MAX)
                .await
                .unwrap()
                .to_vec(),
        )
    }

    pub async fn post_raw(&self, path: &str, token: &str, user: i64, body: Vec<u8>) -> Resp {
        let request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header("x-service-token", token)
            .header("x-on-behalf-of", user.to_string())
            .header("content-type", "application/octet-stream")
            .body(Body::from(body))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        Resp {
            status: parts.status,
            headers: parts.headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    pub async fn get(&self, path: &str, token: &str, user: i64) -> Resp {
        self.call(Method::GET, path, Some(token), Some(user), None)
            .await
    }

    pub async fn post(&self, path: &str, token: &str, user: i64, body: Value) -> Resp {
        self.call(Method::POST, path, Some(token), Some(user), Some(body))
            .await
    }

    pub async fn delete(&self, path: &str, token: &str, user: i64) -> Resp {
        self.call(Method::DELETE, path, Some(token), Some(user), None)
            .await
    }

    pub async fn put(&self, path: &str, token: &str, user: i64, body: Value) -> Resp {
        self.call(Method::PUT, path, Some(token), Some(user), Some(body))
            .await
    }

    /// Внутренний id пользователя по Telegram id (создаёт, если ещё нет).
    pub async fn user_id(&self, telegram_id: i64) -> i64 {
        let r = self.get("/v1/me", TOK_DIARY, telegram_id).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["user_id"].as_i64().unwrap()
    }

    pub async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&self.pool).await.unwrap()
    }

    pub async fn events(&self, topic: &str) -> i64 {
        sqlx::query_scalar("select count(*) from hub.outbox where topic = $1")
            .bind(topic)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    pub async fn plan_of(&self, telegram_id: i64) -> String {
        let r = self
            .get("/v1/me/entitlements", TOK_DIARY, telegram_id)
            .await;
        r.body["plan"]["code"].as_str().unwrap().to_string()
    }

    /// Выдаёт Pro на `days` дней через админский эндпоинт.
    pub async fn grant_pro(&self, telegram_id: i64, days: i64) -> Resp {
        self.call(
            Method::POST,
            &format!("/v1/admin/users/{telegram_id}/subscriptions"),
            Some(TOK_ADMIN),
            None,
            Some(json!({ "plan_code": "pro", "days": days, "reason": "test" })),
        )
        .await
    }

    // ---------- платежи ----------

    pub async fn invoice(&self, user: i64, plan: &str) -> Resp {
        self.post(
            "/v1/payments/invoices",
            TOK_HUB,
            user,
            json!({ "plan_code": plan }),
        )
        .await
    }

    pub async fn pay(&self, user: i64, payload: &str, charge: &str, flags: Flags) -> Resp {
        let mut body = json!({
            "invoice_payload": payload,
            "currency": "XTR",
            "total_amount": 299,
            "telegram_payment_charge_id": charge,
            "provider_payment_charge_id": format!("prov-{charge}"),
        });
        if flags.first {
            body["is_first_recurring"] = json!(true);
            body["is_recurring"] = json!(true);
        } else if flags.renewal {
            body["is_recurring"] = json!(true);
        }
        if let Some(exp) = flags.expiration {
            body["subscription_expiration_date"] = json!(exp);
        }
        self.post("/v1/payments/successful", TOK_HUB, user, body)
            .await
    }

    /// Счёт + первый платёж подписки одним вызовом; возвращает (payload, ответ платежа).
    pub async fn buy_subscription(&self, user: i64, charge: &str) -> (String, Resp) {
        let inv = self.invoice(user, "pro").await;
        assert_eq!(inv.status, StatusCode::OK, "{:?}", inv.body);
        let payload = inv.body["payload"].as_str().unwrap().to_string();
        let expiry = chrono::Utc::now().timestamp() + 30 * 86400;
        let paid = self
            .pay(
                user,
                &payload,
                charge,
                Flags {
                    first: true,
                    expiration: Some(expiry),
                    ..Flags::default()
                },
            )
            .await;
        (payload, paid)
    }

    pub fn sign(&self, kind: Kind, user_id: i64, plan: &str, amount: i64, exp: i64) -> String {
        InvoicePayload {
            kind,
            user_id,
            plan: plan.into(),
            amount,
            exp,
        }
        .encode(&self.config.payload_secret)
    }
}

#[derive(Default, Clone, Copy)]
pub struct Flags {
    pub first: bool,
    pub renewal: bool,
    pub expiration: Option<i64>,
}

pub const COVER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it/common/digest-cover");

pub async fn prepare_digest(pool: &sqlx::PgPool) {
    use anime_api::services::llm::{Llm, LlmConfig};
    use anime_publisher::services::channel_digest::prepare_one;
    let client = Llm::new(LlmConfig::from_vars(&|_| None).unwrap());
    assert!(prepare_one(pool, &client, COVER, None).await.unwrap());
}
