//! Снимок подключений на один диалоговый ход, запуск разметки или выпуск.
//! Одноимённая запись в БД всегда сильнее окружения, включая удалённый ключ.
use super::{Gateway, Llm, LlmConfig, ModelSpec, Protocol, Provider};
use crate::{error::ApiError, services::events};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct Connections {
    pub writable: bool,
    pub items: Vec<Connection>,
    pub digest_model: Option<String>,
}
#[derive(Serialize, ToSchema)]
pub struct Connection {
    pub id: String,
    pub endpoint: String,
    pub protocol: String,
    pub models: Vec<String>,
    pub from_env: bool,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutConnection {
    pub id: String,
    pub endpoint: String,
    pub protocol: String,
    pub models: Vec<String>,
    pub api_key: Option<String>,
    #[serde(default)]
    pub remove: bool,
}
#[derive(FromRow)]
struct Stored {
    id: String,
    endpoint: String,
    protocol: String,
    models: Vec<String>,
    secret: Option<Vec<u8>>,
}
fn vault(cfg: &LlmConfig) -> Result<LessSafeKey, ApiError> {
    cfg.master_key
        .as_ref()
        .and_then(|s| STANDARD.decode(s).ok())
        .and_then(|k| UnboundKey::new(&AES_256_GCM, &k).ok())
        .map(LessSafeKey::new)
        .ok_or_else(|| ApiError::Conflict("LLM_MASTER_KEY is not configured".into()))
}
fn secret_error() -> ApiError {
    ApiError::internal(anyhow::anyhow!("cannot process LLM key"))
}
impl Stored {
    fn aad(&self) -> Aad<Vec<u8>> {
        Aad::from(format!("{}\n{}\n{}", self.id, self.protocol, self.endpoint).into_bytes())
    }
    fn seal(&mut self, cfg: &LlmConfig, key: &str) -> Result<(), ApiError> {
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).map_err(|_| secret_error())?;
        let mut bytes = key.as_bytes().to_vec();
        vault(cfg)?
            .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), self.aad(), &mut bytes)
            .map_err(|_| secret_error())?;
        self.secret = Some([nonce.as_slice(), &bytes].concat());
        Ok(())
    }
    fn open(&self, cfg: &LlmConfig) -> Result<Option<String>, ApiError> {
        let Some(mut data) = self.secret.clone() else {
            return Ok(None);
        };
        let (nonce, bytes) = data.split_at_mut_checked(12).ok_or_else(secret_error)?;
        let clear = vault(cfg)?
            .open_in_place(
                Nonce::try_assume_unique_for_key(nonce).map_err(|_| secret_error())?,
                self.aad(),
                bytes,
            )
            .map_err(|_| secret_error())?;
        Ok(Some(
            String::from_utf8(clear.to_vec()).map_err(|_| secret_error())?,
        ))
    }
}

fn legacy(cfg: &LlmConfig) -> Vec<Connection> {
    [
        (Provider::Anthropic, &cfg.anthropic_url, "anthropic"),
        (Provider::Gemini, &cfg.gemini_url, "gemini"),
        (Provider::Deepseek, &cfg.deepseek_url, "openai"),
    ]
    .into_iter()
    .filter(|(p, _, _)| cfg.key(*p).is_some())
    .map(|(p, url, protocol)| Connection {
        id: p.code().into(),
        endpoint: url.clone(),
        protocol: protocol.into(),
        from_env: true,
        models: cfg
            .models
            .iter()
            .filter(|m| m.provider == p)
            .map(|m| m.model.clone())
            .collect(),
    })
    .collect()
}
async fn rows(db: &PgPool) -> Result<Vec<Stored>, ApiError> {
    Ok(sqlx::query_as(
        "select id,endpoint,protocol,models,secret from arena.llm_connections order by id",
    )
    .fetch_all(db)
    .await?)
}
pub async fn selected(db: &PgPool) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar("select model from hub.digest_settings")
        .fetch_one(db)
        .await?)
}
pub async fn list(db: &PgPool, base: &Llm) -> Result<Connections, ApiError> {
    let cfg = base.config();
    let mut items = legacy(cfg);
    for r in rows(db).await? {
        items.retain(|v| v.id != r.id);
        if r.secret.is_some() {
            items.push(Connection {
                id: r.id,
                endpoint: r.endpoint,
                protocol: r.protocol,
                models: r.models,
                from_env: false,
            })
        }
    }
    Ok(Connections {
        items,
        writable: vault(cfg).is_ok(),
        digest_model: selected(db).await?,
    })
}

pub async fn load(db: &PgPool, base: &Llm) -> Result<Llm, ApiError> {
    let stored = rows(db).await?;
    if stored.is_empty() {
        return Ok(base.clone());
    }
    let mut cfg = base.config().clone();
    cfg.models
        .retain(|m| !stored.iter().any(|r| r.id == m.provider.code()));
    for r in stored {
        let key = r.open(&cfg)?;
        let provider = match r.id.as_str() {
            "anthropic" => {
                cfg.anthropic_key = key.clone();
                cfg.anthropic_url = r.endpoint.clone();
                Provider::Anthropic
            }
            "gemini" => {
                cfg.gemini_key = key.clone();
                cfg.gemini_url = r.endpoint.clone();
                Provider::Gemini
            }
            "deepseek" => {
                cfg.deepseek_key = key.clone();
                Provider::Deepseek
            }
            _ => Provider::Deepseek,
        };
        let Some(key) = key else { continue };
        for model in r.models {
            let id = if provider == Provider::Anthropic {
                model.clone()
            } else {
                format!("{}:{model}", r.id)
            };
            if provider == Provider::Deepseek {
                let protocol = match r.protocol.as_str() {
                    "messages" => Protocol::Messages,
                    "messages_bearer" => Protocol::MessagesBearer,
                    _ => Protocol::OpenAi,
                };
                cfg.gateways.insert(
                    id.clone(),
                    Gateway {
                        key: key.clone(),
                        endpoint: r.endpoint.clone(),
                        protocol,
                    },
                );
            }
            let price = if provider == Provider::Anthropic {
                super::config::anthropic_price(&model)
            } else {
                base.config().model(&id).and_then(|m| m.price)
            };
            cfg.models.push(ModelSpec {
                id,
                provider,
                model,
                price,
            });
        }
    }
    // Сохраняем порядок старых моделей для выбора по умолчанию при переносе из окружения.
    cfg.models.sort_by_key(|m| {
        base.config()
            .models
            .iter()
            .position(|v| v.id == m.id)
            .unwrap_or(usize::MAX)
    });
    Ok(base.with_config(cfg))
}

fn validate(body: &PutConnection) -> Result<(), ApiError> {
    let valid = match body.protocol.as_str() {
        "anthropic" => body.id == "anthropic",
        "gemini" => body.id == "gemini",
        "openai" | "messages" | "messages_bearer" => {
            !matches!(body.id.as_str(), "anthropic" | "gemini")
        }
        _ => false,
    };
    if !valid
        || body.id.is_empty()
        || body.id.len() > 64
        || !body
            .id
            .chars()
            .all(|c| c.is_alphanumeric() || "-_.".contains(c))
    {
        return Err(ApiError::invalid("invalid connection name or protocol"));
    }
    if body.remove {
        return Ok(());
    }
    let url = url::Url::parse(&body.endpoint).map_err(|_| ApiError::invalid("invalid base URL"))?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || body.endpoint.len() > 512
        || !url.domain().is_some_and(|d| {
            d.contains('.') && !d.ends_with(".localhost") && !d.ends_with(".local")
        })
        || body.endpoint.ends_with("/messages")
        || body.endpoint.ends_with("/chat/completions")
    {
        return Err(ApiError::invalid(
            "expected HTTPS base URL without credentials or method",
        ));
    }
    if body.models.is_empty()
        || body.models.len() > 40
        || body.models.iter().enumerate().any(|(i, m)| {
            m.is_empty()
                || m.len() > 180
                || m.contains("..")
                || m.starts_with('/')
                || body.models[..i].contains(m)
                || !m
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-/:@".contains(c))
                || (body.id == "anthropic" && m.contains(':'))
        })
    {
        return Err(ApiError::invalid("invalid or duplicate model"));
    }
    Ok(())
}

pub async fn save(
    db: &PgPool,
    base: &Llm,
    actor: i64,
    mut body: PutConnection,
) -> Result<(), ApiError> {
    let cfg = base.config();
    vault(cfg)?;
    body.endpoint = body.endpoint.trim().trim_end_matches('/').to_owned();
    if body.protocol == "anthropic" && body.endpoint.ends_with("/v1") {
        body.endpoint.truncate(body.endpoint.len() - 3);
    }
    validate(&body)?;
    let mut tx = db.begin().await?;
    sqlx::query("select singleton from hub.digest_settings for update")
        .execute(&mut *tx)
        .await?;
    let old: Option<Stored> = sqlx::query_as(
        "select id,endpoint,protocol,models,secret from arena.llm_connections where id=$1",
    )
    .bind(&body.id)
    .fetch_optional(&mut *tx)
    .await?;
    if body.id == "anthropic"
        && sqlx::query_scalar::<_, bool>(
            "select exists(select from catalog.tag_runs where mode='batch' and status='running')",
        )
        .fetch_one(&mut *tx)
        .await?
    {
        return Err(ApiError::Conflict("active batch".into()));
    }
    let mut row = Stored {
        id: body.id,
        protocol: body.protocol,
        endpoint: body.endpoint,
        models: body.models,
        secret: None,
    };
    if !body.remove {
        if let Some(key) = body
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            if key.len() > 4096 || !key.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(ApiError::invalid("invalid API key"));
            }
            row.seal(cfg, key)?;
        } else if let Some(old) = old {
            if row.endpoint == old.endpoint && row.protocol == old.protocol {
                row.secret = old.secret
            }
        } else if let Some(source) = legacy(cfg)
            .iter()
            .find(|v| v.id == row.id && v.endpoint == row.endpoint && v.protocol == row.protocol)
        {
            let provider = match source.id.as_str() {
                "anthropic" => Provider::Anthropic,
                "gemini" => Provider::Gemini,
                _ => Provider::Deepseek,
            };
            if let Some(key) = cfg.key(provider) {
                row.seal(cfg, key)?;
            }
        }
        if row.secret.is_none() {
            return Err(ApiError::invalid("new API key required"));
        }
    } else {
        row.models.clear();
        row.endpoint.clear();
    }
    sqlx::query("insert into arena.llm_connections(id,endpoint,protocol,models,secret) values($1,$2,$3,$4,$5)
        on conflict(id) do update set endpoint=excluded.endpoint,protocol=excluded.protocol,models=excluded.models,secret=excluded.secret")
        .bind(&row.id).bind(&row.endpoint).bind(&row.protocol).bind(&row.models).bind(&row.secret).execute(&mut *tx).await?;
    events::audit(
        &mut tx,
        "admin",
        &actor.to_string(),
        "llm.connection",
        "connection",
        &row.id,
        None,
        Some(
            serde_json::json!({"protocol":row.protocol,"removed":body.remove,"models":row.models}),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn set_digest(
    db: &PgPool,
    base: &Llm,
    actor: i64,
    model: Option<String>,
) -> Result<(), ApiError> {
    if let Some(id) = &model
        && load(db, base).await?.config().model(id).is_none()
    {
        return Err(ApiError::invalid("unknown model"));
    }
    let mut tx = db.begin().await?;
    sqlx::query("update hub.digest_settings set model=$1")
        .bind(&model)
        .execute(&mut *tx)
        .await?;
    events::audit(
        &mut tx,
        "admin",
        &actor.to_string(),
        "llm.digest",
        "channel",
        "morning",
        None,
        Some(serde_json::json!({"model":model})),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
