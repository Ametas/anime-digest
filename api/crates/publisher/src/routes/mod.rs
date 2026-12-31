//! Маршруты сервиса публикаций. Вход, права, журнал админки и учёт действий — те же слои, что у API (`anime_api::routes`).
pub mod channel_digest;
pub mod channel_posts;
pub mod editorial;

use anime_api::routes::Protected;
use axum::routing::{get, post, put};

/// Ручки сервиса по группам доступа.
pub fn routes() -> Protected {
    let bot = axum::Router::new()
        .route("/channel/digest", post(channel_digest::exchange))
        .route("/channel/posts", post(channel_posts::sync))
        .route("/channel/editorial", post(editorial::exchange))
        .route("/channel/editorial/topic", post(editorial::channel_topic))
        .route("/channel/editorial/votes", post(editorial::channel_votes));
    let admin = axum::Router::new()
        .route(
            "/admin/channel/digest",
            get(channel_digest::get).put(channel_digest::save),
        )
        .route("/admin/channel/digest/test", post(channel_digest::test))
        .route(
            "/admin/channel/digest/publish",
            post(channel_digest::publish),
        )
        .route("/admin/channel/digest/update", post(channel_digest::update))
        .route("/admin/editorial", get(editorial::get).put(editorial::save))
        .route("/admin/editorial/generate", post(editorial::generate))
        .route("/admin/editorial/note", post(editorial::note))
        .route("/admin/editorial/history", get(editorial::history))
        .route(
            "/admin/editorial/schedule",
            get(editorial::schedule).put(editorial::save_schedule),
        )
        .route("/admin/editorial/publish", post(editorial::publish))
        .route(
            "/admin/editorial/memory",
            get(editorial::memory).post(editorial::forget),
        )
        .route("/admin/editorial/remove", post(editorial::remove))
        .route("/admin/editorial/withdraw", post(editorial::withdraw))
        .route(
            "/admin/editorial/topics",
            get(editorial::topics).post(editorial::more_topics),
        )
        .route("/admin/editorial/topics/{id}", put(editorial::topic));
    Protected { bot, admin }
}
