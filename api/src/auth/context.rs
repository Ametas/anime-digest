use axum::{extract::FromRequestParts, http::request::Parts};

use super::{ON_BEHALF_OF_HEADER, Principal, REFERRAL_CODE_HEADER, Scope, WEB_PRINCIPAL, WebUser};
use crate::{error::ApiError, services::users, state::AppState};

/// Откуда пришёл запрос: от бота (сервисный токен и `X-On-Behalf-Of`) или от самого пользователя по сессии сайта.
/// Остальной код видит один и тот же [`AuthContext`] и от способа входа не зависит.
#[derive(Debug, Clone)]
pub enum Origin {
    Bot { code: String },
    Web,
}

/// Контекст пользовательского запроса: кто пользователь и через какого бота он пришёл.
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user_id: i64,
    /// Нет — человек вошёл на сайт через другой сервис и Telegram не привязал.
    pub telegram_id: Option<i64>,
    /// Код бота (совпадает с именем токена): нужен для связи «пользователь × бот» и платежей.
    pub bot_code: String,
    pub scopes: Vec<Scope>,
    /// Пользователь создан именно этим запросом.
    pub created: bool,
    pub origin: Origin,
}

/// Код приглашения: 10 hex-символов (`hub.gen_referral_code`).
fn valid_referral_code(code: &str) -> bool {
    code.len() == 10
        && code
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Пользователь сайта: личность уже установлена сессией (пользователь создан при входе), заголовков бота нет.
async fn web_context(
    parts: &mut Parts,
    state: &AppState,
    principal: Principal,
) -> Result<AuthContext, ApiError> {
    let user = parts
        .extensions
        .get::<WebUser>()
        .copied()
        .ok_or(ApiError::Unauthorized)?;
    state
        .limiter
        .check(
            "web",
            &user.user_id.to_string(),
            state.config.rate.web_per_min,
        )
        .await?;
    users::ensure_not_blocked(&state.db, user.user_id).await?;
    tracing::Span::current().record("user_id", user.user_id);
    Ok(AuthContext {
        user_id: user.user_id,
        telegram_id: user.telegram_id,
        bot_code: WEB_PRINCIPAL.to_string(),
        scopes: principal.scopes,
        created: false,
        origin: Origin::Web,
    })
}

impl FromRequestParts<AppState> for AuthContext {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let principal = parts
            .extensions
            .get::<Principal>()
            .cloned()
            .ok_or(ApiError::Unauthorized)?;
        if principal.has(Scope::Web) {
            return web_context(parts, state, principal).await;
        }
        if !principal.has(Scope::Bot) {
            return Err(ApiError::Forbidden("scope `bot` is required".into()));
        }

        let telegram_id: i64 = parts
            .headers
            .get(ON_BEHALF_OF_HEADER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .filter(|id| *id > 0)
            .ok_or_else(|| ApiError::invalid("header X-On-Behalf-Of (Telegram id) is required"))?;

        // Код приглашения учитывается только если этот запрос создаст пользователя; мусор игнорируем.
        let referral = parts
            .headers
            .get(REFERRAL_CODE_HEADER)
            .and_then(|v| v.to_str().ok())
            .filter(|c| valid_referral_code(c));

        state
            .limiter
            .check(
                "user",
                &telegram_id.to_string(),
                state.config.rate.user_per_min,
            )
            .await?;

        let (user_id, created) = users::ensure(&state.db, telegram_id, referral).await?;
        tracing::Span::current().record("user_id", user_id);

        Ok(AuthContext {
            user_id,
            telegram_id: Some(telegram_id),
            bot_code: principal.name.clone(),
            scopes: principal.scopes,
            created,
            origin: Origin::Bot {
                code: principal.name,
            },
        })
    }
}
