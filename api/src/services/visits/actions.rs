//! Действия на сайте. Считаем их по удачным запросам к API: страница о них не отчитывается, поэтому их не теряют блокировщики и нельзя выдумать.
use axum::{
    extract::{MatchedPath, Request, State},
    http::Method,
    middleware::Next,
    response::Response,
};
use uuid::Uuid;

use super::Visitor;
use crate::{
    auth::{WebUser, web},
    state::AppState,
};

/// Код действия и нужно ли склеивать повторы.
fn action(method: &Method, route: &str) -> Option<(&'static str, bool)> {
    let route = route.strip_prefix("/v1").unwrap_or(route);
    Some(match (method.as_str(), route) {
        (
            "POST",
            "/me/diary/entries"
            | "/me/diary/entries/from-source"
            | "/me/diary/franchises/{id}/add-all"
            | "/me/diary/franchises/from-source",
        ) => ("add", false),
        // серии отмечают кнопкой ±1 по одной
        ("PATCH", "/me/diary/entries/{title_id}") => ("progress", true),
        ("GET", "/catalog/search" | "/catalog/source-search" | "/public/titles/search") => {
            ("search", true)
        }
        ("POST", "/me/recommendations/ai") => ("ask", false),
        ("POST", "/me/identify") => ("identify", false),
        ("POST", "/me/diary/imports" | "/me/diary/imports/file") => ("import", false),
        ("POST", "/me/friends/invites" | "/me/friends/invites/accept") => ("friend", false),
        ("POST", "/me/friends/{link_id}/shares") => ("share", false),
        _ => return None,
    })
}

/// Номер гостя из cookie.
pub fn guest_of(headers: &axum::http::HeaderMap) -> Option<Uuid> {
    web::cookie_value(headers, web::GUEST_COOKIE)?.parse().ok()
}

/// Middleware: после удачного запроса сайта дописывает действие в открытый визит. Сбой учёта ответа не портит.
pub async fn count(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let known = req
        .extensions()
        .get::<MatchedPath>()
        .and_then(|route| action(req.method(), route.as_str()));
    let who = req
        .extensions()
        .get::<WebUser>()
        .map(|u| Visitor::User(u.user_id))
        // запрос бота несёт токен, а не cookie, и сюда не попадает
        .or_else(|| guest_of(req.headers()).map(Visitor::Guest));
    let counted = !web::visits_refused(req.headers());
    let response = next.run(req).await;
    if let (Some((name, once)), Some(who), true) =
        (known, who, counted && response.status().is_success())
        && let Err(error) = super::act(&state.db, who, name, once).await
    {
        tracing::warn!(%error, name, "visit action was not recorded");
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_deliberate_requests_are_actions() {
        assert_eq!(
            action(&Method::POST, "/v1/me/diary/entries"),
            Some(("add", false))
        );
        assert_eq!(
            action(&Method::GET, "/public/titles/search"),
            Some(("search", true))
        );
        // чтение списка и настройки действиями не считаются
        assert_eq!(action(&Method::GET, "/v1/me/diary/entries"), None);
        assert_eq!(action(&Method::PUT, "/v1/me/settings"), None);
    }
}
