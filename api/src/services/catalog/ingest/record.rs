use super::matching::{self, Resolution};
use super::*;

/// Вид для ручных правок сопоставления ([`super::pins`]): они есть только у аниме. Приём записи берёт вид у неё самой.
pub(super) const MEDIA: &str = MediaType::Anime.as_str();

pub(super) fn is_unique_violation(e: &anyhow::Error) -> bool {
    e.chain()
        .filter_map(|c| c.downcast_ref::<sqlx::Error>())
        .any(|e| matches!(e, sqlx::Error::Database(d) if d.code().as_deref() == Some("23505")))
}

pub(super) fn payload_hash(v: &Value) -> String {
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

pub(super) async fn try_ingest(
    tx: &mut PgConnection,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    rec: &SourceTitle,
) -> Result<Outcome> {
    let outcome = try_ingest_record(tx, cfg, enabled, rec).await?;
    // Франшиза, о которой сообщила сама запись (слаг Shikimori): тайтл привязывается к ней в той же транзакции, старые тайтлы подтягиваются.
    // Манга во франшизы не входит: слаг у неё общий с аниме, и состав, порядок и счётчики франшизы аниме исказились бы.
    // Подбору хватает самого слага: `story_of!`.
    match (outcome.title_id(), rec.franchise.as_deref()) {
        (Some(title_id), Some(key)) if rec.media.is_anime() => {
            super::super::franchise_link::link(tx, &rec.provider, key, &[title_id]).await?;
        }
        (Some(title_id), key) if !rec.media.is_anime() => {
            sqlx::query("update catalog.titles set series_key = $2 where id = $1 and series_key is distinct from $2")
                .bind(title_id)
                .bind(key)
                .execute(&mut *tx)
                .await?;
            if let Some(next) = &rec.sequels {
                store_sequels(tx, title_id, next).await?;
            }
            if let Some(series) = rec.chapters_id.as_deref().filter(|s| !s.is_empty()) {
                super::super::chapters::link(tx, title_id, series, true).await?;
            }
        }
        _ => {}
    }
    if let (Some(title_id), Some(sources)) = (outcome.title_id(), &rec.adapted_from) {
        super::super::adaptation::store(tx, title_id, sources, rec.origin.as_deref()).await?;
    }
    Ok(outcome)
}

/// Следующие части манги: набор источника заменяет прежний, отметка о запросе у оставшихся сохраняется.
async fn store_sequels(tx: &mut PgConnection, title_id: i64, next: &[String]) -> Result<()> {
    sqlx::query(
        "delete from catalog.manga_sequels where title_id = $1 and next_external_id <> all($2)",
    )
    .bind(title_id)
    .bind(next)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into catalog.manga_sequels (title_id, next_external_id) select $1, unnest($2::text[]) on conflict do nothing",
    )
    .bind(title_id)
    .bind(next)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Принимает одну запись источника: сопоставление с тайтлом → соответствия id → запись источника → пересборка и расписание.
pub(super) async fn try_ingest_record(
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
    lock_record_ids(&mut *tx, rec).await?;
    let payload = serde_json::to_value(rec)?;

    let (title_id, created, was_linked) =
        match matching::resolve_title(&mut *tx, rec, settings, &payload).await? {
            Resolution::Matched {
                title_id,
                created,
                was_linked,
            } => (title_id, created, was_linked),
            Resolution::Parked(outcome) => return Ok(outcome),
        };

    link_ids(&mut *tx, rec, title_id, &payload).await?;
    let (hash, prev) = store_source_record(&mut *tx, rec.into(), title_id, &payload).await?;
    let unchanged = !created
        && was_linked
        && prev
            .as_ref()
            .is_some_and(|(h, t)| *h == hash && *t == Some(title_id));

    // Пересборка итогового тайтла и расписание. Пересборка идёт и для неизменившейся записи: итог зависит ещё и от конфигурации
    // (приоритеты, `CATALOG_HIDE_R_PLUS`, набор включённых источников), которая могла измениться между прогонами.
    let merged = rebuild(&mut *tx, cfg, enabled, title_id).await?;
    if !merged.is_adult {
        schedule_next_episode(&mut *tx, rec, title_id).await?;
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

/// Блокируются все идентификаторы записи (свой и перекрёстные) в фиксированном порядке: два воркера, которые принимают разные записи
/// одного и того же аниме (общий id MyAnimeList), выстраиваются в очередь, и второй находит тайтл, созданный первым.
async fn lock_record_ids(tx: &mut PgConnection, rec: &SourceTitle) -> Result<()> {
    let mut keys: BTreeSet<String> = BTreeSet::new();
    keys.insert(format!("{}:{}", rec.provider, rec.external_id));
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
    Ok(())
}

/// Соответствия: свой id и перекрёстные. Перекрёстный id, уже занятый другим тайтлом, уходит в карточку карантина.
async fn link_ids(
    tx: &mut PgConnection,
    rec: &SourceTitle,
    title_id: i64,
    payload: &Value,
) -> Result<()> {
    let provider = rec.provider.as_str();
    link(
        &mut *tx,
        title_id,
        rec.into(),
        rec.url.as_deref(),
        "provider",
    )
    .await?;
    for c in &rec.cross_ids {
        let (q, id) = (c.provider.as_str(), c.id.as_str());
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
        .bind(rec.media.as_str())
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if inserted == 0 {
            let owner: Option<i64> = sqlx::query_scalar(
                "select title_id from catalog.title_external_ids where provider = $1 and media_type = $2 and external_id = $3",
            )
            .bind(q)
            .bind(rec.media.as_str())
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
            if owner.is_some_and(|o| o != title_id) {
                quarantine(
                    &mut *tx,
                    rec.into(),
                    QuarantineKind::IdConflict,
                    &format!("cross id {q}:{id} belongs to another title"),
                    json!([{ "title_id": owner }]),
                    payload,
                )
                .await?;
            }
        }
    }
    Ok(())
}

/// Сохраняет запись источника и снимает открытые записи карантина по этому внешнему тайтлу.
/// Возвращает хеш новой записи и прежнюю пару (хеш, тайтл), если запись уже была.
async fn store_source_record(
    tx: &mut PgConnection,
    of: Origin<'_>,
    title_id: i64,
    payload: &Value,
) -> Result<(String, Option<(String, Option<i64>)>)> {
    let hash = payload_hash(payload);
    let prev: Option<(String, Option<i64>)> = sqlx::query_as(
        "select payload_hash, title_id from catalog.source_records where provider = $1 and media_type = $2 and external_id = $3",
    )
    .bind(of.provider)
    .bind(of.media.as_str())
    .bind(of.ext)
    .fetch_optional(&mut *tx)
    .await?;
    sqlx::query(
        "insert into catalog.source_records (provider, media_type, external_id, title_id, payload, payload_hash)
         values ($1, $2, $3, $4, $5, $6)
         on conflict (provider, media_type, external_id) do update
             set title_id = excluded.title_id, payload = excluded.payload, payload_hash = excluded.payload_hash, fetched_at = now()",
    )
    .bind(of.provider)
    .bind(of.media.as_str())
    .bind(of.ext)
    .bind(title_id)
    .bind(payload)
    .bind(&hash)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "update catalog.quarantine set status = 'resolved', resolved_at = now(), resolution = $4
         where provider = $1 and media_type = $2 and external_id = $3 and status = 'open' and kind <> 'id_conflict'",
    )
    .bind(of.provider)
    .bind(of.media.as_str())
    .bind(of.ext)
    .bind(json!({ "linked_title_id": title_id }))
    .execute(&mut *tx)
    .await?;
    Ok((hash, prev))
}

/// Ближайший эфир японского телевидения попадает в расписание. Источник знает только одну ближайшую серию, а её номер считается как вышедшие + 1:
/// пока у источника счётчик вышедших отстаёт от даты (дата уже сдвинулась, число серий ещё нет), номер получается на единицу меньше. Поэтому
/// прежние будущие события этого тайтла и источника с другим номером удаляются: иначе одна серия стояла бы в расписании дважды.
async fn schedule_next_episode(
    tx: &mut PgConnection,
    rec: &SourceTitle,
    title_id: i64,
) -> Result<()> {
    let Some(at) = rec.next_episode_at else {
        return Ok(());
    };
    let episode = rec
        .next_episode
        .unwrap_or(rec.episodes_aired.unwrap_or(0) + 1);
    upsert_events(
        &mut *tx,
        &[(
            title_id,
            rec.provider.clone(),
            ScheduleKind::AirJp,
            episode as f64,
            at,
            TimePrecision::Exact,
        )],
    )
    .await?;
    let gone: Vec<DateTime<Utc>> = sqlx::query_scalar(
        "delete from catalog.schedule_events
         where title_id = $1 and provider = $2 and kind = 'air_jp' and episode <> $3 and at > now() returning at",
    )
    .bind(title_id)
    .bind(&rec.provider)
    .bind(f64::from(episode))
    .fetch_all(&mut *tx)
    .await?;
    schedule_changed(tx, &gone).await?;
    Ok(())
}

pub(super) async fn link(
    tx: &mut PgConnection,
    title_id: i64,
    of: Origin<'_>,
    url: Option<&str>,
    origin: &str,
) -> Result<()> {
    sqlx::query(
        "insert into catalog.title_external_ids (title_id, provider, media_type, external_id, url, origin)
         values ($1, $2, $3, $4, $5, $6)
         on conflict (provider, media_type, external_id) do update set url = coalesce(excluded.url, catalog.title_external_ids.url)",
    )
    .bind(title_id)
    .bind(of.provider)
    .bind(of.media.as_str())
    .bind(of.ext)
    .bind(url)
    .bind(origin)
    .execute(tx)
    .await?;
    Ok(())
}

pub(super) async fn similar_titles(tx: &mut PgConnection, rec: &SourceTitle) -> Result<Value> {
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
         where n.name_norm = any($1) and t.media_type = $4 -- манга и аниме часто одноимённые: это разные тайтлы
           and not exists (select 1 from catalog.title_external_ids e where e.title_id = t.id and e.provider = $2)
           -- решение человека «это разные тайтлы» (block) учитывается и при подборе кандидатов
           and not exists (select 1 from catalog.match_overrides b
                           where b.kind = 'block' and b.provider = $2 and b.media_type = $4 and b.external_id = $3 and b.title_id = t.id)
         order by t.id limit 5",
    )
    .bind(&names)
    .bind(&rec.provider)
    .bind(&rec.external_id)
    .bind(rec.media.as_str())
    .fetch_all(tx)
    .await?;
    Ok(json!(
        rows.iter()
            .map(|r| json!({ "title_id": r.get::<i64, _>("id"), "name": r.get::<String, _>("name_orig") }))
            .collect::<Vec<_>>()
    ))
}

pub(super) async fn create_title(tx: &mut PgConnection, rec: &SourceTitle) -> Result<i64> {
    let name = rec
        .names
        .iter()
        .find(|n| n.kind == NameKind::Orig)
        .or_else(|| rec.names.first())
        .map(|n| n.name.clone())
        .context("record without names")?;
    let status = rec
        .creation_status()
        .context("record without status or date")?;
    Ok(sqlx::query_scalar(
        "insert into catalog.titles (media_type, name_orig, release_status) values ($1, $2, $3) returning id",
    )
    .bind(rec.media.as_str())
    .bind(name)
    .bind(status)
    .fetch_one(tx)
    .await?)
}

pub(super) async fn load_current(tx: &mut PgConnection, title_id: i64) -> Result<Current> {
    let r = sqlx::query(
        "select media_type, name_ru, name_orig, kind, release_status, episodes_total, episodes_aired, chapters_total, volumes_total, duration_min,
                aired_on, next_episode_at, score::float8 as score, description, poster_url, age_rating, members
         from catalog.titles where id = $1",
    )
    .bind(title_id)
    .fetch_one(tx)
    .await?;
    Ok(Current {
        media: MediaType::from_column(r.get("media_type")),
        name_ru: r.get("name_ru"),
        name_orig: r.get("name_orig"),
        kind: r.get("kind"),
        release_status: r.get("release_status"),
        episodes_total: r.get("episodes_total"),
        episodes_aired: r.get("episodes_aired"),
        chapters_total: r.get("chapters_total"),
        volumes_total: r.get("volumes_total"),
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

pub(super) async fn load_records(tx: &mut PgConnection, title_id: i64) -> Result<Vec<Stored>> {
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

/// Канонический жанр записи: по соответствию `(провайдер, ключ)`, по коду английского названия, по русскому названию; иначе создаётся.
pub(super) async fn resolve_genre(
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
                .is_some_and(anime_providers::adult::is_adult_genre);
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
