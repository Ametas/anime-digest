//! Часть контракта, которую отдаёт сервис публикаций. Общий `contracts/openapi.yaml` — это контракт API вместе с ней:
//! боты и админка видят один набор типов, а куда слать запрос, решают адрес бота и маршрут Caddy.
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::routes::channel_digest::get,
        crate::routes::channel_digest::save,
        crate::routes::channel_digest::test,
        crate::routes::channel_digest::publish,
        crate::routes::channel_digest::update,
        crate::routes::channel_digest::exchange,
        crate::routes::editorial::get,
        crate::routes::editorial::save,
        crate::routes::editorial::generate,
        crate::routes::editorial::note,
        crate::routes::editorial::withdraw,
        crate::routes::editorial::publish,
        crate::routes::editorial::remove,
        crate::routes::editorial::memory,
        crate::routes::editorial::forget,
        crate::routes::channel_posts::sync,
        crate::routes::editorial::history,
        crate::routes::editorial::schedule,
        crate::routes::editorial::save_schedule,
        crate::routes::editorial::topics,
        crate::routes::editorial::more_topics,
        crate::routes::editorial::topic,
        crate::routes::editorial::channel_topic,
        crate::routes::editorial::channel_votes,
        crate::routes::editorial::exchange
    ),
    components(schemas(
        crate::services::channel_digest::DigestSettings,
        crate::services::channel_digest::DigestStatus,
        crate::services::channel_digest::DigestTest,
        crate::services::channel_digest::DigestPublish,
        crate::services::channel_digest::DigestUpdate,
        crate::services::channel_digest::DigestRequest,
        crate::services::channel_digest::DigestReply,
        crate::services::channel_digest::DigestTask,
        crate::services::editorial::EditorialState,
        crate::services::editorial::EditorialMode,
        crate::services::editorial::EditorialSettings,
        crate::services::editorial::EditorialStatus,
        crate::services::editorial::EditorialPost,
        crate::services::editorial::EditorialGenerate,
        crate::services::editorial::EditorialRequest,
        crate::services::editorial::EditorialReply,
        crate::services::editorial::EditorialTask
    ))
)]
struct PublisherDoc;

/// Контракт целиком: API и сервис публикаций.
pub fn contract() -> utoipa::openapi::OpenApi {
    let mut doc = anime_api::openapi::ApiDoc::openapi();
    doc.merge(PublisherDoc::openapi());
    doc
}
