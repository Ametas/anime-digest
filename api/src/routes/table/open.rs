//! Ручки без входа: сам вход на сайт и публичные страницы.

use super::super::*;

/// Вход на сайт: до сессии её ещё нет, поэтому мимо `authenticate`.
pub(in super::super) fn auth() -> Router<AppState> {
    Router::new()
        .route("/auth/telegram/config", get(auth::login_config))
        .route("/auth/telegram/login", post(auth::login))
        .route("/auth/telegram/miniapp", post(auth::miniapp))
        .route("/auth/telegram/link", post(auth_oauth::telegram_link))
        .route("/auth/providers", get(auth_oauth::providers))
        .route("/auth/oauth/{provider}/start", post(auth_oauth::start))
        .route(
            "/auth/merge",
            get(auth_merge::preview).post(auth_merge::confirm),
        )
        .route("/auth/oauth/finish", post(auth_oauth::finish))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/access/status", get(auth_admin::status))
        .route("/auth/access/session", post(auth_admin::session))
        .route("/auth/access/passkey/options", post(passkey::login_options))
        .route("/auth/access/passkey/verify", post(passkey::login_verify))
        .route("/auth/admin/verify", get(auth_admin::verify))
        .route("/auth/admin/logout", post(auth_admin::logout))
        .route("/auth/logout-all", post(auth::logout_all))
        .route("/auth/dev-login", post(auth::dev_login))
}

/// Публичные страницы тайтлов: без входа, только чтение каталога (лимит по IP и кеш в памяти — в самих маршрутах).
pub(in super::super) fn public(state: &AppState) -> Router<AppState> {
    Router::new()
        .route("/public/titles/popular", get(public::popular))
        .route("/public/titles/search", get(public::search))
        .route("/public/plans", get(public::plans))
        .route("/public/sources", get(public::sources))
        .route("/public/appearance", get(public::appearance))
        .route("/public/titles/{id}", get(public::title))
        .route("/public/titles/{id}/similar", get(public::similar))
        .route("/public/titles/{id}/answers", get(public::answers))
        .route(
            "/public/titles/{id}/characters",
            get(public::title_characters),
        )
        .route("/public/characters/{id}", get(public::character))
        .route("/public/franchises/{id}", get(public::franchise))
        .route("/public/pages/home", get(public::home))
        .route("/public/pages/shelf", get(public::shelf_page))
        .route("/public/pages/character/{id}", get(public::character_page))
        .route("/public/shelves", get(public::shelves))
        .route("/public/shelf", get(public::shelf))
        .route("/public/selection", get(public::selection))
        .route("/public/schedule", get(public::week))
        .route("/public/pages/{media}/{id}", get(public::page))
        .route("/public/sitemap.xml", get(public::sitemap))
        .route(
            "/public/sitemap/{section}/{number}",
            get(public::sitemap_file),
        )
        .route("/public/indexnow.txt", get(public::index_now_key))
        .route(
            "/public/csp-report",
            post(csp::report).layer(DefaultBodyLimit::max(crate::services::csp::MAX_BODY_BYTES)),
        )
        .route(
            "/public/visit",
            get(visits::choice)
                .post(visits::record)
                .put(visits::choose)
                .layer(DefaultBodyLimit::max(visits::MAX_BODY_BYTES)),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), count_action))
}
