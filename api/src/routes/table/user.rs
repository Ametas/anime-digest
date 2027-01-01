//! Пользовательские эндпоинты: бот действует от имени пользователя (`X-On-Behalf-Of`) либо сам пользователь
//! по сессии сайта; личность в обоих случаях разбирает `AuthContext`.

use super::super::*;

/// Все пользовательские ручки; без личности сюда не пускаем.
pub(in super::super) fn routes() -> Router<AppState> {
    Router::new()
        .merge(diary_franchises_routes())
        .merge(diary_routes())
        .merge(friends_routes())
        .merge(recommendations_routes())
        .merge(tools_routes())
        .merge(account_routes())
        .merge(site_routes())
        .merge(catalog_routes())
        .route_layer(middleware::from_fn(require_user))
}

/// Дневник: франшизы, источники тайтлов, озвучка.
fn diary_franchises_routes() -> Router<AppState> {
    Router::new()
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
}

/// Дневник: записи, список, импорт, ссылки «где смотрел».
fn diary_routes() -> Router<AppState> {
    Router::new()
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
}

/// Друзья, приглашения, советы друзьям и профиль.
fn friends_routes() -> Router<AppState> {
    Router::new()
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
}

/// Подбор, вкус и скрытые советы.
fn recommendations_routes() -> Router<AppState> {
    Router::new()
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
        .route("/me/recommendations/ai/{id}", get(recommend_ai::answer))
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
}

/// Расписание, уведомления, распознавание речи и картинок.
fn tools_routes() -> Router<AppState> {
    Router::new()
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
}

/// Профиль человека, тариф, боты и награды.
fn account_routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(me::get_me).patch(me::patch_me))
        .route("/me/settings", put(me::put_settings))
        .route("/me/entitlements", get(me::get_entitlements))
        .route("/me/features/{key}", get(me::get_feature))
        .route("/me/usage/{key}", post(me::post_usage))
        .route("/me/referrals", get(me::get_referrals))
        .route("/me/logins", get(me::list_logins))
        .route("/me/logins/{provider}", delete(me::remove_login))
        .route("/plans", get(catalog::list_plans))
        .route("/bots", get(catalog::list_bots))
        .route("/me/achievements", get(achievements::my_achievements))
        .route(
            "/achievements/art/{icon_id}/{rarity}",
            get(achievements::art),
        )
}

/// Главная сайта: сториз, новости, канал, оформление.
fn site_routes() -> Router<AppState> {
    Router::new()
        .route("/site/stories", get(stories::site_stories))
        .route("/site/stories/{slug}", get(stories::site_story))
        .route("/site/news", get(stories::site_news))
        .route("/site/channel", get(channel_posts::feed))
        .route(
            "/site/channel/{message_id}/titles",
            get(channel_posts::digest_titles),
        )
        .route("/site/popular", get(discover::popular))
        .route("/site/random", get(discover::random))
        .route("/site/appearance", get(site::get))
}

/// Каталог и живой поиск по источникам.
fn catalog_routes() -> Router<AppState> {
    Router::new()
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
}
