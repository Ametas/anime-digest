//! Контекст аудита админских действий: адрес клиента и идентификатор запроса.
//!
//! Кладётся в task-local на время обработки запроса к `/v1/admin/*`, а [`crate::services::events::audit`] сам читает его при записи
//! в `hub.audit_log`: сигнатуры десятков админских функций не меняются, а запись без контекста (фоновые задачи, боты) просто без адреса.

use axum::{extract::Request, middleware::Next, response::Response};

use super::web::client_ip;

#[derive(Debug, Clone)]
pub struct AuditContext {
    pub ip: String,
    pub request_id: Option<String>,
}

tokio::task_local! {
    static AUDIT: AuditContext;
}

/// Контекст текущего запроса, если он задан (админские маршруты).
pub fn current() -> Option<AuditContext> {
    AUDIT.try_with(Clone::clone).ok()
}

/// Выполняет `fut` с контекстом аудита (для тестов и для [`admin_audit`]).
pub async fn with_audit_context<F: std::future::Future>(ctx: AuditContext, fut: F) -> F::Output {
    AUDIT.scope(ctx, fut).await
}

/// Middleware админских маршрутов: запоминает адрес клиента и `X-Request-Id` для аудита.
pub async fn admin_audit(req: Request, next: Next) -> Response {
    let ctx = AuditContext {
        ip: client_ip(req.headers()),
        request_id: req
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned),
    };
    AUDIT.scope(ctx, next.run(req)).await
}
