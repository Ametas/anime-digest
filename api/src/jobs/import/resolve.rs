use super::*;

#[derive(FromRow)]
pub(super) struct CatalogRow {
    pub(super) external_id: String,
    #[sqlx(flatten)]
    pub(super) facts: TitleFacts,
    pub(super) is_adult: bool,
    pub(super) is_hidden: bool,
    pub(super) verified: bool,
}

/// Тайтлы каталога по внешним id источника (через таблицу соответствий).
pub(super) async fn catalog_rows(
    db: &PgPool,
    source: &str,
    media: MediaType,
    ids: &[String],
) -> Result<HashMap<String, CatalogRow>> {
    let rows: Vec<CatalogRow> = sqlx::query_as(
        "select e.external_id, t.id, t.media_type, t.episodes_total, t.episodes_aired, t.chapters_total, t.volumes_total,
                t.release_status, t.is_adult, t.is_hidden, t.synced_at is not null as verified
         from catalog.title_external_ids e join catalog.titles t on t.id = e.title_id
         where e.provider = $1 and e.media_type = $3 and e.external_id = any($2)",
    )
    .bind(source)
    .bind(ids)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.external_id.clone(), r))
        .collect())
}

pub(super) fn classify(row: &CatalogRow) -> Resolution {
    if row.is_adult {
        Resolution::Adult
    } else if row.is_hidden {
        Resolution::NotFound
    } else {
        Resolution::Title {
            title_id: row.facts.id,
            facts: row.facts.clone(),
        }
    }
}

/// Сопоставляет пачку с каталогом; `provider` — источник пространства id списка (`Provider::list_id_space`). Недостающие и непроверенные
/// тайтлы подгружает ОДНИМ пакетным запросом к нему (до 50) через лимитер и принимает общим приёмом (сопоставление по перекрёстным id,
/// слияние, 18+). Тайтл, которого источник не вернул, — `not_found`.
/// Ошибка сети — `Err(Outcome::Transient)`: ничего не применяется, строки остаются `pending`.
pub(super) async fn resolve(
    db: &PgPool,
    reg: &Registry,
    provider: &dyn Provider,
    cfg: &ImportConfig,
    job: &Claimed,
    items: &[Item],
) -> Result<Result<HashMap<String, Resolution>, Outcome>> {
    let ids: Vec<String> = items.iter().map(|i| i.external_id.clone()).collect();
    let mut known = catalog_rows(db, provider.code(), job.media, &ids).await?;
    let unknown: Vec<String> = ids
        .iter()
        .filter(|id| !known.get(*id).is_some_and(|r| r.verified))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        touch_lease(db, job.id, cfg).await?;
        let page = match providers::fetch(provider, job.media, Call::worker(), &unknown).await {
            Ok(page) => page,
            Err(err) => return Ok(Err(Outcome::Transient(err.to_string()))),
        };
        let enabled = |p: &str| reg.is_enabled(p);
        for rec in &page.items {
            if let Err(err) = ingest::ingest_title(db, reg.config(), &enabled, rec).await {
                tracing::warn!(source = provider.code(), external_id = %rec.external_id, error = %err, "cannot ingest a title, counting as not found");
            }
        }
        for bad in &page.bad {
            let _ = ingest::ingest_bad_of(db, job.media, provider.code(), bad).await;
        }
        known = catalog_rows(db, provider.code(), job.media, &ids).await?;
    }
    Ok(Ok(items
        .iter()
        .map(|item| {
            let resolution = match known.get(&item.external_id) {
                Some(row) if row.verified => classify(row),
                _ => Resolution::NotFound,
            };
            (item.external_id.clone(), resolution)
        })
        .collect()))
}

/// Состояние новой записи из строки импорта: данные Shikimori приводятся к правилам записи (потолок прогресса,
/// оценка не у `planned`), чтобы никакая строка не обрушила пачку.
pub(super) fn entry_state(
    item: &Item,
    facts: &TitleFacts,
    now: chrono::DateTime<chrono::Utc>,
) -> EntryState {
    let status = Status::parse(&item.status).unwrap_or(Status::Planned);
    let mut progress = item.progress.max(0);
    if let Some(max) = facts.ceiling() {
        progress = progress.min(max);
    }
    let mut volumes = item.progress_volumes.max(0);
    if let Some(max) = facts.last_volume() {
        volumes = volumes.min(max);
    }
    let patch = Patch {
        volumes: (facts.media() == MediaType::Manga && status != Status::Planned)
            .then_some(volumes),
        status: Some(status),
        progress: Some(if status == Status::Planned {
            0
        } else {
            progress
        }),
        rating: (status != Status::Planned).then_some(item.rating),
        note: item.note.clone().map(Some),
    };
    match rules::apply(&EntryState::blank(), &patch, facts, now) {
        Ok(out) => out.state,
        Err(_) => EntryState::blank(),
    }
}
