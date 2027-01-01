//! Авторизация и контекст запроса.
//!
//! * сервис → API: заголовок `X-Service-Token`; у каждого токена своё имя и набор прав ([`Scope`]);
//! * бот действует от имени пользователя: `X-On-Behalf-Of` = Telegram id, дальше везде [`AuthContext`];
//! * вход пользователя с сайта: виджет Telegram Login ([`telegram_login`]) → серверная сессия в Redis ([`session`]) →
//!   cookie `__Host-session`; запрос по cookie получает принципала [`Scope::Web`], остальной код видит тот же [`AuthContext`]
//!   (`origin = Origin::Web`). Подробности про cookie и CSRF — в [`web`];
//! * администратор на том же сайте: после входа «повышает» сессию (passkey, [`webauthn`]) до админской cookie `__Host-admin`;
//!   по ней доступны только пути `/v1/admin/*` (принципал со scope `admin`).

mod admin_audit;
mod context;
pub mod init_data;
pub mod oauth;
pub mod session;
pub mod telegram_login;
pub mod web;
pub mod webauthn;

use std::sync::Arc;

use anyhow::{Result, bail};
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use serde::Serialize;
use subtle::ConstantTimeEq;
use utoipa::ToSchema;

pub use context::{AuthContext, Origin};

pub use admin_audit::{AuditContext, admin_audit, current as audit_context, with_audit_context};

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
    /// Обращения в поддержку (только бот-хаб).
    Support,
    /// Пользователь сайта по серверной сессии. Сервисным токенам не выдаётся (в [`Scope::parse_list`] его нет):
    /// доступны только пользовательские маршруты, платежей, админки и модерации у такого принципала нет.
    Web,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Bot => "bot",
            Scope::Payments => "payments",
            Scope::Admin => "admin",
            Scope::Moderation => "moderation",
            Scope::Support => "support",
            Scope::Web => "web",
        }
    }

    pub fn parse_list(list: &str) -> Result<Vec<Scope>> {
        list.split(',')
            .map(|s| match s.trim() {
                "bot" => Ok(Scope::Bot),
                "payments" => Ok(Scope::Payments),
                "admin" => Ok(Scope::Admin),
                "moderation" => Ok(Scope::Moderation),
                "support" => Ok(Scope::Support),
                other => {
                    bail!("unknown scope {other:?} (allowed: bot, payments, admin, moderation, support)")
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

/// Пользователь сайта, найденный по сессии. Кладётся в расширения запроса вместе с принципалом `web`.
#[derive(Debug, Clone, Copy)]
pub struct WebUser {
    pub user_id: i64,
    /// Нет — Telegram не привязан.
    pub telegram_id: Option<i64>,
}

/// Имя принципала сессии сайта; ботом не является и в реестре ботов не значится.
pub const WEB_PRINCIPAL: &str = "web";

/// Администратор, найденный по админской сессии (cookie `__Host-admin`). Принципал у него только со scope `admin`:
/// пользовательские маршруты, платежи и модерация ему недоступны.
#[derive(Debug, Clone, Copy)]
pub struct AdminUser {
    pub telegram_id: i64,
}

/// Состояние админского доступа у вошедшего на сайт администратора.
#[derive(Debug, Serialize, ToSchema)]
pub struct AdminStatus {
    /// Сколько passkey зарегистрировано: с ключами сайт предлагает второй способ входа (passkey) рядом с подтверждением сессией.
    pub passkeys: i64,
    /// Уже есть действующая админская сессия.
    pub elevated: bool,
}

/// Имя принципала админской сессии: `admin:tg<id>` (так же имена админских токенов, что видно в аудите).
pub fn admin_principal_name(telegram_id: i64) -> String {
    format!("admin:tg{telegram_id}")
}

/// Путь админского API (внутри `/v1` путь приходит без префикса, в тестах и при прямом вызове — с ним).
fn is_admin_path(path: &str) -> bool {
    let path = path.strip_prefix("/v1").unwrap_or(path);
    path == "/admin" || path.starts_with("/admin/")
}

/// Принципал из админской cookie: изменяющие запросы проходят проверку CSRF.
async fn admin_principal(
    state: &AppState,
    req: &mut Request,
    token: String,
) -> Result<Principal, ApiError> {
    web::check_csrf(req.method(), req.headers())?;
    let session = state
        .admin_sessions()
        .resolve(&token)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    let telegram_id = session.telegram_id.ok_or(ApiError::Unauthorized)?;
    req.extensions_mut().insert(AdminUser { telegram_id });
    Ok(Principal {
        name: admin_principal_name(telegram_id),
        scopes: vec![Scope::Admin],
    })
}

/// Принципал из cookie сессии: `None`, если cookie нет. Изменяющие запросы проходят проверку CSRF.
async fn web_principal(state: &AppState, req: &mut Request) -> Result<Principal, ApiError> {
    let token = web::cookie_value(req.headers(), web::SESSION_COOKIE)
        .map(str::to_owned)
        .ok_or(ApiError::Unauthorized)?;
    web::check_csrf(req.method(), req.headers())?;
    let session = state
        .sessions()
        .resolve(&token)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    req.extensions_mut().insert(WebUser {
        user_id: session.user_id,
        telegram_id: session.telegram_id,
    });
    Ok(Principal {
        name: WEB_PRINCIPAL.to_string(),
        scopes: vec![Scope::Web],
    })
}

/// Middleware: пропускает запрос с валидным `X-Service-Token` (бот, платежи, админка) либо с действующей
/// сессией сайта (cookie). Токен сервиса важнее cookie. Лимит «на токен» считается только для сервисов:
/// у сайта лимит на пользователя, его считает [`AuthContext`].
pub async fn authenticate(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let service_token = req
        .headers()
        .get(SERVICE_TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let principal = match service_token {
        Some(token) => {
            let principal = state
                .config
                .principals
                .authenticate(&token)
                .cloned()
                .ok_or(ApiError::Unauthorized)?;
            state
                .limiter
                .check("token", &principal.name, state.config.rate.token_per_min)
                .await?;
            principal
        }
        // Сайт и админка на одном хосте: у браузера могут быть обе cookie, поэтому сессию выбирает путь, а не наличие cookie.
        None if is_admin_path(req.uri().path()) => {
            let token = web::cookie_value(req.headers(), web::ADMIN_COOKIE)
                .map(str::to_owned)
                .ok_or(ApiError::Unauthorized)?;
            admin_principal(&state, &mut req, token).await?
        }
        None => web_principal(&state, &mut req).await?,
    };
    tracing::Span::current().record("service", principal.name.as_str());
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

/// Guard для пользовательских маршрутов: их вызывает бот от имени пользователя или сам пользователь по сессии сайта.
pub async fn require_user(req: Request, next: Next) -> Result<Response, ApiError> {
    let principal = req
        .extensions()
        .get::<Principal>()
        .ok_or(ApiError::Unauthorized)?;
    if !(principal.has(Scope::Bot) || principal.has(Scope::Web)) {
        return Err(ApiError::Forbidden("scope `bot` is required".into()));
    }
    Ok(next.run(req).await)
}
