//! HTTP-маршруты. Хендлеры тонкие: разбирают запрос и зовут сервисный слой.

pub mod achievements;
pub mod admin;
pub mod admin_panel;
pub mod arena;
pub mod arena_frames;
pub mod auth;
pub mod auth_admin;
pub mod auth_merge;
pub mod auth_oauth;
pub mod catalog;
pub mod channel_posts;
pub mod csp;
pub mod diary;
pub mod discover;
pub mod friends;
pub mod identify;
pub mod llm;
pub mod me;
pub mod moderation;
pub mod notify;
pub mod opinions;
pub mod passkey;
pub mod payments;
pub mod profile;
pub mod public;
pub mod recommend;
pub mod recommend_ai;
pub mod schedule;
pub mod site;
pub mod speech;
pub mod stories;
pub mod support;
pub mod system;
mod table;
pub mod tags;
pub mod titles;
pub mod visits;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::Request,
    middleware,
    routing::{delete, get, post, put},
};
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::{
    auth::{Scope, authenticate, require_scope, require_user},
    error::ApiError,
    http::{request_id::request_id, security_headers::security_headers},
    services::{diary::import_file, visits::actions::count as count_action},
    state::AppState,
};

/// Путь для логов без персональных данных: числовые и длинные сегменты (Telegram id, charge id) заменяем на `:id`.
fn redact_path(path: &str) -> String {
    let personal = |seg: &str| {
        !seg.is_empty()
            && (seg.bytes().all(|b| b.is_ascii_digit())
                // длинные идентификаторы (charge id); ключи фич `<бот>.<фича>` содержат точку и остаются
                || (seg.len() >= 16 && !seg.contains('.')))
    };
    path.split('/')
        .map(|seg| if personal(seg) { ":id" } else { seg })
        .collect::<Vec<_>>()
        .join("/")
}

async fn not_found() -> ApiError {
    ApiError::NotFound("route not found".into())
}

/// Ручки по группам доступа: другой сервис (`crates/publisher`) приносит свои, а вход, права и журнал админки берёт здесь.
#[derive(Default)]
pub struct Protected {
    /// Только боты (scope bot).
    pub bot: Router<AppState>,
    /// Админка (scope admin) с записью в журнал.
    pub admin: Router<AppState>,
}

fn bot_scope(routes: Router<AppState>) -> Router<AppState> {
    routes.route_layer(middleware::from_fn_with_state(Scope::Bot, require_scope))
}

fn admin_scope(routes: Router<AppState>) -> Router<AppState> {
    routes
        .route_layer(middleware::from_fn_with_state(Scope::Admin, require_scope))
        .route_layer(middleware::from_fn(crate::auth::admin_audit))
}

/// Вход по токену или сессии и учёт действий: общий слой всех ручек, где нужно знать, кто пришёл.
fn signed_in(routes: Router<AppState>, state: &AppState) -> Router<AppState> {
    routes
        // действие считается после входа (кто это) и до ответа (удалось ли)
        .route_layer(middleware::from_fn_with_state(state.clone(), count_action))
        .layer(middleware::from_fn_with_state(state.clone(), authenticate))
}

/// Приложение отдельного сервиса: только его ручки, проверки живости и общие слои.
pub fn service_router(state: AppState, own: Protected) -> Router {
    let v1 = signed_in(bot_scope(own.bot).merge(admin_scope(own.admin)), &state);
    let routes = Router::new()
        .route("/health", get(system::health))
        .route("/ready", get(system::ready))
        .nest("/v1", v1);
    finish(routes, state)
}

pub fn router(state: AppState) -> Router {
    router_with(state, Protected::default())
}

/// API вместе с ручками других сервисов. В проде они живут в своих процессах, вместе их собирают интеграционные тесты.
pub fn router_with(state: AppState, extra: Protected) -> Router {
    crate::services::admin_overview::mark_started();
    // Только боты (scope bot): служебные вызовы и привязка пользователя к боту. Сессии сайта сюда не пускаем.
    let bot_only_routes = Router::new()
        .route("/ping", get(system::ping))
        .route("/events/test", post(system::test_event))
        .route("/me/bot-state", post(me::bot_state))
        .route("/bots/self", put(catalog::register_self))
        .merge(extra.bot);

    let v1 = signed_in(
        bot_scope(bot_only_routes)
            .merge(table::user::routes())
            .merge(table::services::payments())
            .merge(table::services::moderation())
            .merge(table::services::support())
            .merge(admin_scope(table::admin::routes().merge(extra.admin))),
        &state,
    );

    // Слова человека не кешируем нигде, и ошибки входа тоже: слой снаружи `signed_in`.
    let command_routes = signed_in(
        Router::new()
            .route("/me/diary/commands", get(diary::command_access))
            .route(
                "/me/diary/commands/preview",
                post(diary::preview_command).layer(DefaultBodyLimit::max(
                    crate::services::diary::commands::contract::MAX_BODY_BYTES,
                )),
            )
            .route_layer(middleware::from_fn(require_user)),
        &state,
    )
    .layer(middleware::from_fn(diary::no_store));

    let routes = Router::new()
        .route("/health", get(system::health))
        .route("/ready", get(system::ready))
        .route("/openapi.json", get(system::openapi_json))
        .nest(
            "/v1",
            v1.merge(command_routes)
                .merge(table::open::auth())
                .merge(table::open::public(&state)),
        );
    finish(routes, state)
}

/// Внешние слои любого сервиса: 404, журнал запросов без персональных данных, заголовки безопасности, идентификатор запроса.
fn finish(routes: Router<AppState>, state: AppState) -> Router {
    routes
        .fallback(not_found)
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|req: &Request<_>| {
                    tracing::info_span!(
                        "http",
                        method = %req.method(),
                        path = %redact_path(req.uri().path()),
                        request_id = req.headers().get("x-request-id").and_then(|v| v.to_str().ok()).unwrap_or(""),
                        service = tracing::field::Empty,
                        user_id = tracing::field::Empty,
                    )
                })
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(middleware::from_fn(security_headers))
        // Самый внешний слой: идентификатор запроса виден и трассировке, и ошибкам.
        .layer(middleware::from_fn(request_id))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::redact_path;

    #[test]
    fn personal_ids_are_redacted_from_logged_paths() {
        assert_eq!(
            redact_path("/v1/admin/users/123456789/subscriptions"),
            "/v1/admin/users/:id/subscriptions"
        );
        assert_eq!(
            redact_path("/v1/payments/by-charge/stxAbCdEf0123456789"),
            "/v1/payments/by-charge/:id"
        );
        assert_eq!(
            redact_path("/v1/me/features/diary.max_entries"),
            "/v1/me/features/diary.max_entries"
        );
    }
}
