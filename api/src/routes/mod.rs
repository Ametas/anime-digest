//! HTTP-маршруты. Хендлеры тонкие: разбирают запрос и зовут сервисный слой.

pub mod achievements;
pub mod admin;
pub mod admin_panel;
pub mod arena;
pub mod arena_frames;
pub mod auth;
pub mod auth_admin;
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

    // Пользовательские эндпоинты: бот действует от имени пользователя (`X-On-Behalf-Of`) либо сам пользователь
    // по сессии сайта; личность в обоих случаях разбирает AuthContext.
    let user_routes = Router::new()
        .route("/me", get(me::get_me).patch(me::patch_me))
        .route("/me/settings", put(me::put_settings))
        .route("/me/entitlements", get(me::get_entitlements))
        .route("/me/features/{key}", get(me::get_feature))
        .route("/me/usage/{key}", post(me::post_usage))
        .route("/me/referrals", get(me::get_referrals))
        .route("/plans", get(catalog::list_plans))
        .route("/bots", get(catalog::list_bots))
        .route("/site/stories", get(stories::site_stories))
        .route("/site/stories/{slug}", get(stories::site_story))
        .route("/site/news", get(stories::site_news))
        .route("/site/channel", get(channel_posts::feed))
        .route(
            "/site/channel/{message_id}/titles",
            get(channel_posts::digest_titles),
        )
        .route("/me/achievements", get(achievements::my_achievements))
        .route(
            "/achievements/art/{icon_id}/{rarity}",
            get(achievements::art),
        )
        .route("/site/popular", get(discover::popular))
        .route("/site/random", get(discover::random))
        .route("/site/appearance", get(site::get))
        .route("/me/diary/summary", get(diary::summary))
        .route("/me/diary/stats", get(diary::stats))
        .route("/me/diary/imports", post(diary::start_import))
        .route(
            "/me/diary/imports/file",
            // тело — сам файл (до 20 МБ); общий предел axum в 2 МБ для него мал
            post(diary::start_import_file).layer(DefaultBodyLimit::max(
                import_file::MAX_UPLOAD_BYTES + 64 * 1024,
            )),
        )
        .route("/me/diary/imports/active", get(diary::active_import))
        .route("/me/diary/imports/{id}", get(diary::get_import))
        .route(
            "/me/diary/settings",
            get(diary::get_settings).put(diary::put_settings),
        )
        .route("/me/diary/entries", get(diary::list).post(diary::create))
        .route("/me/diary/groups", get(diary::list_groups))
        .route(
            "/me/diary/list-view",
            get(diary::get_list_view).put(diary::put_list_view),
        )
        .route("/me/diary/facets", get(diary::get_facets))
        .route("/me/diary/activity", get(diary::activity))
        .route("/me/diary/franchises", get(diary::list_franchises))
        .route("/me/diary/franchises/{id}", get(diary::get_franchise))
        .route(
            "/me/diary/franchises/{id}/add-all",
            post(diary::add_franchise),
        )
        .route(
            "/me/diary/franchises/{id}/source",
            put(diary::put_franchise_source),
        )
        .route(
            "/me/diary/titles/{title_id}/source",
            put(diary::put_title_source),
        )
        .route(
            "/me/diary/franchises/from-source",
            post(diary::add_franchise_from_source),
        )
        .route(
            "/me/diary/dub-subscriptions",
            get(diary::list_dub_subscriptions),
        )
        .route(
            "/me/diary/dub-subscriptions/{title_id}",
            put(diary::subscribe_dub).delete(diary::unsubscribe_dub),
        )
        .route(
            "/me/diary/entries/from-source",
            post(diary::create_from_source),
        )
        .route(
            "/me/diary/entries/{title_id}/neighbors",
            get(diary::entry_neighbors),
        )
        .route("/me/diary/links", get(diary::list_watch_links))
        .route(
            "/me/diary/entries/{title_id}/link",
            get(diary::get_watch_link)
                .put(diary::put_watch_link)
                .delete(diary::delete_watch_link),
        )
        .route(
            "/me/diary/entries/{title_id}/known-read",
            post(diary::known_read),
        )
        .route(
            "/me/diary/manga-invites/{title_id}",
            post(diary::answer_manga_invite),
        )
        .route(
            "/me/diary/entries/{title_id}",
            get(diary::get).patch(diary::patch).delete(diary::delete),
        )
        .route("/me/friends", get(friends::list))
        .route(
            "/me/friends/settings",
            get(friends::get_settings).put(friends::put_settings),
        )
        .route("/me/friends/unnamed", get(friends::unnamed))
        .route("/me/friends/now", get(friends::friends_now))
        .route("/me/friends/feed", get(friends::friends_feed))
        .route(
            "/me/friends/by-title/{title_id}",
            get(friends::title_friends),
        )
        .route("/me/friends/names", post(friends::put_names))
        .route("/me/friends/blocks", get(friends::list_blocks))
        .route("/me/friends/blocks/{id}", delete(friends::unblock))
        .route(
            "/me/friends/invites",
            get(friends::list_invites).post(friends::create_invite),
        )
        .route("/me/friends/invites/preview", post(friends::preview_invite))
        .route("/me/friends/invites/accept", post(friends::accept_invite))
        .route("/me/friends/invites/{id}", delete(friends::revoke_invite))
        .route(
            "/me/friends/{link_id}",
            get(friends::get).delete(friends::remove),
        )
        .route("/me/friends/shares", get(friends::incoming_shares))
        .route(
            "/me/friends/shares/{id}/accept",
            post(friends::accept_share),
        )
        .route(
            "/me/friends/shares/{id}/decline",
            post(friends::decline_share),
        )
        .route("/me/friends/{link_id}/shares", post(friends::send_share))
        .route("/me/profile", get(profile::mine))
        .route(
            "/me/profile/settings",
            get(profile::settings).put(profile::put_settings),
        )
        .route("/me/friends/{link_id}/profile", get(profile::of_friend))
        .route("/me/friends/{link_id}/diary", get(friends::friend_diary))
        .route(
            "/me/friends/{link_id}/history",
            get(friends::friend_history),
        )
        .route("/me/friends/{link_id}/prefs", put(friends::put_prefs))
        .route("/me/friends/{link_id}/block", post(friends::block))
        .route(
            "/me/speech",
            get(speech::status)
                .post(speech::transcribe)
                .layer(DefaultBodyLimit::max(crate::services::speech::MAX_BYTES)),
        )
        .route("/me/schedule", get(schedule::get))
        .route(
            "/me/identify",
            get(identify::status)
                .post(identify::find)
                .layer(DefaultBodyLimit::max(
                    crate::services::identify::MAX_IMAGE_BYTES + 64 * 1024,
                )),
        )
        .route("/me/recommendations", get(recommend::browse))
        .route("/me/recommendations/facets", get(recommend::facets))
        .route(
            "/me/recommendations/ai",
            get(recommend_ai::status)
                .post(recommend_ai::ask)
                .layer(DefaultBodyLimit::max(
                    crate::services::recommend::ai_chat::MAX_BODY_BYTES,
                )),
        )
        .route("/me/recommendations/taste", get(recommend::taste))
        .route(
            "/me/recommendations/taste/export",
            get(recommend::taste_export),
        )
        .route(
            "/me/recommendations/dismissed",
            get(recommend::dismissed_list),
        )
        .route(
            "/me/recommendations/dismissed/{title_id}",
            put(recommend::dismiss).delete(recommend::restore),
        )
        .route("/me/recommendations/on-hold", get(recommend::on_hold))
        .route(
            "/me/recommendations/continuations",
            get(recommend::continuations),
        )
        .route("/me/notify/subscriptions", get(notify::list))
        .route(
            "/me/notify/titles/{title_id}",
            get(notify::get_title)
                .put(notify::subscribe)
                .delete(notify::unsubscribe),
        )
        .route(
            "/me/notify/settings",
            get(notify::get_settings).put(notify::put_settings),
        )
        .route("/me/notify/deliveries/{id}/ack", post(notify::ack))
        .route("/catalog/search", get(titles::search))
        .route("/catalog/selection", get(titles::selection))
        .route("/catalog/sources", get(titles::sources))
        .route("/catalog/source-search", get(titles::source_search))
        .route("/catalog/source-franchise", get(titles::source_franchise))
        .route(
            "/catalog/source-titles/{source}/{external_id}",
            get(titles::source_title),
        )
        .route("/catalog/titles/{id}", get(titles::title))
        .route("/catalog/titles/{id}/similar", get(titles::similar))
        .route_layer(middleware::from_fn(require_user));

    // Платежи: только токен с scope payments (бот-хаб).
    let payment_routes = Router::new()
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
        ));

    // Модерация сайтов: scope moderation (бот модерации).
    let moderation_routes = Router::new()
        .route(
            "/moderation/site-reviews/{id}/verdict",
            post(moderation::put_site_verdict),
        )
        .route_layer(middleware::from_fn_with_state(
            Scope::Moderation,
            require_scope,
        ));

    // Поддержка: scope support (бот-хаб).
    let support_routes = Router::new()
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
        ));

    // Админка: scope admin.
    let admin_routes = Router::new()
        .route(
            "/admin/site/appearance",
            get(site::admin_get).put(site::admin_put),
        )
        .route("/admin/site/stories", get(stories::admin_stories))
        .route(
            "/admin/site/stories/{slug}",
            get(stories::admin_story).put(stories::admin_put_story),
        )
        .route("/admin/me", get(admin::me))
        .route("/admin/tags", get(tags::overview))
        .route(
            "/admin/tags/runs",
            get(tags::list_runs).post(tags::start_run),
        )
        .route("/admin/tags/batch/preview", get(tags::batch_preview))
        .route("/admin/tags/batch", post(tags::start_batch))
        .route(
            "/admin/tags/manual/instructions",
            get(tags::manual_instructions),
        )
        .route("/admin/tags/manual/next", get(tags::manual_next))
        .route("/admin/tags/manual/import", post(tags::manual_import))
        .route("/admin/tags/runs/{id}", get(tags::get_run))
        .route("/admin/tags/runs/{id}/titles", get(tags::review_page))
        .route(
            "/admin/tags/runs/{id}/titles/{title_id}/review",
            put(tags::review_save),
        )
        .route("/admin/tags/runs/{id}/metrics", get(tags::run_metrics))
        .route(
            "/admin/recommendations/evaluation",
            get(recommend::evaluation),
        )
        .route(
            "/admin/recommendations/co-watch",
            get(recommend::co_watch_status).post(recommend::co_watch_start),
        )
        .route("/admin/arena", get(arena::status))
        .route("/admin/arena/stats", get(arena::stats))
        .route("/admin/arena/connections", get(llm::list).put(llm::save))
        .route("/admin/arena/usage", get(llm::spent))
        .route("/admin/arena/digest-model", put(llm::digest))
        .route("/admin/arena/site-model", put(arena::put_site_model))
        .route("/admin/arena/site-guard", put(arena::put_site_guard))
        .route(
            "/admin/arena/settings",
            get(arena::settings).put(arena::put_setting),
        )
        .route("/admin/arena/battles", get(arena::list).post(arena::start))
        .route(
            "/admin/arena/frames",
            get(arena_frames::latest).post(arena_frames::create),
        )
        .route(
            "/admin/arena/frames/pickers",
            put(arena_frames::put_pickers),
        )
        .route(
            "/admin/arena/frames/{id}/marks/{frame}",
            put(arena_frames::mark),
        )
        .route("/admin/arena/frames/{id}/ask", post(arena_frames::ask))
        .route(
            "/admin/arena/frames/{id}/pictures/{frame}",
            get(arena_frames::picture),
        )
        .route("/admin/arena/battles/{id}", get(arena::get))
        .route("/admin/arena/battles/{id}/turns", post(arena::turn))
        .route("/admin/arena/battles/{id}/vote", post(arena::vote))
        .route("/admin/users", get(admin_panel::users_list))
        .route(
            "/admin/achievements/rules",
            get(admin_panel::achievement_rules),
        )
        .route(
            "/admin/achievements/icons",
            put(admin_panel::upload_achievement_icon).layer(DefaultBodyLimit::max(
                crate::services::diary::achievements::icons::MAX_BYTES + 64 * 1024,
            )),
        )
        .route(
            "/admin/achievements/frames",
            get(admin_panel::achievement_frames),
        )
        .route(
            "/admin/achievements/art/{icon_id}/{rarity}",
            get(admin_panel::admin_achievement_art),
        )
        .route(
            "/admin/achievements/titles",
            get(admin_panel::achievement_titles),
        )
        .route(
            "/admin/achievements/rules/{code}",
            put(admin_panel::put_achievement_rule),
        )
        .route(
            "/admin/users/{telegram_id}/achievements",
            get(admin_panel::user_achievements),
        )
        .route(
            "/admin/users/{telegram_id}/achievements/{code}",
            put(admin_panel::set_user_achievement),
        )
        .route("/admin/users/{telegram_id}", get(admin::view_user))
        .route(
            "/admin/users/{telegram_id}/block",
            post(admin_panel::user_block),
        )
        .route(
            "/admin/users/{telegram_id}/unblock",
            post(admin_panel::user_unblock),
        )
        .route("/admin/payments", get(admin_panel::payments_list))
        .route("/admin/overview", get(admin_panel::overview))
        .route(
            "/admin/passkeys",
            get(passkey::list).post(passkey::register),
        )
        .route("/admin/passkeys/options", post(passkey::register_options))
        .route("/admin/passkeys/{id}", delete(passkey::remove))
        .route("/admin/system", get(admin_panel::system))
        .route("/admin/csp-reports", get(csp::admin_list))
        .route("/admin/visits", get(visits::admin_list))
        .route("/admin/visits/report", get(visits::admin_report))
        .route("/admin/visits/{id}", get(visits::admin_details))
        .route(
            "/admin/users/{telegram_id}/subscriptions",
            post(admin::grant),
        )
        .route("/admin/subscriptions/{id}", delete(admin::revoke))
        .route("/admin/catalog/providers", get(admin::catalog_providers))
        .route(
            "/admin/catalog/vibix",
            get(admin::vibix_settings).put(admin::save_vibix_settings),
        )
        .route("/admin/features", get(admin::features))
        .route("/admin/features/{key}", put(admin::feature_switch))
        .route(
            "/admin/catalog/providers/{code}",
            put(admin::catalog_provider_switch),
        )
        .route("/admin/catalog/quarantine", get(admin::catalog_quarantine))
        .route(
            "/admin/catalog/franchise-coverage",
            get(admin::franchise_coverage),
        )
        .route(
            "/admin/catalog/quarantine/{id}/ignore",
            post(admin::catalog_quarantine_ignore),
        )
        .route("/admin/catalog/pins", post(admin::catalog_pin))
        .route("/admin/catalog/unlink", post(admin::catalog_unlink))
        .route(
            "/admin/catalog/franchises/detach",
            post(admin::franchise_detach),
        )
        .route(
            "/admin/catalog/franchises/blocks/{title_id}",
            delete(admin::franchise_allow),
        )
        .route(
            "/admin/catalog/franchises/{id}/dissolve",
            post(admin::franchise_dissolve),
        )
        .route(
            "/admin/catalog/providers/{code}/purge",
            post(admin::catalog_purge),
        )
        .merge(extra.admin);

    let v1 = signed_in(
        bot_scope(bot_only_routes)
            .merge(user_routes)
            .merge(payment_routes)
            .merge(moderation_routes)
            .merge(support_routes)
            .merge(admin_scope(admin_routes)),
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

    // Вход на сайт: до сессии её ещё нет, поэтому мимо `authenticate`.
    let auth_routes = Router::new()
        .route("/auth/telegram/config", get(auth::login_config))
        .route("/auth/telegram/login", post(auth::login))
        .route("/auth/telegram/miniapp", post(auth::miniapp))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/access/status", get(auth_admin::status))
        .route("/auth/access/session", post(auth_admin::session))
        .route("/auth/access/passkey/options", post(passkey::login_options))
        .route("/auth/access/passkey/verify", post(passkey::login_verify))
        .route("/auth/admin/verify", get(auth_admin::verify))
        .route("/auth/admin/logout", post(auth_admin::logout))
        .route("/auth/logout-all", post(auth::logout_all))
        .route("/auth/dev-login", post(auth::dev_login));

    // Публичные страницы тайтлов: без входа, только чтение каталога (лимит по IP и кеш в памяти — в самих маршрутах).
    let public_routes = Router::new()
        .route("/public/titles/popular", get(public::popular))
        .route("/public/titles/search", get(public::search))
        .route("/public/plans", get(public::plans))
        .route("/public/sources", get(public::sources))
        .route("/public/appearance", get(public::appearance))
        .route("/public/titles/{id}", get(public::title))
        .route("/public/titles/{id}/similar", get(public::similar))
        .route("/public/franchises/{id}", get(public::franchise))
        .route("/public/pages/home", get(public::home))
        .route("/public/pages/shelf", get(public::shelf_page))
        .route("/public/shelves", get(public::shelves))
        .route("/public/shelf", get(public::shelf))
        .route("/public/selection", get(public::selection))
        .route("/public/schedule", get(public::week))
        .route("/public/pages/{media}/{id}", get(public::page))
        .route("/public/sitemap.xml", get(public::sitemap))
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
        .route_layer(middleware::from_fn_with_state(state.clone(), count_action));

    let routes = Router::new()
        .route("/health", get(system::health))
        .route("/ready", get(system::ready))
        .route("/openapi.json", get(system::openapi_json))
        .nest(
            "/v1",
            v1.merge(command_routes)
                .merge(auth_routes)
                .merge(public_routes),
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
