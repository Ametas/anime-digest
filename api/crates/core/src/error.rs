//! Единый формат ошибок: `application/problem+json` (RFC 9457) с машинным кодом.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

tokio::task_local! {
    /// Идентификатор запроса текущей задачи; проставляется middleware `request_id`.
    pub static REQUEST_ID: String;
}

/// Тело ошибки.
#[derive(Debug, Serialize, ToSchema)]
pub struct Problem {
    /// Ссылка-идентификатор типа ошибки.
    #[serde(rename = "type")]
    pub type_: String,
    pub title: String,
    pub status: u16,
    /// Машинный код: `unauthorized`, `forbidden`, `invalid_payload`, `not_found`, `feature_disabled`,
    /// `limit_exceeded`, `rate_limited`, `login_rejected`, `source_unavailable`, `conflict`, `already_subscribed`, `payment_invalid`, `confirmation_required`, `internal`.
    pub code: String,
    pub detail: String,
    pub request_id: Option<String>,
    /// Доп. данные по коду: для `limit_exceeded` — `limit`, `used`; для `feature_disabled` — `feature`; для `login_rejected` — `reason`; для `confirmation_required` — `id`, `bot_url`, `expires_in`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<serde_json::Value>,
}

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("missing or invalid service token")]
    Unauthorized,
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    InvalidPayload(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("you already have an active auto-renewing subscription for this plan")]
    AlreadySubscribed,
    #[error("feature {feature} is not available on the current plan")]
    FeatureDisabled { feature: String },
    #[error("limit of feature {feature} is exhausted")]
    LimitExceeded {
        feature: String,
        limit: Option<i64>,
        used: i64,
    },
    /// Пользователь заблокирован администратором: отказ на любой пользовательский запрос, от бота и от сайта.
    #[error("the account is blocked")]
    AccountBlocked,
    /// Вход отклонён: неверная подпись, истёкшие или повторные данные, чужая метка. Причина — в `extra.reason`.
    #[error("login was rejected")]
    LoginRejected { reason: &'static str },
    #[error("too many requests")]
    RateLimited { retry_after_secs: u64 },
    /// Внешний источник данных сейчас недоступен (сеть, выключатель, ошибка ответа); запрос можно повторить позже.
    #[error("{0}")]
    SourceUnavailable(String),
    #[error("{0}")]
    PaymentInvalid(String),
    /// Опасное действие сайта ждёт подтверждения в боте хаба (`428`). В `extra`: `id` (повторить запрос с заголовком `X-Confirmation`),
    /// `bot_url` (ссылка на бота с кодом; пусто, если бот ещё не известен) и `expires_in` (секунд до истечения).
    #[error("the action must be confirmed in the Telegram bot")]
    ConfirmationRequired {
        id: String,
        bot_url: Option<String>,
        expires_in: i64,
    },
    #[error("internal error")]
    Internal(#[source] anyhow::Error),
}

impl ApiError {
    pub fn internal(err: impl Into<anyhow::Error>) -> Self {
        Self::Internal(err.into())
    }

    pub fn invalid(msg: impl Into<String>) -> Self {
        Self::InvalidPayload(msg.into())
    }

    pub fn code(&self) -> &'static str {
        match self {
            ApiError::Unauthorized => "unauthorized",
            ApiError::Forbidden(_) => "forbidden",
            ApiError::InvalidPayload(_) => "invalid_payload",
            ApiError::NotFound(_) => "not_found",
            ApiError::Conflict(_) => "conflict",
            ApiError::AlreadySubscribed => "already_subscribed",
            ApiError::AccountBlocked => "account_blocked",
            ApiError::LoginRejected { .. } => "login_rejected",
            ApiError::FeatureDisabled { .. } => "feature_disabled",
            ApiError::LimitExceeded { .. } => "limit_exceeded",
            ApiError::RateLimited { .. } => "rate_limited",
            ApiError::SourceUnavailable(_) => "source_unavailable",
            ApiError::PaymentInvalid(_) => "payment_invalid",
            ApiError::ConfirmationRequired { .. } => "confirmation_required",
            ApiError::Internal(_) => "internal",
        }
    }

    pub fn status(&self) -> StatusCode {
        match self {
            ApiError::Unauthorized | ApiError::LoginRejected { .. } => StatusCode::UNAUTHORIZED,
            ApiError::Forbidden(_)
            | ApiError::FeatureDisabled { .. }
            | ApiError::AccountBlocked => StatusCode::FORBIDDEN,
            ApiError::InvalidPayload(_) => StatusCode::BAD_REQUEST,
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::Conflict(_) | ApiError::AlreadySubscribed => StatusCode::CONFLICT,
            ApiError::LimitExceeded { .. } | ApiError::RateLimited { .. } => {
                StatusCode::TOO_MANY_REQUESTS
            }
            ApiError::PaymentInvalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::ConfirmationRequired { .. } => StatusCode::PRECONDITION_REQUIRED,
            ApiError::SourceUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            ApiError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn title(&self) -> &'static str {
        match self {
            ApiError::Unauthorized => "Unauthorized",
            ApiError::Forbidden(_) => "Forbidden",
            ApiError::InvalidPayload(_) => "Invalid request",
            ApiError::NotFound(_) => "Not found",
            ApiError::Conflict(_) => "Conflict",
            ApiError::AlreadySubscribed => "Already subscribed",
            ApiError::AccountBlocked => "Account is blocked",
            ApiError::LoginRejected { .. } => "Login rejected",
            ApiError::FeatureDisabled { .. } => "Feature is not available on the plan",
            ApiError::LimitExceeded { .. } => "Limit exceeded",
            ApiError::RateLimited { .. } => "Rate limited",
            ApiError::SourceUnavailable(_) => "Source is unavailable",
            ApiError::PaymentInvalid(_) => "Payment cannot be processed",
            ApiError::ConfirmationRequired { .. } => "Confirmation required",
            ApiError::Internal(_) => "Internal error",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let ApiError::Internal(err) = &self {
            // Подробности только в логе; клиенту — общее сообщение.
            tracing::error!(error = ?err, "internal error");
        }
        let extra = match &self {
            ApiError::LimitExceeded {
                feature,
                limit,
                used,
            } => Some(serde_json::json!({ "feature": feature, "limit": limit, "used": used })),
            ApiError::FeatureDisabled { feature } => {
                Some(serde_json::json!({ "feature": feature }))
            }
            ApiError::LoginRejected { reason } => Some(serde_json::json!({ "reason": reason })),
            ApiError::ConfirmationRequired {
                id,
                bot_url,
                expires_in,
            } => {
                Some(serde_json::json!({ "id": id, "bot_url": bot_url, "expires_in": expires_in }))
            }
            _ => None,
        };
        let status = self.status();
        let problem = Problem {
            type_: format!("https://anime-hub.local/errors/{}", self.code()),
            title: self.title().to_string(),
            status: status.as_u16(),
            code: self.code().to_string(),
            detail: self.to_string(),
            request_id: REQUEST_ID.try_with(|id| id.clone()).ok(),
            extra,
        };
        let mut response = (status, Json(problem)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        if let ApiError::RateLimited { retry_after_secs } = self
            && let Ok(value) = HeaderValue::from_str(&retry_after_secs.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, value);
        }
        response
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        ApiError::Internal(err.into())
    }
}
