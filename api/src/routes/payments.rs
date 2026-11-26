//! Платёжные эндпоинты (scope `payments`, только бот-хаб). Суммы и тарифы определяет сервер.

use axum::{Extension, Json, extract::State};

use crate::{
    auth::{AuthContext, Principal},
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath},
    services::billing::{
        self, AutoRenewRequest, Invoice, InvoiceRequest, PaymentLookup, PaymentSubscription,
        PreCheckoutDecision, PreCheckoutRequest, RecordedPayment, RefundRequest, RefundResult,
        SubscriptionInfo, SuccessfulPaymentRequest,
    },
    state::AppState,
};

/// Счёт для тарифа: цена и срок определяются сервером; payload подписан HMAC и самодостаточен (пользователь, тариф,
/// цена, срок годности, до 128 байт). Бот передаёт поля в `createInvoiceLink`.
#[utoipa::path(
    post,
    path = "/v1/payments/invoices",
    tag = "payments",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = InvoiceRequest,
    responses(
        (status = 200, body = Invoice),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нужен scope payments", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "already_subscribed", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_invoice(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<InvoiceRequest>,
) -> Result<Json<Invoice>, ApiError> {
    Ok(Json(
        billing::create_invoice(&state.db, &state.config, &ctx, &body.plan_code).await?,
    ))
}

/// Решение по `pre_checkout_query`. Всегда 200 с решением; бот обязан ответить Telegram за 10 секунд.
#[utoipa::path(
    post,
    path = "/v1/payments/pre-checkout",
    tag = "payments",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PreCheckoutRequest,
    responses(
        (status = 200, body = PreCheckoutDecision),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn pre_checkout(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<PreCheckoutRequest>,
) -> Result<Json<PreCheckoutDecision>, ApiError> {
    Ok(Json(
        billing::pre_checkout(&state.db, &state.config, &ctx, body).await?,
    ))
}

/// Запись успешного платежа Stars: одна транзакция (платёж + подписка + события). Идемпотентно по charge id.
/// Платёж с неверной подписью сохраняется без выдачи доступа, ответ 422 `payment_invalid`.
#[utoipa::path(
    post,
    path = "/v1/payments/successful",
    tag = "payments",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = SuccessfulPaymentRequest,
    responses(
        (status = 200, body = RecordedPayment),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "payment_invalid: платёж сохранён для ручного разбора", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn successful(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<SuccessfulPaymentRequest>,
) -> Result<Json<RecordedPayment>, ApiError> {
    let recorded = billing::record_payment(&state.db, &state.config, &ctx, body).await?;
    match &recorded.anomaly {
        // Деньги списаны, доступа нет: платёж сохранён, оператору нужно разобрать вручную.
        Some(anomaly) if !recorded.duplicate || recorded.subscription.is_none() => {
            Err(ApiError::PaymentInvalid(format!(
                "payment {} was stored without granting access ({anomaly}); it needs manual review",
                recorded.payment_id
            )))
        }
        _ => Ok(Json(recorded)),
    }
}

/// Регистрация возврата (сам `refundStarPayment` вызывает бот-хаб). Повтор безопасен.
#[utoipa::path(
    post,
    path = "/v1/payments/refunds",
    tag = "payments",
    security(("service_token" = [])),
    request_body = RefundRequest,
    responses(
        (status = 200, body = RefundResult),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn refund(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<RefundRequest>,
) -> Result<Json<RefundResult>, ApiError> {
    Ok(Json(
        billing::register_refund(&state.db, &principal.name, body).await?,
    ))
}

/// Платёж по charge id (нужен боту-хабу, чтобы узнать пользователя для `refundStarPayment`).
#[utoipa::path(
    get,
    path = "/v1/payments/by-charge/{charge_id}",
    tag = "payments",
    security(("service_token" = [])),
    params(("charge_id" = String, Path, description = "telegram_payment_charge_id")),
    responses(
        (status = 200, body = PaymentLookup),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn by_charge(
    State(state): State<AppState>,
    ApiPath(charge_id): ApiPath<String>,
) -> Result<Json<PaymentLookup>, ApiError> {
    Ok(Json(
        billing::lookup_by_charge(&state.db, &charge_id).await?,
    ))
}

/// Текущая платная подписка пользователя и её charge id (для `editUserStarSubscription`).
#[utoipa::path(
    get,
    path = "/v1/payments/subscription",
    tag = "payments",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = PaymentSubscription),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn subscription(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<PaymentSubscription>, ApiError> {
    Ok(Json(
        billing::payment_subscription(&state.db, ctx.user_id).await?,
    ))
}

/// Зафиксировать отмену или возобновление автопродления (после вызова Telegram или по апдейту `subscription`). Идемпотентно.
#[utoipa::path(
    put,
    path = "/v1/payments/subscription/auto-renew",
    tag = "payments",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = AutoRenewRequest,
    responses(
        (status = 200, body = SubscriptionInfo),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 403, body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn auto_renew(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<AutoRenewRequest>,
) -> Result<Json<SubscriptionInfo>, ApiError> {
    Ok(Json(
        billing::set_auto_renew(&state.db, ctx.user_id, body).await?,
    ))
}
