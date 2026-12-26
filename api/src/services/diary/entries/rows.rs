use super::*;

#[derive(FromRow)]
pub(super) struct EntryRow {
    #[sqlx(flatten)]
    pub(super) title: TitleBriefRow,
    pub(super) status: Status,
    pub(super) progress: i32,
    pub(super) progress_volumes: i32,
    pub(super) known_chapters: i32,
    pub(super) rating: Option<i16>,
    pub(super) note: Option<String>,
    pub(super) started_at: Option<DateTime<Utc>>,
    pub(super) finished_at: Option<DateTime<Utc>>,
    pub(super) updated_at: DateTime<Utc>,
}

impl EntryRow {
    pub(super) fn into_entry(self, completed_now: bool) -> Entry {
        let title = TitleBrief::from(self.title);
        Entry {
            progress_volumes: title.manga.is_some().then_some(self.progress_volumes),
            known_chapters: Some(self.known_chapters.min(self.progress)).filter(|n| *n > 0),
            title,
            status: self.status,
            progress: self.progress,
            rating: self.rating,
            note: self.note,
            started_at: self.started_at,
            finished_at: self.finished_at,
            updated_at: self.updated_at,
            advised_by: None,
            completed_now,
        }
    }
}

#[derive(FromRow)]
pub(super) struct ListRow {
    #[sqlx(flatten)]
    pub(super) row: EntryRow,
    pub(super) sort_key: String,
}

/// Подписывает записи маскотом, который их посоветовал.
pub(super) async fn sign(
    conn: &mut PgConnection,
    user_id: i64,
    entries: &mut [Entry],
) -> Result<(), ApiError> {
    let ids: Vec<i64> = entries.iter().map(|e| e.title.id).collect();
    let by = mascot_picks::advisers(conn, user_id, &ids).await?;
    for e in entries {
        e.advised_by = by.get(&e.title.id).copied();
    }
    Ok(())
}

pub(super) async fn fetch_entry(
    conn: &mut PgConnection,
    user_id: i64,
    title_id: i64,
    completed_now: bool,
) -> Result<Option<Entry>, ApiError> {
    let row = sqlx::query_as::<_, EntryRow>(concat!(
        entry_select!(""),
        " where e.user_id = $1 and e.title_id = $2 and ",
        visible_any!("t")
    ))
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(mut entry) = row.map(|r| r.into_entry(completed_now)) else {
        return Ok(None);
    };
    sign(conn, user_id, std::slice::from_mut(&mut entry)).await?;
    Ok(Some(entry))
}
