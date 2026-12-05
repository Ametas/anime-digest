//! Passkey (WebAuthn) администраторов: вход в админку и управление ключами (`docs/web-design.md`, §6.4б).
//!
//! * вход: `POST /v1/auth/access/passkey/options` и `/verify` — для администратора, уже вошедшего на сайт (cookie сессии). Пока у него есть
//!   хотя бы один ключ, сессию админки открывает только он; подтверждение пользователя (биометрия или PIN) обязательно;
//! * ключи: `/v1/admin/passkeys` под админской сессией — список, добавление в два шага (параметры, затем ответ браузера), удаление.
//!   Каждое изменение пишется в `hub.audit_log`.
//!
//! Вызов (challenge) одноразовый и живёт 5 минут в Redis; на администратора и вид операции приходится один, повтор заменяет прежний.
//! Криптографическую часть проверяет [`crate::auth::webauthn`], хранение — [`crate::services::admin_passkeys`].

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::ToSchema;

use super::auth_admin::{open_admin_session, site_admin};
use crate::{
    auth::{
        AdminUser, admin_principal_name, session, web,
        webauthn::{self, Expect},
    },
    error::{ApiError, Problem},
    services::admin_passkeys::{self, PasskeyView},
    state::AppState,
};

const CHALLENGE_TTL_SECS: i64 = 300;
/// Предел длины любого поля ответа браузера (base64url): ответы на практике — сотни байт.
const MAX_FIELD_LEN: usize = 8192;
const RP_NAME: &str = "Anime Hub";

/// Сколько passkey у администратора (для состояния доступа и выбора способа входа).
pub(super) async fn count(state: &AppState, telegram_id: i64) -> Result<i64, ApiError> {
    admin_passkeys::count(&state.db, telegram_id).await
}

/// Параметры для `navigator.credentials.create` / `.get`: поля — как в WebAuthn JSON, двоичные значения в base64url.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyOptions {
    #[schema(value_type = Object)]
    pub options: Value,
}

/// Ответ `navigator.credentials.get`, поля в base64url.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyLoginBody {
    pub id: String,
    pub client_data_json: String,
    pub authenticator_data: String,
    pub signature: String,
}

/// Ответ `navigator.credentials.create`, поля в base64url, и имя ключа для списка.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyRegisterBody {
    /// Как назвать ключ в списке (1–64 символа), например «Рабочий ноутбук».
    pub name: String,
    pub id: String,
    pub client_data_json: String,
    pub attestation_object: String,
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn unb64(field: &str) -> Result<Vec<u8>, ApiError> {
    if field.len() > MAX_FIELD_LEN {
        return Err(ApiError::invalid("field is too long"));
    }
    URL_SAFE_NO_PAD
        .decode(field)
        .map_err(|_| ApiError::invalid("field is not base64url"))
}

fn rejected() -> ApiError {
    ApiError::LoginRejected { reason: "passkey" }
}

fn relying_party(headers: &HeaderMap) -> Result<(String, String), ApiError> {
    web::relying_party(headers)
        .ok_or_else(|| ApiError::Forbidden("a same-origin https request is required".into()))
}

fn challenge_key(state: &AppState, kind: &str, telegram_id: i64) -> String {
    format!("{}admin:pk:{kind}:{telegram_id}", state.config.rate.prefix)
}

/// Новый вызов: 32 случайных байта в base64url. Прежний вызов этого администратора и вида заменяется.
async fn issue_challenge(
    state: &AppState,
    kind: &str,
    telegram_id: i64,
) -> Result<String, ApiError> {
    let challenge = session::new_token()?;
    let mut redis = state.redis.clone();
    redis::cmd("SET")
        .arg(challenge_key(state, kind, telegram_id))
        .arg(&challenge)
        .arg("EX")
        .arg(CHALLENGE_TTL_SECS)
        .query_async::<()>(&mut redis)
        .await
        .map_err(ApiError::internal)?;
    Ok(challenge)
}

/// Забирает вызов (одноразово): повторный ответ с тем же вызовом не пройдёт.
async fn take_challenge(
    state: &AppState,
    kind: &str,
    telegram_id: i64,
) -> Result<Option<String>, ApiError> {
    let mut redis = state.redis.clone();
    redis::cmd("GETDEL")
        .arg(challenge_key(state, kind, telegram_id))
        .query_async(&mut redis)
        .await
        .map_err(ApiError::internal)
}

fn credential_list(ids: &[Vec<u8>]) -> Vec<Value> {
    ids.iter()
        .map(|id| json!({ "type": "public-key", "id": b64(id) }))
        .collect()
}

fn reject_log(kind: &str, reason: webauthn::Reject) -> ApiError {
    tracing::info!(?reason, kind, "passkey rejected");
    rejected()
}

// ---------- вход ----------

/// Параметры входа по passkey для администратора, вошедшего на сайт. Нет ключей — `409` (сессию открывает `/v1/auth/access/session`).
#[utoipa::path(
    post,
    path = "/v1/auth/access/passkey/options",
    operation_id = "admin_passkey_login_options",
    tag = "auth",
    security(),
    responses(
        (status = 200, body = PasskeyOptions),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub`, чужой Origin или не https", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Не вошёл, не администратор или вход в админку не настроен", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "У администратора нет ни одного passkey", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn login_options(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<PasskeyOptions>, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    let (_, rp_id) = relying_party(&headers)?;
    state
        .limiter
        .check("admin-login", &web::client_ip(&headers), 30)
        .await?;
    let admin = site_admin(&state, &headers, true).await?;
    let ids = admin_passkeys::credential_ids(&state.db, admin.telegram_id).await?;
    if ids.is_empty() {
        return Err(ApiError::Conflict("no passkeys are registered".into()));
    }
    let challenge = issue_challenge(&state, "login", admin.telegram_id).await?;
    Ok(Json(PasskeyOptions {
        options: json!({
            "challenge": challenge,
            "rpId": rp_id,
            "timeout": 120_000,
            "userVerification": "required",
            "allowCredentials": credential_list(&ids),
        }),
    }))
}

/// Ответ браузера на вход: проверяет подпись ключом администратора и открывает админскую сессию (cookie `__Host-admin`).
#[utoipa::path(
    post,
    path = "/v1/auth/access/passkey/verify",
    operation_id = "admin_passkey_login_verify",
    tag = "auth",
    security(),
    request_body = PasskeyLoginBody,
    responses(
        (status = 204, description = "Админская сессия открыта: cookie `__Host-admin`"),
        (status = 401, description = "Ключ не прошёл проверку; `code = login_rejected`, `extra.reason = passkey`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Нет заголовка `X-Requested-With: anime-hub`, чужой Origin или не https", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Не вошёл, не администратор или вход в админку не настроен", body = Problem, content_type = "application/problem+json"),
        (status = 429, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn login_verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<PasskeyLoginBody>,
) -> Result<Response, ApiError> {
    web::check_csrf(&Method::POST, &headers)?;
    let (origin, rp_id) = relying_party(&headers)?;
    state
        .limiter
        .check("admin-login", &web::client_ip(&headers), 30)
        .await?;
    let admin = site_admin(&state, &headers, true).await?;
    let challenge = take_challenge(&state, "login", admin.telegram_id)
        .await?
        .ok_or_else(rejected)?;

    let credential_id = unb64(&body.id)?;
    let key = admin_passkeys::find(&state.db, admin.telegram_id, &credential_id)
        .await?
        .ok_or_else(rejected)?;
    let new_count = webauthn::verify_assertion(
        &unb64(&body.client_data_json)?,
        &unb64(&body.authenticator_data)?,
        &unb64(&body.signature)?,
        &key.public_key,
        u32::try_from(key.sign_count).unwrap_or(u32::MAX),
        &Expect {
            challenge: &challenge,
            origin: &origin,
            rp_id: &rp_id,
        },
    )
    .map_err(|r| reject_log("login", r))?;
    admin_passkeys::touch(&state.db, key.id, new_count).await?;
    open_admin_session(&state, &admin).await
}

// ---------- ключи (админская сессия) ----------

/// Ключи администратора.
#[utoipa::path(
    get,
    path = "/v1/admin/passkeys",
    operation_id = "admin_passkeys_list",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = Vec<PasskeyView>), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn list(
    State(state): State<AppState>,
    Extension(admin): Extension<AdminUser>,
) -> Result<Json<Vec<PasskeyView>>, ApiError> {
    Ok(Json(
        admin_passkeys::list(&state.db, admin.telegram_id).await?,
    ))
}

/// Параметры для добавления ключа (шаг 1): вызов, RP и уже зарегистрированные ключи, чтобы не заводить один и тот же дважды.
#[utoipa::path(
    post,
    path = "/v1/admin/passkeys/options",
    operation_id = "admin_passkeys_options",
    tag = "admin",
    security(("service_token" = [])),
    responses((status = 200, body = PasskeyOptions), (status = 403, body = Problem, content_type = "application/problem+json"))
)]
pub async fn register_options(
    State(state): State<AppState>,
    headers: HeaderMap,
    Extension(admin): Extension<AdminUser>,
) -> Result<Json<PasskeyOptions>, ApiError> {
    let (_, rp_id) = relying_party(&headers)?;
    let ids = admin_passkeys::credential_ids(&state.db, admin.telegram_id).await?;
    let challenge = issue_challenge(&state, "reg", admin.telegram_id).await?;
    let handle = format!("tg{}", admin.telegram_id);
    Ok(Json(PasskeyOptions {
        options: json!({
            "challenge": challenge,
            "rp": { "id": rp_id, "name": RP_NAME },
            "user": { "id": b64(handle.as_bytes()), "name": handle, "displayName": handle },
            // только ES256: его умеют платформенные ключи и аппаратные токены, а проверка сервера ограничена им
            "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }],
            "timeout": 120_000,
            "attestation": "none",
            "authenticatorSelection": { "residentKey": "preferred", "userVerification": "required" },
            "excludeCredentials": credential_list(&ids),
        }),
    }))
}

/// Добавление ключа (шаг 2): проверяет ответ браузера и сохраняет ключ. Не больше 10 ключей на администратора.
#[utoipa::path(
    post,
    path = "/v1/admin/passkeys",
    operation_id = "admin_passkeys_add",
    tag = "admin",
    security(("service_token" = [])),
    request_body = PasskeyRegisterBody,
    responses(
        (status = 201, body = PasskeyView),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Ответ не прошёл проверку; `extra.reason = passkey`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Ключ уже зарегистрирован или достигнут предел", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Extension(admin): Extension<AdminUser>,
    Json(body): Json<PasskeyRegisterBody>,
) -> Result<Response, ApiError> {
    let (origin, rp_id) = relying_party(&headers)?;
    let challenge = take_challenge(&state, "reg", admin.telegram_id)
        .await?
        .ok_or_else(rejected)?;
    let new = webauthn::verify_registration(
        &unb64(&body.client_data_json)?,
        &unb64(&body.attestation_object)?,
        &Expect {
            challenge: &challenge,
            origin: &origin,
            rp_id: &rp_id,
        },
    )
    .map_err(|r| reject_log("register", r))?;
    // Идентификатор из ответа браузера должен быть тем же, что внутри подписанных данных.
    if unb64(&body.id)? != new.credential_id {
        return Err(rejected());
    }
    let view = admin_passkeys::add(
        &state.db,
        &admin_principal_name(admin.telegram_id),
        admin.telegram_id,
        &body.name,
        &new.credential_id,
        &new.public_key,
        new.sign_count,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(view)).into_response())
}

/// Удаление своего ключа. Не осталось ни одного — сессию админки снова можно открыть подтверждением входа на сайт.
#[utoipa::path(
    delete,
    path = "/v1/admin/passkeys/{id}",
    operation_id = "admin_passkeys_remove",
    tag = "admin",
    security(("service_token" = [])),
    params(("id" = i64, Path, description = "Идентификатор ключа из списка")),
    responses((status = 204), (status = 404, body = Problem, content_type = "application/problem+json"))
)]
pub async fn remove(
    State(state): State<AppState>,
    Extension(admin): Extension<AdminUser>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    admin_passkeys::remove(
        &state.db,
        &admin_principal_name(admin.telegram_id),
        admin.telegram_id,
        id,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
