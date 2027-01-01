use super::*;

pub async fn get(db: &PgPool, user_id: i64, title_id: i64) -> Result<Entry, ApiError> {
    let mut conn = db.acquire().await?;
    fetch_entry(&mut conn, user_id, title_id, false)
        .await?
        .ok_or_else(|| ApiError::NotFound("entry not found".into()))
}

/// Создаёт запись (лимит тарифа проверяется в этой же транзакции). Если запись уже есть, возвращает её (`created = false`).
pub async fn create(db: &PgPool, user_id: i64, req: CreateEntry) -> Result<CreateResult, ApiError> {
    create_with(db, user_id, req, None, 0).await
}

/// То же; `provider` — источник данных, если запись добавлена из результата живого поиска: он попадает в журнал и в событие `diary.entry_added`
/// отдельным полем `provider` (поле `source` занято: `api` или `import`). `known` — сколько первых глав знакомы только по аниме.
pub async fn create_with(
    db: &PgPool,
    user_id: i64,
    req: CreateEntry,
    provider: Option<&str>,
    known: i32,
) -> Result<CreateResult, ApiError> {
    let mut tx = db.begin().await?;
    let facts = visibility::require_visible_any(&mut tx, req.title_id).await?;
    let patch = Patch {
        status: req.status,
        progress: req.progress,
        volumes: req.progress_volumes,
        rating: req.rating.map(Some),
        note: req.note.map(Some),
    };
    let out = rules::apply(&EntryState::blank(), &patch, &facts, Utc::now())?;
    let s = &out.state;
    let entry_id: Option<i64> = sqlx::query_scalar(
        "insert into diary.entries (user_id, title_id, status, progress, rating, note, started_at, finished_at, progress_volumes, known_chapters)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         on conflict (user_id, title_id) do nothing returning id",
    )
    .bind(user_id)
    .bind(facts.id)
    .bind(s.status)
    .bind(s.progress)
    .bind(s.rating)
    .bind(&s.note)
    .bind(s.started_at)
    .bind(s.finished_at)
    .bind(s.volumes)
    .bind(known.min(s.progress))
    .fetch_optional(&mut *tx)
    .await?;
    let Some(entry_id) = entry_id else {
        let entry = fetch_entry(&mut tx, user_id, facts.id, false)
            .await?
            .ok_or_else(|| ApiError::NotFound("title not found".into()))?;
        return Ok(CreateResult {
            created: false,
            entry,
        });
    };
    // Лимит тарифа: счётчик растёт в той же транзакции; отказ откатывает и запись.
    entitlements::consume_conn(&mut tx, user_id, entries_feature(facts.media()), Some(1)).await?;
    journal(
        &mut tx,
        user_id,
        facts.id,
        "added",
        added_payload(s, provider, known),
    )
    .await?;
    events::emit(
        &mut tx,
        topic::DIARY_ENTRY_ADDED,
        Some(user_id),
        event_data(
            entry_id,
            facts.id,
            s,
            match provider {
                Some(p) => json!({"source": "api", "provider": p}),
                None => json!({"source": "api"}),
            },
        ),
    )
    .await?;
    if out.completed_now {
        events::emit(
            &mut tx,
            topic::DIARY_ENTRY_COMPLETED,
            Some(user_id),
            event_data(entry_id, facts.id, s, json!({"finished_at": s.finished_at})),
        )
        .await?;
    }
    let entry = fetch_entry(&mut tx, user_id, facts.id, out.completed_now)
        .await?
        .ok_or_else(|| ApiError::internal(anyhow::anyhow!("created entry is not visible")))?;
    tx.commit().await?;
    Ok(CreateResult {
        created: true,
        entry,
    })
}

#[derive(FromRow)]
struct StateRow {
    id: i64,
    status: Status,
    progress: i32,
    progress_volumes: i32,
    rating: Option<i16>,
    note: Option<String>,
    started_at: Option<DateTime<Utc>>,
    finished_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
}

impl StateRow {
    fn state(self) -> EntryState {
        EntryState {
            status: self.status,
            progress: self.progress,
            volumes: self.progress_volumes,
            rating: self.rating,
            note: self.note,
            started_at: self.started_at,
            finished_at: self.finished_at,
        }
    }
}

macro_rules! state_select {
    ($lock:literal) => {
        concat!(
            "select id, status, progress, progress_volumes, rating, note, started_at, finished_at, updated_at from diary.entries
             where user_id = $1 and title_id = $2",
            $lock
        )
    };
}

/// Состояние записи, от которого считают правила, и её версия. Без блокировки: для предпросмотра.
pub async fn state_of(
    conn: &mut PgConnection,
    user_id: i64,
    title_id: i64,
) -> Result<Option<(EntryState, DateTime<Utc>)>, ApiError> {
    let row: Option<StateRow> = sqlx::query_as(state_select!(""))
        .bind(user_id)
        .bind(title_id)
        .fetch_optional(conn)
        .await?;
    Ok(row
        .map(|r| (r.updated_at, r.state()))
        .map(|(at, s)| (s, at)))
}

pub async fn patch(
    db: &PgPool,
    user_id: i64,
    title_id: i64,
    req: PatchEntry,
) -> Result<Entry, ApiError> {
    let mut tx = db.begin().await?;
    let row: StateRow = sqlx::query_as(state_select!(" for update"))
        .bind(user_id)
        .bind(title_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("entry not found".into()))?;
    let facts: TitleFacts = visibility::require_visible_any(&mut tx, title_id).await?;
    // под той же блокировкой: отдельное чтение перед записью гонку бы не закрыло
    if req
        .expected_updated_at
        .is_some_and(|at| at != row.updated_at)
    {
        return Err(ApiError::Conflict(
            "the entry has changed since it was read".into(),
        ));
    }
    let entry_id = row.id;
    let prev = row.state();
    let patch = Patch {
        status: req.status,
        progress: req.progress,
        volumes: req.progress_volumes,
        rating: req.rating,
        note: req.note,
    };
    let out = rules::apply(&prev, &patch, &facts, Utc::now())?;
    if !out.changed {
        // Повтор той же операции: ничего не пишем, не двигаем updated_at и не шлём событий.
        let entry = fetch_entry(&mut tx, user_id, title_id, false)
            .await?
            .ok_or_else(|| ApiError::NotFound("entry not found".into()))?;
        return Ok(entry);
    }
    let s = &out.state;
    sqlx::query(
        "update diary.entries set status = $2, progress = $3, rating = $4, note = $5, started_at = $6, finished_at = $7, progress_volumes = $8,
                known_chapters = least(known_chapters, $3)
         where id = $1",
    )
    .bind(entry_id)
    .bind(s.status)
    .bind(s.progress)
    .bind(s.rating)
    .bind(&s.note)
    .bind(s.started_at)
    .bind(s.finished_at)
    .bind(s.volumes)
    .execute(&mut *tx)
    .await?;
    journal_changes(&mut tx, user_id, title_id, &out.changes).await?;
    events::emit(
        &mut tx,
        topic::DIARY_ENTRY_UPDATED,
        Some(user_id),
        event_data(
            entry_id,
            title_id,
            s,
            json!({"changes": changes_json(&out.changes)}),
        ),
    )
    .await?;
    if out.completed_now {
        events::emit(
            &mut tx,
            topic::DIARY_ENTRY_COMPLETED,
            Some(user_id),
            event_data(entry_id, title_id, s, json!({"finished_at": s.finished_at})),
        )
        .await?;
    }
    let entry = fetch_entry(&mut tx, user_id, title_id, out.completed_now)
        .await?
        .ok_or_else(|| ApiError::internal(anyhow::anyhow!("updated entry is not visible")))?;
    tx.commit().await?;
    Ok(entry)
}

/// Главы, знакомые по аниме, теперь и прочитаны: они входят в статистику. Повтор ничего не меняет.
pub async fn mark_known_read(db: &PgPool, user_id: i64, title_id: i64) -> Result<Entry, ApiError> {
    let mut tx = db.begin().await?;
    let known: Option<i32> = sqlx::query_scalar(
        "select least(known_chapters, progress) from diary.entries where user_id = $1 and title_id = $2 for update",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(known) = known.filter(|n| *n > 0) {
        sqlx::query(
            "update diary.entries set known_chapters = 0 where user_id = $1 and title_id = $2",
        )
        .bind(user_id)
        .bind(title_id)
        .execute(&mut *tx)
        .await?;
        let read = json!({"from": 0, "to": known});
        journal(&mut tx, user_id, title_id, "progress", read).await?;
    }
    let entry = fetch_entry(&mut tx, user_id, title_id, false)
        .await?
        .ok_or_else(|| ApiError::NotFound("entry not found".into()))?;
    tx.commit().await?;
    Ok(entry)
}

pub async fn delete(db: &PgPool, user_id: i64, title_id: i64) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let removed: Option<(i64, Status, i32, String)> = sqlx::query_as(
        "delete from diary.entries where user_id = $1 and title_id = $2
         returning id, status, progress, (select t.media_type from catalog.titles t where t.id = title_id)",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (entry_id, status, progress, media) =
        removed.ok_or_else(|| ApiError::NotFound("entry not found".into()))?;
    // Место на тарифе освобождается.
    let feature = entries_feature(MediaType::from_column(&media));
    entitlements::release_conn(&mut tx, user_id, feature, 1).await?;
    journal(
        &mut tx,
        user_id,
        title_id,
        "removed",
        json!({"status": status, "progress": progress}),
    )
    .await?;
    events::emit(
        &mut tx,
        topic::DIARY_ENTRY_REMOVED,
        Some(user_id),
        json!({"entry_id": entry_id, "title_id": title_id, "status": status, "progress": progress}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Что журнал помнит о добавлении: `progress` — отмеченное человеком, знакомые по аниме главы отдельно (`known`); тома — только если они есть (манга), источник — если тайтл добавили из него.
fn added_payload(s: &EntryState, provider: Option<&str>, known: i32) -> Value {
    let mut out = json!({"status": s.status, "progress": s.progress - known.min(s.progress), "rating": s.rating});
    if known > 0 {
        out["known"] = json!(known.min(s.progress));
    }
    if s.volumes > 0 {
        out["volumes"] = json!(s.volumes);
    }
    if let Some(p) = provider {
        out["provider"] = json!(p);
    }
    out
}
