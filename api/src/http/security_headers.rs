use axum::{
    extract::Request,
    http::{HeaderName, HeaderValue, header},
    middleware::Next,
    response::Response,
};

/// Заголовки безопасности ответов API. API отдаёт только JSON и пустые ответы, страниц у него нет, поэтому политика предельно строгая:
/// браузер не должен ни «угадывать» тип содержимого (`nosniff`: JSON с чужим текстом не станет HTML), ни исполнять что-либо из ответа
/// (`CSP default-src 'none'`), ни встраивать его во фрейм. Нужны на случай прямого обращения к API мимо Caddy и для открытого в браузере
/// ответа; Caddy ставит свои заголовки поверх. Уже выставленные обработчиком значения не затираются.
pub async fn security_headers(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; frame-ancestors 'none'",
        ),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFERRER_POLICY, "no-referrer"),
        (
            HeaderName::from_static("cross-origin-resource-policy"),
            "same-origin",
        ),
    ] {
        headers
            .entry(name)
            .or_insert(HeaderValue::from_static(value));
    }
    response
}
