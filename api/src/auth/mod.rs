//! Авторизация и контекст запроса.
//!
//! * сервис → API: заголовок `X-Service-Token`; у каждого токена своё имя и набор прав ([`Scope`]);
//! * бот действует от имени пользователя: `X-On-Behalf-Of` = Telegram id, дальше везде [`AuthContext`];
//! * вход пользователя с сайта (JWT / Telegram Login) — заглушка в [`web`]; [`Origin`] допускает второй способ.

mod context;
pub mod web;

use std::sync::Arc;

use anyhow::{Result, bail};
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use subtle::ConstantTimeEq;

pub use context::{AuthContext, Origin};

use crate::{error::ApiError, state::AppState};

pub const SERVICE_TOKEN_HEADER: &str = "x-service-token";
pub const ON_BEHALF_OF_HEADER: &str = "x-on-behalf-of";
pub const REFERRAL_CODE_HEADER: &str = "x-referral-code";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    /// Обычный бот: только свои пользовательские эндпоинты.
    Bot,
    /// Платёжные эндпоинты (только бот-хаб).
    Payments,
    /// Заготовка под админку.
    Admin,
    /// Вердикты по сайтам из ссылок «где смотрел» (только бот модерации).
    Moderation,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Bot => "bot",
            Scope::Payments => "payments",
            Scope::Admin => "admin",
            Scope::Moderation => "moderation",
        }
    }

    pub fn parse_list(list: &str) -> Result<Vec<Scope>> {
        list.split(',')
            .map(|s| match s.trim() {
                "bot" => Ok(Scope::Bot),
                "payments" => Ok(Scope::Payments),
                "admin" => Ok(Scope::Admin),
                "moderation" => Ok(Scope::Moderation),
                other => {
                    bail!("unknown scope {other:?} (allowed: bot, payments, admin, moderation)")
                }
            })
            .collect()
    }
}

/// Аутентифицированный вызывающий сервис.
#[derive(Debug, Clone)]
pub struct Principal {
    /// Имя токена в нижнем регистре: для ботов совпадает с `bot_code`, для админских — `admin:<имя>`.
    pub name: String,
    pub scopes: Vec<Scope>,
}

impl Principal {
    pub fn has(&self, scope: Scope) -> bool {
        self.scopes.contains(&scope)
    }
}

#[derive(Debug, Clone)]
struct Entry {
    principal: Principal,
    token: String,
}

/// Реестр токенов.
#[derive(Debug, Clone, Default)]
pub struct Principals(Arc<Vec<Entry>>);

impl Principals {
    pub fn add(&mut self, name: String, token: String, scopes: Vec<Scope>) {
        Arc::make_mut(&mut self.0).push(Entry {
            principal: Principal { name, scopes },
            token,
        });
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Один токен — один сервис, иначе по токену нельзя понять, кто вызывает.
    pub fn ensure_distinct_tokens(&self) -> Result<()> {
        for (i, a) in self.0.iter().enumerate() {
            if self.0[i + 1..].iter().any(|b| a.token == b.token) {
                bail!(
                    "service {:?} shares its token with another service",
                    a.principal.name
                );
            }
        }
        Ok(())
    }

    /// Поиск по токену. Сравнение за постоянное время, без раннего выхода.
    pub fn authenticate(&self, token: &str) -> Option<&Principal> {
        let mut found = None;
        for entry in self.0.iter() {
            if bool::from(entry.token.as_bytes().ct_eq(token.as_bytes())) {
                found = Some(&entry.principal);
            }
        }
        found
    }
}

/// Middleware: пропускает запрос только с валидным `X-Service-Token`, считает лимит запросов на токен.
pub async fn authenticate(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = req
        .headers()
        .get(SERVICE_TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or(ApiError::Unauthorized)?;
    let principal = state
        .config
        .principals
        .authenticate(token)
        .cloned()
        .ok_or(ApiError::Unauthorized)?;
    tracing::Span::current().record("service", principal.name.as_str());
    state
        .limiter
        .check("token", &principal.name, state.config.rate.token_per_min)
        .await?;
    req.extensions_mut().insert(principal);
    Ok(next.run(req).await)
}

/// Guard для группы маршрутов: нужен scope, иначе 403.
pub async fn require_scope(
    State(scope): State<Scope>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let principal = req
        .extensions()
        .get::<Principal>()
        .ok_or(ApiError::Unauthorized)?;
    if !principal.has(scope) {
        return Err(ApiError::Forbidden(format!(
            "scope `{}` is required",
            scope.as_str()
        )));
    }
    Ok(next.run(req).await)
}
