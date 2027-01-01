//! Ручки ботов со своими правами: платежи, модерация сайтов, поддержка.

use super::super::*;

/// Платежи: только токен с scope payments (бот-хаб).
pub(in super::super) fn payments() -> Router<AppState> {
    Router::new()
        .route("/payments/invoices", post(payments::create_invoice))
        .route("/payments/pre-checkout", post(payments::pre_checkout))
        .route("/payments/successful", post(payments::successful))
        .route("/payments/refunds", post(payments::refund))
        .route("/payments/by-charge/{charge_id}", get(payments::by_charge))
        .route("/payments/subscription", get(payments::subscription))
        .route(
            "/payments/subscription/auto-renew",
            put(payments::auto_renew),
        )
        .route_layer(middleware::from_fn_with_state(
            Scope::Payments,
            require_scope,
        ))
}

/// Модерация сайтов: scope moderation (бот модерации).
pub(in super::super) fn moderation() -> Router<AppState> {
    Router::new()
        .route(
            "/moderation/site-reviews/{id}/verdict",
            post(moderation::put_site_verdict),
        )
        .route_layer(middleware::from_fn_with_state(
            Scope::Moderation,
            require_scope,
        ))
}

/// Поддержка: scope support (бот-хаб).
pub(in super::super) fn support() -> Router<AppState> {
    Router::new()
        .route("/support/messages", post(support::message))
        .route("/support/topic", put(support::put_topic))
        .route(
            "/support/topics/{topic_id}/status",
            put(support::put_status),
        )
        .route("/support/posts", post(support::add_post))
        .route("/support/answers", post(support::recipient))
        .route_layer(middleware::from_fn_with_state(
            Scope::Support,
            require_scope,
        ))
}
