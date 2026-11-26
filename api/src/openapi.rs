use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
};

use crate::{auth::SERVICE_TOKEN_HEADER, error, routes};

#[derive(OpenApi)]
#[openapi(
    info(title = "Anime Hub API", description = "Внутренний API для Telegram-ботов."),
    paths(routes::health, routes::ping, routes::test_event),
    components(schemas(
        routes::HealthStatus,
        routes::Pong,
        routes::TestEventRequest,
        routes::TestEventAccepted,
        error::ErrorBody,
    )),
    modifiers(&SecurityAddon),
    tags((name = "system", description = "Служебные эндпоинты"))
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "service_token",
            SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::with_description(
                SERVICE_TOKEN_HEADER,
                "Токен сервиса (у каждого бота свой)",
            ))),
        );
    }
}
