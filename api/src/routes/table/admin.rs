//! Ручки админки. Права (scope admin) и журнал навешивает `admin_scope`.

use super::super::*;

/// Все ручки админки этого сервиса.
pub(in super::super) fn routes() -> Router<AppState> {
    Router::new()
        .merge(tags_routes())
        .merge(opinions_routes())
        .merge(arena_routes())
        .merge(achievements_routes())
        .merge(catalog_routes())
        .merge(people_routes())
        .merge(system_routes())
}

/// Разметка тегов моделью.
fn tags_routes() -> Router<AppState> {
    Router::new()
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
}

/// «Мнение маскота» на страницах тайтлов.
fn opinions_routes() -> Router<AppState> {
    Router::new()
        .route("/admin/opinions", get(opinions::overview))
        .route("/admin/opinions/preview", get(opinions::preview))
        .route(
            "/admin/opinions/runs",
            get(opinions::list_runs).post(opinions::start_run),
        )
        .route("/admin/opinions/runs/{id}/stop", post(opinions::stop_run))
        .route("/admin/opinions/texts", get(opinions::list_texts))
        .route("/admin/opinions/bulk", post(opinions::bulk))
        .route("/admin/opinions/approve", post(opinions::approve_clean))
        .route(
            "/admin/opinions/texts/{title_id}/{lang}",
            put(opinions::save_text),
        )
}

/// Арена моделей и кадры.
fn arena_routes() -> Router<AppState> {
    Router::new()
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
}

/// Награды: правила, рисунки, выдача.
fn achievements_routes() -> Router<AppState> {
    Router::new()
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
}

/// Источники каталога, карантин и франшизы.
fn catalog_routes() -> Router<AppState> {
    Router::new()
        .route("/admin/catalog/providers", get(admin::catalog_providers))
        .route(
            "/admin/catalog/vibix",
            get(admin::vibix_settings).put(admin::save_vibix_settings),
        )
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
}

/// Пользователи, подписки и оплаты.
fn people_routes() -> Router<AppState> {
    Router::new()
        .route("/admin/users", get(admin_panel::users_list))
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
        .route(
            "/admin/users/{telegram_id}/subscriptions",
            post(admin::grant),
        )
        .route("/admin/subscriptions/{id}", delete(admin::revoke))
}

/// Сайт, обзор, проверки подбора, переключатели и ключи входа.
fn system_routes() -> Router<AppState> {
    Router::new()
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
        .route(
            "/admin/recommendations/evaluation",
            get(recommend::evaluation),
        )
        .route(
            "/admin/recommendations/co-watch",
            get(recommend::co_watch_status).post(recommend::co_watch_start),
        )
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
        .route("/admin/visits/export", get(visits::admin_export))
        .route("/admin/visits/{id}", get(visits::admin_details))
        .route("/admin/features", get(admin::features))
        .route("/admin/features/{key}", put(admin::feature_switch))
}
