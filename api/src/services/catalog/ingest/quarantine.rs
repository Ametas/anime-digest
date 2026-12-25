use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarantineKind {
    UnknownEntity,
    AmbiguousMatch,
    IdConflict,
    ParseError,
}

impl QuarantineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnknownEntity => "unknown_entity",
            Self::AmbiguousMatch => "ambiguous_match",
            Self::IdConflict => "id_conflict",
            Self::ParseError => "parse_error",
        }
    }
}

/// Чья запись: источник, вид и номер. Номера аниме и манги у источника пересекаются, поэтому без вида запись не опознать.
#[derive(Clone, Copy)]
pub(super) struct Origin<'a> {
    pub(super) provider: &'a str,
    pub(super) media: MediaType,
    pub(super) ext: &'a str,
}

impl<'a> From<&'a SourceTitle> for Origin<'a> {
    fn from(rec: &'a SourceTitle) -> Self {
        Self {
            provider: &rec.provider,
            media: rec.media,
            ext: &rec.external_id,
        }
    }
}

pub(super) async fn quarantined(
    tx: &mut PgConnection,
    of: Origin<'_>,
    kind: QuarantineKind,
    detail: &str,
    candidates: Value,
    payload: &Value,
) -> Result<Outcome> {
    quarantine(tx, of, kind, detail, candidates, payload).await?;
    Ok(Outcome::Quarantined(kind))
}

pub(super) async fn quarantine(
    tx: &mut PgConnection,
    of: Origin<'_>,
    kind: QuarantineKind,
    detail: &str,
    candidates: Value,
    payload: &Value,
) -> Result<()> {
    sqlx::query(
        "insert into catalog.quarantine (provider, media_type, external_id, kind, detail, candidates, payload)
         values ($1, $2, $3, $4, $5, $6, $7)
         on conflict (provider, media_type, external_id, kind) where status = 'open'
         do update set detail = excluded.detail, candidates = excluded.candidates, payload = excluded.payload",
    )
    .bind(of.provider)
    .bind(of.media.as_str())
    .bind(of.ext)
    .bind(kind.as_str())
    .bind(detail)
    .bind(candidates)
    .bind(payload)
    .execute(tx)
    .await?;
    Ok(())
}

/// Запись, которую адаптер не смог разобрать: в карантин (`parse_error`), синхронизацию не роняем.
pub async fn ingest_bad(db: &PgPool, provider: &str, bad: &BadRecord) -> Result<()> {
    ingest_bad_of(db, MediaType::Anime, provider, bad).await
}

pub async fn ingest_bad_of(
    db: &PgPool,
    media: MediaType,
    provider: &str,
    bad: &BadRecord,
) -> Result<()> {
    let ext = bad
        .external_id
        .clone()
        .map(|e| e.trim_matches('"').to_string())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| format!("hash:{}", payload_hash(&bad.payload)));
    let mut tx = db.begin().await?;
    quarantine(
        &mut tx,
        Origin {
            provider,
            media,
            ext: &ext,
        },
        QuarantineKind::ParseError,
        &bad.error,
        json!([]),
        &bad.payload,
    )
    .await?;
    tx.commit().await?;
    tracing::warn!(provider, external_id = %ext, error = %bad.error, "record quarantined: cannot parse");
    Ok(())
}

/// Повторно сопоставляет открытые записи `unknown_entity`: нужный тайтл мог появиться из другого источника. Возвращает число разобранных.
pub async fn resolve_quarantine(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    limit: i64,
) -> Result<usize> {
    let rows = sqlx::query(
        "select id, payload from catalog.quarantine where status = 'open' and kind = 'unknown_entity' and payload is not null order by id limit $1",
    )
    .bind(limit)
    .fetch_all(db)
    .await?;
    let mut resolved = 0;
    for r in rows {
        let payload: Value = r.get("payload");
        let Ok(rec) = serde_json::from_value::<SourceTitle>(payload) else {
            continue;
        };
        if let Outcome::Created(_)
        | Outcome::Linked(_)
        | Outcome::Updated(_)
        | Outcome::Unchanged(_) = ingest_title(db, cfg, enabled, &rec).await?
        {
            resolved += 1;
        }
    }
    Ok(resolved)
}

/// Закрыть запись карантина без привязки (`ignored`).
pub async fn ignore_quarantine(db: &PgPool, id: i64, by: &str) -> Result<bool> {
    Ok(sqlx::query("update catalog.quarantine set status = 'ignored', resolved_at = now(), resolution = $2 where id = $1 and status = 'open'")
        .bind(id)
        .bind(json!({ "by": by }))
        .execute(db)
        .await?
        .rows_affected()
        > 0)
}
