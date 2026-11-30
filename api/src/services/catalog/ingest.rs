//! Приём записей источников в каталог (docs/catalog-providers-design.md §4–§7).
//!
//! Поток для одной записи [`SourceTitle`]: ручное закрепление → существующее соответствие → перекрёстные id → (нет совпадений) создание или карантин.
//! Автоматической склейки по названию нет: совпадение названий только даёт кандидатов для ручного разбора. Всё делается в одной транзакции
//! (соответствия, запись источника, пересборка тайтла, расписание), а гонка двух воркеров за один тайтл сводится к нарушению уникальности,
//! после которого приём повторяется и находит уже созданный тайтл. Пересборка итогового тайтла берёт записи из `catalog.source_records`
//! и сеть не использует.

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, Row};

use super::merge::{self, Current, Merged, Stored, genre_slug};
use crate::services::providers::{
    BadRecord, NameKind, ProvidersConfig, ScheduleEvent, ScheduleKind, SourceTitle, TimePrecision,
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Создан новый тайтл.
    Created(i64),
    /// Запись привязана к существующему тайтлу впервые.
    Linked(i64),
    /// Запись обновлена, тайтл пересобран.
    Updated(i64),
    /// Запись не изменилась.
    Unchanged(i64),
    /// Запись отправлена в карантин.
    Quarantined(QuarantineKind),
}

impl Outcome {
    pub fn title_id(self) -> Option<i64> {
        match self {
            Self::Created(id) | Self::Linked(id) | Self::Updated(id) | Self::Unchanged(id) => {
                Some(id)
            }
            Self::Quarantined(_) => None,
        }
    }
}

const MEDIA: &str = "anime";

fn is_unique_violation(e: &anyhow::Error) -> bool {
    e.chain()
        .filter_map(|c| c.downcast_ref::<sqlx::Error>())
        .any(|e| matches!(e, sqlx::Error::Database(d) if d.code().as_deref() == Some("23505")))
}

fn payload_hash(v: &Value) -> String {
    let digest = Sha256::digest(v.to_string().as_bytes());
    digest.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// Принимает запись источника. Гонка с другим воркером разрешается повтором.
pub async fn ingest_title(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    rec: &SourceTitle,
) -> Result<Outcome> {
    let mut last = None;
    for _ in 0..3 {
        let mut tx = db.begin().await?;
        match try_ingest(&mut tx, cfg, enabled, rec).await {
            Ok(outcome) => {
                tx.commit().await?;
                return Ok(outcome);
            }
            Err(e) if is_unique_violation(&e) => {
                tx.rollback().await.ok();
                last = Some(e);
            }
            Err(e) => {
                tx.rollback().await.ok();
                return Err(e);
            }
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("ingest retries exhausted")))
}

async fn try_ingest(
    tx: &mut PgConnection,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    rec: &SourceTitle,
) -> Result<Outcome> {
    let outcome = try_ingest_record(tx, cfg, enabled, rec).await?;
    // Франшиза, о которой сообщила сама запись (слаг Shikimori): тайтл привязывается к ней в той же транзакции, старые тайтлы подтягиваются.
    if let (Some(title_id), Some(key)) = (outcome.title_id(), rec.franchise.as_deref()) {
        super::franchise_link::link(tx, &rec.provider, key, &[title_id]).await?;
    }
    Ok(outcome)
}

async fn try_ingest_record(
    tx: &mut PgConnection,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    rec: &SourceTitle,
) -> Result<Outcome> {
    if rec.external_id.trim().is_empty() {
        bail!("record without external id");
    }
    let settings = cfg
        .settings(&rec.provider)
        .with_context(|| format!("unknown provider {}", rec.provider))?;
    let provider = rec.provider.as_str();
    let ext = rec.external_id.as_str();
    // Блокируются все идентификаторы записи (свой и перекрёстные) в фиксированном порядке: два воркера, которые принимают разные записи
    // одного и того же аниме (общий id MyAnimeList), выстраиваются в очередь, и второй находит тайтл, созданный первым.
    let mut keys: BTreeSet<String> = BTreeSet::new();
    keys.insert(format!("{provider}:{ext}"));
    keys.extend(
        rec.cross_ids
            .iter()
            .map(|c| format!("{}:{}", c.provider, c.id)),
    );
    for key in &keys {
        sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(key)
            .execute(&mut *tx)
            .await?;
    }
    let payload = serde_json::to_value(rec)?;

    // 1–2. ручное закрепление, затем существующее соответствие
    let pinned: Option<i64> = sqlx::query_scalar(
        "select title_id from catalog.match_overrides where kind = 'pin' and provider = $1 and media_type = $2 and external_id = $3",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
    .fetch_optional(&mut *tx)
    .await?;
    let existing: Option<i64> = sqlx::query_scalar(
        "select title_id from catalog.title_external_ids where provider = $1 and media_type = $2 and external_id = $3",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
    .fetch_optional(&mut *tx)
    .await?;

    // 3. перекрёстные id (без запрещённых `block`)
    let cross: Vec<(String, String)> = rec
        .cross_ids
        .iter()
        .map(|c| (c.provider.clone(), c.id.clone()))
        .collect();
    let cross_providers: Vec<String> = cross.iter().map(|c| c.0.clone()).collect();
    let cross_ids: Vec<String> = cross.iter().map(|c| c.1.clone()).collect();
    let candidates: Vec<i64> = sqlx::query_scalar(
        "select distinct e.title_id
         from catalog.title_external_ids e
         join unnest($1::text[], $2::text[]) as c(p, i) on e.provider = c.p and e.external_id = c.i
         where e.media_type = $3
           and not exists (select 1 from catalog.match_overrides b
                           where b.kind = 'block' and b.provider = $4 and b.media_type = $3 and b.external_id = $5 and b.title_id = e.title_id)
         order by 1",
    )
    .bind(&cross_providers)
    .bind(&cross_ids)
    .bind(MEDIA)
    .bind(provider)
    .bind(ext)
    .fetch_all(&mut *tx)
    .await?;

    let (title_id, created, was_linked) = match pinned.or(existing) {
        Some(t) => {
            // перекрёстный id указывает на другой тайтл: чужую привязку не делаем, а разбор оставляем человеку
            let others: Vec<i64> = candidates.iter().copied().filter(|c| *c != t).collect();
            if !others.is_empty() {
                quarantine(
                    &mut *tx,
                    provider,
                    ext,
                    QuarantineKind::IdConflict,
                    "cross id points to another title; kept the existing mapping",
                    json!(
                        others
                            .iter()
                            .map(|id| json!({ "title_id": id }))
                            .collect::<Vec<_>>()
                    ),
                    &payload,
                )
                .await?;
            }
            (t, false, existing == Some(t))
        }
        None => match candidates.as_slice() {
            [] => {
                if !rec.is_displayable() {
                    return quarantined(
                        &mut *tx,
                        provider,
                        ext,
                        QuarantineKind::ParseError,
                        "record has no name or release status",
                        json!([]),
                        &payload,
                    )
                    .await;
                }
                let similar = similar_titles(&mut *tx, rec).await?;
                if similar.as_array().is_some_and(|a| !a.is_empty()) {
                    return quarantined(
                        &mut *tx,
                        provider,
                        ext,
                        QuarantineKind::AmbiguousMatch,
                        "no shared id, but similar titles exist",
                        similar,
                        &payload,
                    )
                    .await;
                }
                if !settings.can_create_titles {
                    return quarantined(
                        &mut *tx,
                        provider,
                        ext,
                        QuarantineKind::UnknownEntity,
                        "title is not in the catalog and this provider cannot create titles",
                        json!([]),
                        &payload,
                    )
                    .await;
                }
                (create_title(&mut *tx, rec).await?, true, false)
            }
            [t] => {
                let own: Option<String> = sqlx::query_scalar(
                    "select external_id from catalog.title_external_ids where title_id = $1 and provider = $2",
                )
                .bind(t)
                .bind(provider)
                .fetch_optional(&mut *tx)
                .await?;
                if let Some(own) = own.filter(|o| o != ext) {
                    return quarantined(
                        &mut *tx,
                        provider,
                        ext,
                        QuarantineKind::IdConflict,
                        &format!("title {t} already has {provider} id {own}"),
                        json!([{ "title_id": t }]),
                        &payload,
                    )
                    .await;
                }
                (*t, false, false)
            }
            many => {
                return quarantined(
                    &mut *tx,
                    provider,
                    ext,
                    QuarantineKind::IdConflict,
                    "cross ids point to different titles",
                    json!(
                        many.iter()
                            .map(|id| json!({ "title_id": id }))
                            .collect::<Vec<_>>()
                    ),
                    &payload,
                )
                .await;
            }
        },
    };

    // 4. соответствия: свой id и перекрёстные
    link(
        &mut *tx,
        title_id,
        provider,
        ext,
        rec.url.as_deref(),
        "provider",
    )
    .await?;
    for (q, id) in &cross {
        if q == provider {
            continue;
        }
        let inserted = sqlx::query(
            "insert into catalog.title_external_ids (title_id, provider, media_type, external_id, origin)
             select $1, $2, $3, $4, 'crossref' where exists (select 1 from catalog.providers where code = $2)
             on conflict do nothing",
        )
        .bind(title_id)
        .bind(q)
        .bind(MEDIA)
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if inserted == 0 {
            let owner: Option<i64> = sqlx::query_scalar(
                "select title_id from catalog.title_external_ids where provider = $1 and media_type = $2 and external_id = $3",
            )
            .bind(q)
            .bind(MEDIA)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
            if owner.is_some_and(|o| o != title_id) {
                quarantine(
                    &mut *tx,
                    provider,
                    ext,
                    QuarantineKind::IdConflict,
                    &format!("cross id {q}:{id} belongs to another title"),
                    json!([{ "title_id": owner }]),
                    &payload,
                )
                .await?;
            }
        }
    }

    // 5. запись источника
    let hash = payload_hash(&payload);
    let prev: Option<(String, Option<i64>)> = sqlx::query_as(
        "select payload_hash, title_id from catalog.source_records where provider = $1 and media_type = $2 and external_id = $3",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
    .fetch_optional(&mut *tx)
    .await?;
    sqlx::query(
        "insert into catalog.source_records (provider, media_type, external_id, title_id, payload, payload_hash)
         values ($1, $2, $3, $4, $5, $6)
         on conflict (provider, media_type, external_id) do update
             set title_id = excluded.title_id, payload = excluded.payload, payload_hash = excluded.payload_hash, fetched_at = now()",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
    .bind(title_id)
    .bind(&payload)
    .bind(&hash)
    .execute(&mut *tx)
    .await?;
    // привязка снимает открытые записи карантина по этому внешнему тайтлу
    sqlx::query(
        "update catalog.quarantine set status = 'resolved', resolved_at = now(), resolution = $4
         where provider = $1 and media_type = $2 and external_id = $3 and status = 'open' and kind <> 'id_conflict'",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
    .bind(json!({ "linked_title_id": title_id }))
    .execute(&mut *tx)
    .await?;

    let unchanged = !created
        && was_linked
        && prev
            .as_ref()
            .is_some_and(|(h, t)| *h == hash && *t == Some(title_id));

    // 6. пересборка итогового тайтла и расписание. Пересборка идёт и для неизменившейся записи: итог зависит ещё и от конфигурации
    // (приоритеты, `CATALOG_HIDE_R_PLUS`, набор включённых источников), которая могла измениться между прогонами.
    let merged = rebuild(&mut *tx, cfg, enabled, title_id).await?;
    if let Some(at) = rec.next_episode_at
        && !merged.is_adult
    {
        let episode = rec
            .next_episode
            .unwrap_or(rec.episodes_aired.unwrap_or(0) + 1);
        upsert_events(
            &mut *tx,
            &[(
                title_id,
                provider.to_string(),
                ScheduleKind::AirJp,
                episode as f64,
                at,
                TimePrecision::Exact,
            )],
        )
        .await?;
    }
    Ok(if created {
        Outcome::Created(title_id)
    } else if unchanged {
        Outcome::Unchanged(title_id)
    } else if was_linked {
        Outcome::Updated(title_id)
    } else {
        Outcome::Linked(title_id)
    })
}

async fn quarantined(
    tx: &mut PgConnection,
    provider: &str,
    ext: &str,
    kind: QuarantineKind,
    detail: &str,
    candidates: Value,
    payload: &Value,
) -> Result<Outcome> {
    quarantine(tx, provider, ext, kind, detail, candidates, payload).await?;
    Ok(Outcome::Quarantined(kind))
}

async fn quarantine(
    tx: &mut PgConnection,
    provider: &str,
    ext: &str,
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
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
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
    let ext = bad
        .external_id
        .clone()
        .map(|e| e.trim_matches('"').to_string())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| format!("hash:{}", payload_hash(&bad.payload)));
    let mut tx = db.begin().await?;
    quarantine(
        &mut tx,
        provider,
        &ext,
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

async fn link(
    tx: &mut PgConnection,
    title_id: i64,
    provider: &str,
    ext: &str,
    url: Option<&str>,
    origin: &str,
) -> Result<()> {
    sqlx::query(
        "insert into catalog.title_external_ids (title_id, provider, media_type, external_id, url, origin)
         values ($1, $2, $3, $4, $5, $6)
         on conflict (provider, media_type, external_id) do update set url = coalesce(excluded.url, catalog.title_external_ids.url)",
    )
    .bind(title_id)
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
    .bind(url)
    .bind(origin)
    .execute(tx)
    .await?;
    Ok(())
}

async fn similar_titles(tx: &mut PgConnection, rec: &SourceTitle) -> Result<Value> {
    let names: Vec<String> = rec
        .names
        .iter()
        .map(|n| crate::services::providers::text::normalize(&n.name))
        .filter(|n| !n.is_empty())
        .collect();
    if names.is_empty() {
        return Ok(json!([]));
    }
    let rows = sqlx::query(
        "select distinct t.id, t.name_orig
         from catalog.title_names n join catalog.titles t on t.id = n.title_id
         where n.name_norm = any($1)
           and not exists (select 1 from catalog.title_external_ids e where e.title_id = t.id and e.provider = $2)
           -- решение человека «это разные тайтлы» (block) учитывается и при подборе кандидатов
           and not exists (select 1 from catalog.match_overrides b
                           where b.kind = 'block' and b.provider = $2 and b.media_type = 'anime' and b.external_id = $3 and b.title_id = t.id)
         order by t.id limit 5",
    )
    .bind(&names)
    .bind(&rec.provider)
    .bind(&rec.external_id)
    .fetch_all(tx)
    .await?;
    Ok(json!(
        rows.iter()
            .map(|r| json!({ "title_id": r.get::<i64, _>("id"), "name": r.get::<String, _>("name_orig") }))
            .collect::<Vec<_>>()
    ))
}

async fn create_title(tx: &mut PgConnection, rec: &SourceTitle) -> Result<i64> {
    let name = rec
        .names
        .iter()
        .find(|n| n.kind == NameKind::Orig)
        .or_else(|| rec.names.first())
        .map(|n| n.name.clone())
        .context("record without names")?;
    let status = rec
        .release_status
        .map(|s| s.as_str())
        .context("record without status")?;
    Ok(sqlx::query_scalar(
        "insert into catalog.titles (media_type, name_orig, release_status) values ($1, $2, $3) returning id",
    )
    .bind(MEDIA)
    .bind(name)
    .bind(status)
    .fetch_one(tx)
    .await?)
}

// ---------- пересборка тайтла из записей ----------

async fn load_current(tx: &mut PgConnection, title_id: i64) -> Result<Current> {
    let r = sqlx::query(
        "select name_ru, name_orig, kind, release_status, episodes_total, episodes_aired, duration_min, aired_on, next_episode_at,
                score::float8 as score, description, poster_url, age_rating, members
         from catalog.titles where id = $1",
    )
    .bind(title_id)
    .fetch_one(tx)
    .await?;
    Ok(Current {
        name_ru: r.get("name_ru"),
        name_orig: r.get("name_orig"),
        kind: r.get("kind"),
        release_status: r.get("release_status"),
        episodes_total: r.get("episodes_total"),
        episodes_aired: r.get("episodes_aired"),
        duration_min: r.get("duration_min"),
        aired_on: r.get("aired_on"),
        next_episode_at: r.get("next_episode_at"),
        score: r.get("score"),
        description: r.get("description"),
        poster_url: r.get("poster_url"),
        age_rating: r.get("age_rating"),
        members: r.get("members"),
    })
}

async fn load_records(tx: &mut PgConnection, title_id: i64) -> Result<Vec<Stored>> {
    let rows =
        sqlx::query("select payload, fetched_at from catalog.source_records where title_id = $1")
            .bind(title_id)
            .fetch_all(tx)
            .await?;
    let mut out = Vec::new();
    for r in rows {
        let payload: Value = r.get("payload");
        match serde_json::from_value::<SourceTitle>(payload) {
            Ok(record) => out.push(Stored {
                record,
                fetched_at: r.get::<DateTime<Utc>, _>("fetched_at"),
            }),
            Err(e) => {
                tracing::warn!(title_id, error = %e, "stored source record cannot be read, skipped")
            }
        }
    }
    Ok(out)
}

/// Пересобирает тайтл из сохранённых записей (без сети) и записывает результат.
pub async fn rebuild(
    tx: &mut PgConnection,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    title_id: i64,
) -> Result<Merged> {
    let current = load_current(tx, title_id).await?;
    let records = load_records(tx, title_id).await?;
    let merged = merge::merge(&current, &records, cfg, enabled);

    let ids: Vec<(String, String)> = sqlx::query_as(
        "select provider, external_id from catalog.title_external_ids where title_id = $1 and media_type = $2",
    )
    .bind(title_id)
    .bind(MEDIA)
    .fetch_all(&mut *tx)
    .await?;
    let numeric = |p: &str| {
        ids.iter()
            .find(|(q, _)| q == p)
            .and_then(|(_, id)| id.parse::<i64>().ok())
    };

    sqlx::query(
        "update catalog.titles set
             name_ru = $2, name_orig = $3, kind = $4, release_status = $5, episodes_total = $6, episodes_aired = $7,
             duration_min = $8, aired_on = $9, next_episode_at = $10, score = $11, description = $12, poster_url = $13,
             age_rating = $14, members = $15, is_adult = $16, field_sources = $17, merged_at = now(), synced_at = now(),
             shikimori_id = $18, mal_id = $19, anilist_id = $20
         where id = $1",
    )
    .bind(title_id)
    .bind(&merged.name_ru)
    .bind(&merged.name_orig)
    .bind(&merged.kind)
    .bind(&merged.release_status)
    .bind(merged.episodes_total)
    .bind(merged.episodes_aired)
    .bind(merged.duration_min)
    .bind(merged.aired_on)
    .bind(merged.next_episode_at)
    .bind(merged.score)
    .bind(&merged.description)
    .bind(&merged.poster_url)
    .bind(&merged.age_rating)
    .bind(merged.members)
    .bind(merged.is_adult)
    .bind(&merged.field_sources)
    .bind(numeric("shikimori"))
    .bind(numeric("mal"))
    .bind(numeric("anilist"))
    .execute(&mut *tx)
    .await?;

    // названия: набор заменяется целиком
    let names: Vec<&str> = merged.names.iter().map(|n| n.name.as_str()).collect();
    sqlx::query("delete from catalog.title_names where title_id = $1 and name <> all($2)")
        .bind(title_id)
        .bind(&names)
        .execute(&mut *tx)
        .await?;
    for n in &merged.names {
        sqlx::query(
            "insert into catalog.title_names (title_id, name, lang, kind, provider) values ($1, $2, $3, $4, $5)
             on conflict (title_id, name) do update set kind = excluded.kind, lang = excluded.lang, provider = excluded.provider",
        )
        .bind(title_id)
        .bind(&n.name)
        .bind(&n.lang)
        .bind(n.kind.as_str())
        .bind(&n.provider)
        .execute(&mut *tx)
        .await?;
    }

    // жанры: канонические, набор заменяется целиком
    let mut genre_ids = BTreeSet::new();
    for (provider, entry) in &merged.genres {
        if let Some(id) = resolve_genre(&mut *tx, provider, entry).await? {
            genre_ids.insert(id);
        }
    }
    let genre_ids: Vec<i64> = genre_ids.into_iter().collect();
    sqlx::query("delete from catalog.title_genres where title_id = $1 and genre_id <> all($2)")
        .bind(title_id)
        .bind(&genre_ids)
        .execute(&mut *tx)
        .await?;
    sqlx::query("insert into catalog.title_genres (title_id, genre_id) select $1, unnest($2::bigint[]) on conflict do nothing")
        .bind(title_id)
        .bind(&genre_ids)
        .execute(&mut *tx)
        .await?;
    Ok(merged)
}

/// Канонический жанр записи: по соответствию `(провайдер, ключ)`, по коду английского названия, по русскому названию; иначе создаётся.
async fn resolve_genre(
    tx: &mut PgConnection,
    provider: &str,
    g: &crate::services::providers::GenreEntry,
) -> Result<Option<i64>> {
    if let Some(id) = sqlx::query_scalar::<_, i64>(
        "select genre_id from catalog.genre_aliases where provider = $1 and key = $2",
    )
    .bind(provider)
    .bind(&g.key)
    .fetch_optional(&mut *tx)
    .await?
    {
        return Ok(Some(id));
    }
    let code = g
        .name_en
        .as_deref()
        .map(genre_slug)
        .filter(|c| !c.is_empty());
    let mut found: Option<i64> = None;
    if let Some(code) = &code {
        found = sqlx::query_scalar("select id from catalog.genres where code = $1")
            .bind(code)
            .fetch_optional(&mut *tx)
            .await?;
    }
    if found.is_none()
        && let Some(ru) = g.name_ru.as_deref()
    {
        found = sqlx::query_scalar(
            "select id from catalog.genres where lower(name_ru) = lower($1) order by id limit 1",
        )
        .bind(ru)
        .fetch_optional(&mut *tx)
        .await?;
    }
    let id = match found {
        Some(id) => id,
        None => {
            let name_ru = g.name_ru.clone().or_else(|| g.name_en.clone());
            let Some(name_ru) = name_ru else {
                return Ok(None);
            };
            let is_adult = code
                .as_deref()
                .is_some_and(|c| merge::ADULT_GENRE_CODES.contains(&c));
            sqlx::query_scalar(
                "insert into catalog.genres (code, name_ru, name_en, is_adult) values ($1, $2, $3, $4)
                 on conflict (code) where code is not null do update set name_en = coalesce(catalog.genres.name_en, excluded.name_en)
                 returning id",
            )
            .bind(&code)
            .bind(name_ru)
            .bind(&g.name_en)
            .bind(is_adult)
            .fetch_one(&mut *tx)
            .await?
        }
    };
    // Русское название лучше английской заглушки: если жанр назван по-английски, а источник знает русское — обновляем.
    if let Some(ru) = g.name_ru.as_deref() {
        sqlx::query("update catalog.genres set name_ru = $2 where id = $1 and name_en is not null and name_ru = name_en and $2 <> name_ru")
            .bind(id)
            .bind(ru)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("insert into catalog.genre_aliases (provider, key, genre_id) values ($1, $2, $3) on conflict do nothing")
        .bind(provider)
        .bind(&g.key)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    Ok(Some(id))
}

/// Пересобрать один тайтл из сохранённых записей (после изменения конфигурации, ручной правки, `purge`).
pub async fn remerge_title(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    title_id: i64,
) -> Result<()> {
    let mut tx = db.begin().await?;
    rebuild(&mut tx, cfg, enabled, title_id).await?;
    tx.commit().await?;
    Ok(())
}

// ---------- расписание ----------

type EventRow = (i64, String, ScheduleKind, f64, DateTime<Utc>, TimePrecision);

async fn upsert_events(tx: &mut PgConnection, rows: &[EventRow]) -> Result<u64> {
    if rows.is_empty() {
        return Ok(0);
    }
    let titles: Vec<i64> = rows.iter().map(|r| r.0).collect();
    let providers: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
    let kinds: Vec<&str> = rows.iter().map(|r| r.2.as_str()).collect();
    let episodes: Vec<f64> = rows.iter().map(|r| r.3).collect();
    let ats: Vec<DateTime<Utc>> = rows.iter().map(|r| r.4).collect();
    let precisions: Vec<&str> = rows.iter().map(|r| r.5.as_str()).collect();
    Ok(sqlx::query(
        "insert into catalog.schedule_events (title_id, provider, kind, episode, at, precision)
         select * from unnest($1::bigint[], $2::text[], $3::text[], $4::float8[], $5::timestamptz[], $6::text[])
         on conflict (title_id, provider, kind, episode) do update
             set at = excluded.at, precision = excluded.precision, fetched_at = now()
         where (catalog.schedule_events.at, catalog.schedule_events.precision) is distinct from (excluded.at, excluded.precision)",
    )
    .bind(&titles)
    .bind(&providers)
    .bind(&kinds)
    .bind(&episodes)
    .bind(&ats)
    .bind(&precisions)
    .execute(tx)
    .await?
    .rows_affected())
}

/// Принимает события выхода серий: события неизвестных, скрытых и взрослых тайтлов отбрасываются, повторный приём ничего не меняет.
/// Возвращает, сколько событий записано или изменено.
pub async fn ingest_events(db: &PgPool, events: &[ScheduleEvent]) -> Result<u64> {
    if events.is_empty() {
        return Ok(0);
    }
    let providers: Vec<&str> = events.iter().map(|e| e.provider.as_str()).collect();
    let ids: Vec<&str> = events.iter().map(|e| e.external_id.as_str()).collect();
    let mapping = sqlx::query(concat!(
        "select e.provider, e.external_id, e.title_id
         from catalog.title_external_ids e
         join catalog.titles t on t.id = e.title_id and not ",
        excluded!("t"),
        "
         where e.media_type = 'anime' and (e.provider, e.external_id) in (select * from unnest($1::text[], $2::text[]))"
    ))
    .bind(&providers)
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let map: std::collections::HashMap<(String, String), i64> = mapping
        .iter()
        .map(|r| {
            (
                (
                    r.get::<String, _>("provider"),
                    r.get::<String, _>("external_id"),
                ),
                r.get::<i64, _>("title_id"),
            )
        })
        .collect();
    let rows: Vec<EventRow> = events
        .iter()
        .filter_map(|e| {
            map.get(&(e.provider.clone(), e.external_id.clone()))
                .map(|t| (*t, e.provider.clone(), e.kind, e.episode, e.at, e.precision))
        })
        .collect();
    let mut tx = db.begin().await?;
    let n = upsert_events(&mut tx, &rows).await?;
    tx.commit().await?;
    Ok(n)
}

// ---------- карантин и ручные операции ----------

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

/// Параметры ручного закрепления.
#[derive(Debug, Clone, Copy)]
pub struct PinRequest<'a> {
    pub provider: &'a str,
    pub external_id: &'a str,
    pub title_id: i64,
    pub note: Option<&'a str>,
    pub by: &'a str,
}

/// Ручное закрепление: внешний тайтл `(provider, external_id)` теперь принадлежит тайтлу `title_id`. Переносит соответствие и запись источника,
/// пересобирает оба тайтла. Если у целевого тайтла уже есть другой id этого провайдера — ошибка (сначала разорвите ту привязку).
pub async fn pin(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    req: &PinRequest<'_>,
) -> Result<()> {
    let PinRequest {
        provider,
        external_id,
        title_id,
        note,
        by,
    } = *req;
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("{provider}:{external_id}"))
        .execute(&mut *tx)
        .await?;
    let exists: Option<i64> = sqlx::query_scalar("select id from catalog.titles where id = $1")
        .bind(title_id)
        .fetch_optional(&mut *tx)
        .await?;
    exists.context("title not found")?;
    let clash: Option<String> = sqlx::query_scalar(
        "select external_id from catalog.title_external_ids where title_id = $1 and provider = $2 and external_id <> $3",
    )
    .bind(title_id)
    .bind(provider)
    .bind(external_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(other) = clash {
        bail!("title {title_id} already has {provider} id {other}");
    }
    let old: Option<i64> = sqlx::query_scalar(
        "delete from catalog.title_external_ids where provider = $1 and media_type = $2 and external_id = $3 returning title_id",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(external_id)
    .fetch_optional(&mut *tx)
    .await?;
    sqlx::query("insert into catalog.title_external_ids (title_id, provider, media_type, external_id, origin) values ($1, $2, $3, $4, 'manual')")
        .bind(title_id)
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.match_overrides where provider = $1 and media_type = $2 and external_id = $3 and (kind = 'pin' or title_id = $4)")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(title_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("insert into catalog.match_overrides (kind, provider, media_type, external_id, title_id, note, created_by) values ('pin', $1, $2, $3, $4, $5, $6)")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(title_id)
        .bind(note)
        .bind(by)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update catalog.source_records set title_id = $4 where provider = $1 and media_type = $2 and external_id = $3")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(title_id)
        .execute(&mut *tx)
        .await?;
    // записи карантина по этому внешнему тайтлу закрыты ручным решением
    sqlx::query("update catalog.quarantine set status = 'resolved', resolved_at = now(), resolution = $4 where provider = $1 and media_type = $2 and external_id = $3 and status = 'open'")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(json!({ "pinned_title_id": title_id, "by": by }))
        .execute(&mut *tx)
        .await?;
    // если запись ждала в карантине без привязки, её данные берутся из карантина
    let quarantined: Option<Value> = sqlx::query_scalar(
        "select payload from catalog.quarantine where provider = $1 and media_type = $2 and external_id = $3 and payload is not null order by id desc limit 1",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(external_id)
    .fetch_optional(&mut *tx)
    .await?;
    let has_record: bool = sqlx::query_scalar("select exists (select 1 from catalog.source_records where provider = $1 and media_type = $2 and external_id = $3)")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .fetch_one(&mut *tx)
        .await?;
    if !has_record
        && let Some(payload) = quarantined
        && serde_json::from_value::<SourceTitle>(payload.clone()).is_ok()
    {
        sqlx::query("insert into catalog.source_records (provider, media_type, external_id, title_id, payload, payload_hash) values ($1, $2, $3, $4, $5, $6) on conflict do nothing")
            .bind(provider)
            .bind(MEDIA)
            .bind(external_id)
            .bind(title_id)
            .bind(&payload)
            .bind(payload_hash(&payload))
            .execute(&mut *tx)
            .await?;
    }
    rebuild(&mut tx, cfg, enabled, title_id).await?;
    if let Some(old) = old.filter(|o| *o != title_id) {
        rebuild(&mut tx, cfg, enabled, old).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Разрыв соответствия: внешний тайтл отвязывается, автоматическая привязка к этому тайтлу запрещается (`block`), тайтл пересобирается без его данных.
/// Следующий приём этой записи создаст отдельный тайтл или уйдёт в карантин. Возвращает id тайтла, от которого отвязали.
pub async fn unlink(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    provider: &str,
    external_id: &str,
    by: &str,
) -> Result<Option<i64>> {
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("{provider}:{external_id}"))
        .execute(&mut *tx)
        .await?;
    let title_id: Option<i64> = sqlx::query_scalar(
        "delete from catalog.title_external_ids where provider = $1 and media_type = $2 and external_id = $3 returning title_id",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(external_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(t) = title_id else {
        tx.commit().await?;
        return Ok(None);
    };
    sqlx::query("delete from catalog.match_overrides where kind = 'pin' and provider = $1 and media_type = $2 and external_id = $3")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("insert into catalog.match_overrides (kind, provider, media_type, external_id, title_id, note, created_by) values ('block', $1, $2, $3, $4, 'unlinked by hand', $5) on conflict do nothing")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(t)
        .bind(by)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update catalog.source_records set title_id = null where provider = $1 and media_type = $2 and external_id = $3")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .execute(&mut *tx)
        .await?;
    rebuild(&mut tx, cfg, enabled, t).await?;
    tx.commit().await?;
    Ok(Some(t))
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

/// Удалить всё, что получено от провайдера (юридическое требование или отзыв Client ID): записи, соответствия по его id, события расписания,
/// карантин. Затронутые тайтлы пересобираются без этих данных. Возвращает число пересобранных тайтлов.
pub async fn purge_provider(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    provider: &str,
) -> Result<usize> {
    let mut tx = db.begin().await?;
    let titles: Vec<i64> = sqlx::query_scalar("select distinct title_id from catalog.source_records where provider = $1 and title_id is not null")
        .bind(provider)
        .fetch_all(&mut *tx)
        .await?;
    // Поля, значения которых пришли от этого провайдера (по `field_sources`), очищаются: «пустое поле ничего не стирает» при пересборке
    // здесь не годится. Обязательные `name_orig` и `release_status` остаются: на тайтл ссылается дневник.
    for (column, field, empty) in [
        ("name_ru", "name_ru", "null"),
        ("kind", "kind", "null"),
        ("episodes_total", "episodes_total", "null"),
        ("episodes_aired", "episodes_aired", "0"),
        ("duration_min", "duration_min", "null"),
        ("aired_on", "aired_on", "null"),
        ("score", "score", "null"),
        ("description", "description", "null"),
        ("poster_url", "poster", "null"),
        ("age_rating", "age_rating", "null"),
        ("members", "popularity", "0"),
        ("next_episode_at", "next_episode_at", "null"),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "update catalog.titles set {column} = {empty} where field_sources -> '{field}' ->> 'p' = $1"
        )))
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("delete from catalog.title_names where provider = $1")
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.source_records where provider = $1")
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.schedule_events where provider = $1")
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.quarantine where provider = $1")
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    // Соответствия по перекрёстным ссылкам остаются (это идентификаторы, а не данные провайдера); собственные id провайдера удаляются.
    sqlx::query("delete from catalog.title_external_ids where provider = $1 and origin in ('provider', 'manual')").bind(provider).execute(&mut *tx).await?;
    for t in &titles {
        rebuild(&mut tx, cfg, enabled, *t).await?;
    }
    tx.commit().await?;
    Ok(titles.len())
}
