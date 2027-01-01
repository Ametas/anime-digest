//! Команды дневника: доступ и предпросмотр черновика (`docs/voice-commands.md`).
//!
//! Тело запроса — слова человека, поэтому оно не попадает ни в тексты ошибок, ни в журналы, а ответы не кешируются ([`no_store`]).

use anime_mascots::Mascot;
use axum::{
    extract::{Request, rejection::BytesRejection},
    http::{HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::*;
use crate::services::diary::commands::{
    self, access,
    choose::MAX_OPTIONS,
    contract::{
        CommandAccess, CommandLang, CommandPreview, MAX_CHARS, MAX_ROWS, PER_MINUTE, PreviewCommand,
    },
};

/// Внешний слой ручек команд: `no-store` и на ошибках входа, до обработчика.
pub async fn no_store(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Доступны ли команды дневника и с какими границами. Распознавание речи здесь не проверяется.
#[utoipa::path(
    get,
    path = "/v1/me/diary/commands",
    operation_id = "diary_commands",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = CommandAccess),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Команды недоступны", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn command_access(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<CommandAccess>, ApiError> {
    let voice = access::require(&state, ctx.telegram_id).await?;
    Ok(Json(CommandAccess {
        languages: vec![CommandLang::Ru, CommandLang::En],
        mascot: Mascot::today(chrono::Utc::now()),
        voice,
        max_chars: MAX_CHARS,
        max_rows: MAX_ROWS,
        max_options: MAX_OPTIONS,
        requests_per_minute: PER_MINUTE,
    }))
}

/// Фраза или правка → черновик «было → станет». Ничего не записывает: сохраняют обычные ручки записей.
#[utoipa::path(
    post,
    path = "/v1/me/diary/commands/preview",
    operation_id = "preview_diary_command",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PreviewCommand,
    responses(
        (status = 200, body = CommandPreview),
        (status = 400, description = "Неверная схема, язык или выбор, которого вопрос не предлагал", body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Команды недоступны", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Тело больше 32 КиБ"),
        (status = 429, description = "Больше 30 запросов в минуту", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Источник выбранного тайтла недоступен", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn preview_command(
    State(state): State<AppState>,
    ctx: AuthContext,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    access::require(&state, ctx.telegram_id).await?;
    state
        .limiter
        .check("commands", &ctx.user_id.to_string(), PER_MINUTE)
        .await?;
    let body = match body {
        Ok(body) => body,
        Err(rejection) => return Ok(rejection.into_response()),
    };
    // ошибка разбора цитирует присланное, поэтому её текст не отдаём
    let req: PreviewCommand = serde_json::from_slice(&body)
        .map_err(|_| ApiError::invalid("the body does not match the schema"))?;
    let draft = commands::preview(&state, ctx.user_id, req).await?;
    Ok(Json(draft).into_response())
}
