//! Админка каталога (scope `admin`): здоровье источников, карантин, ручное закрепление и разрыв соответствий, удаление данных источника.
//! Каждое изменяющее действие пишется в `hub.audit_log`. Интерфейса поверх этого API нет (вне объёма): им пользуется владелец через curl.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::ingest::{self, PinRequest};
use crate::{
    error::ApiError,
    services::{
        events,
        providers::{ProviderStatus, Registry},
    },
};

/// Не больше записей карантина за один запрос.
pub const MAX_QUARANTINE_PAGE: i64 = 200;

#[derive(Debug, Serialize, ToSchema)]
pub struct ProvidersHealth {
    /// Все известные провайдеры: включённые — с возможностями и состоянием (выключатель, 429, счётчики), выключенные — только признак.
    pub providers: Vec<ProviderStatus>,
}

pub async fn health(registry: &Registry) -> ProvidersHealth {
    ProvidersHealth {
        providers: registry.health().await,
    }
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct QuarantineItem {
    pub id: i64,
    pub provider: String,
    pub external_id: String,
    /// `unknown_entity`, `ambiguous_match`, `id_conflict`, `parse_error`.
    pub kind: String,
    pub detail: Option<String>,
    /// Кандидаты на сопоставление (id тайтлов и причина), если они были.
    pub candidates: Value,
    /// `open`, `resolved`, `ignored`.
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct QuarantineList {
    pub items: Vec<QuarantineItem>,
    /// Сколько открытых записей всего (по фильтру провайдера).
    pub open_total: i64,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct QuarantineQuery {
    /// `open` (по умолчанию), `resolved`, `ignored`.
    pub status: Option<String>,
    pub provider: Option<String>,
    /// 1..=200, по умолчанию 50.
    pub limit: Option<i64>,
}

pub async fn quarantine(db: &PgPool, q: &QuarantineQuery) -> Result<QuarantineList, ApiError> {
    let status = q.status.as_deref().unwrap_or("open");
    if !["open", "resolved", "ignored"].contains(&status) {
        return Err(ApiError::invalid(
            "status must be open, resolved or ignored",
        ));
    }
    let limit = q.limit.unwrap_or(50).clamp(1, MAX_QUARANTINE_PAGE);
    let items: Vec<QuarantineItem> = sqlx::query_as(
        "select id, provider, external_id, kind, detail, candidates, status, created_at, resolved_at
         from catalog.quarantine
         where status = $1 and ($2::text is null or provider = $2)
         order by id desc limit $3",
    )
    .bind(status)
    .bind(&q.provider)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let open_total: i64 = sqlx::query_scalar(
        "select count(*) from catalog.quarantine where status = 'open' and ($1::text is null or provider = $1)",
    )
    .bind(&q.provider)
    .fetch_one(db)
    .await?;
    Ok(QuarantineList { items, open_total })
}

pub async fn ignore(db: &PgPool, actor: &str, id: i64) -> Result<(), ApiError> {
    if !ingest::ignore_quarantine(db, id, actor)
        .await
        .map_err(ApiError::internal)?
    {
        return Err(ApiError::NotFound(
            "no open quarantine record with this id".into(),
        ));
    }
    let mut conn = db.acquire().await?;
    events::audit(
        &mut conn,
        "admin",
        actor,
        "catalog.quarantine.ignore",
        "quarantine",
        &id.to_string(),
        None,
        None,
    )
    .await?;
    Ok(())
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PinBody {
    pub provider: String,
    /// Идентификатор тайтла у провайдера.
    pub external_id: String,
    /// Канонический тайтл, к которому привязываем.
    pub title_id: i64,
    /// Причина: попадает в журнал сопоставлений.
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UnlinkBody {
    pub provider: String,
    pub external_id: String,
}

fn check_provider(registry: &Registry, code: &str) -> Result<(), ApiError> {
    if registry.config().settings(code).is_none() {
        return Err(ApiError::invalid(format!("unknown provider {code}")));
    }
    Ok(())
}

pub async fn pin(
    db: &PgPool,
    registry: &Registry,
    actor: &str,
    body: &PinBody,
) -> Result<(), ApiError> {
    check_provider(registry, &body.provider)?;
    let external_id = body.external_id.trim();
    if external_id.is_empty() || external_id.len() > 64 {
        return Err(ApiError::invalid(
            "external_id is required (1..64 characters)",
        ));
    }
    let note = body
        .note
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty());
    if note.is_some_and(|n| n.chars().count() > 200) {
        return Err(ApiError::invalid("note is at most 200 characters"));
    }
    let enabled = |p: &str| registry.is_enabled(p);
    ingest::pin(
        db,
        registry.config(),
        &enabled,
        &PinRequest {
            provider: &body.provider,
            external_id,
            title_id: body.title_id,
            note,
            by: actor,
        },
    )
    .await
    .map_err(|e| {
        let msg = e.to_string();
        if msg.contains("title not found") {
            ApiError::NotFound(msg)
        } else if msg.contains("already has") {
            ApiError::Conflict(msg)
        } else {
            ApiError::internal(e)
        }
    })?;
    let mut conn = db.acquire().await?;
    events::audit(
        &mut conn,
        "admin",
        actor,
        "catalog.pin",
        "title",
        &body.title_id.to_string(),
        None,
        Some(json!({ "provider": body.provider, "external_id": external_id, "note": note })),
    )
    .await?;
    Ok(())
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UnlinkResult {
    /// Тайтл, от которого отвязали; пусто — такого соответствия не было.
    pub title_id: Option<i64>,
}

pub async fn unlink(
    db: &PgPool,
    registry: &Registry,
    actor: &str,
    body: &UnlinkBody,
) -> Result<UnlinkResult, ApiError> {
    check_provider(registry, &body.provider)?;
    let enabled = |p: &str| registry.is_enabled(p);
    let title_id = ingest::unlink(
        db,
        registry.config(),
        &enabled,
        &body.provider,
        body.external_id.trim(),
        actor,
    )
    .await
    .map_err(ApiError::internal)?;
    if let Some(t) = title_id {
        let mut conn = db.acquire().await?;
        events::audit(
            &mut conn,
            "admin",
            actor,
            "catalog.unlink",
            "title",
            &t.to_string(),
            Some(json!({ "provider": body.provider, "external_id": body.external_id })),
            None,
        )
        .await?;
    }
    Ok(UnlinkResult { title_id })
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PurgeBody {
    /// Должен совпасть с кодом провайдера в пути: защита от случайного вызова.
    pub confirm: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PurgeResult {
    /// Сколько тайтлов пересобрано без данных провайдера.
    pub rebuilt_titles: usize,
}

/// Удаление всех данных провайдера (требование правообладателя, отзыв Client ID). Необратимо: данные вернёт только повторная синхронизация.
pub async fn purge(
    db: &PgPool,
    registry: &Registry,
    actor: &str,
    code: &str,
    body: &PurgeBody,
) -> Result<PurgeResult, ApiError> {
    check_provider(registry, code)?;
    if body.confirm != code {
        return Err(ApiError::invalid(
            "confirm must repeat the provider code from the path",
        ));
    }
    let enabled = |p: &str| registry.is_enabled(p);
    let rebuilt_titles = ingest::purge_provider(db, registry.config(), &enabled, code)
        .await
        .map_err(ApiError::internal)?;
    let mut conn = db.acquire().await?;
    events::audit(
        &mut conn,
        "admin",
        actor,
        "catalog.purge_provider",
        "provider",
        code,
        None,
        Some(json!({ "rebuilt_titles": rebuilt_titles })),
    )
    .await?;
    Ok(PurgeResult { rebuilt_titles })
}

// ---------- франшизы ----------

use super::franchise_link::{self, DetachResult, DissolveResult};

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DetachBody {
    pub title_id: i64,
}

async fn title_exists(db: &PgPool, id: i64) -> Result<(), ApiError> {
    let ok: bool = sqlx::query_scalar("select exists (select 1 from catalog.titles where id = $1)")
        .bind(id)
        .fetch_one(db)
        .await?;
    if ok {
        Ok(())
    } else {
        Err(ApiError::NotFound("title not found".into()))
    }
}

/// Вынуть тайтл из франшизы и запретить ему автоматически к ней возвращаться (идемпотентно).
pub async fn franchise_detach(
    db: &PgPool,
    actor: &str,
    body: &DetachBody,
) -> Result<DetachResult, ApiError> {
    title_exists(db, body.title_id).await?;
    let mut tx = db.begin().await?;
    let result = franchise_link::detach(&mut tx, body.title_id)
        .await
        .map_err(ApiError::internal)?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "catalog.franchise_detach",
        "title",
        &body.title_id.to_string(),
        Some(json!({ "franchise_id": result.franchise_id })),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(result)
}

/// Снять запрет автоматической привязки тайтла к франшизам (идемпотентно); тайтл возвращается во франшизу по слагу, если он у записи есть.
pub async fn franchise_allow(db: &PgPool, actor: &str, title_id: i64) -> Result<(), ApiError> {
    title_exists(db, title_id).await?;
    let mut tx = db.begin().await?;
    franchise_link::allow(&mut tx, title_id)
        .await
        .map_err(ApiError::internal)?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "catalog.franchise_allow",
        "title",
        &title_id.to_string(),
        None,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Распустить франшизу и пересобрать её тайтлы по слагам Shikimori.
pub async fn franchise_dissolve(
    db: &PgPool,
    actor: &str,
    franchise_id: i64,
) -> Result<DissolveResult, ApiError> {
    let mut tx = db.begin().await?;
    let result = franchise_link::dissolve(&mut tx, franchise_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::NotFound("franchise not found".into()))?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "catalog.franchise_dissolve",
        "franchise",
        &franchise_id.to_string(),
        Some(json!({ "titles": result.titles, "rebuilt": result.rebuilt })),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(result)
}
