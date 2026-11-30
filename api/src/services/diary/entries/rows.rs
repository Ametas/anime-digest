use super::*;

#[derive(FromRow)]
pub(super) struct EntryRow {
    #[sqlx(flatten)]
    pub(super) title: TitleBriefRow,
    pub(super) status: Status,
    pub(super) progress: i32,
    pub(super) rating: Option<i16>,
    pub(super) note: Option<String>,
    pub(super) started_at: Option<DateTime<Utc>>,
    pub(super) finished_at: Option<DateTime<Utc>>,
    pub(super) updated_at: DateTime<Utc>,
}

impl EntryRow {
    pub(super) fn into_entry(self, completed_now: bool) -> Entry {
        Entry {
            title: self.title.into(),
            status: self.status,
            progress: self.progress,
            rating: self.rating,
            note: self.note,
            started_at: self.started_at,
            finished_at: self.finished_at,
            updated_at: self.updated_at,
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

pub(super) async fn fetch_entry(
    conn: &mut PgConnection,
    user_id: i64,
    title_id: i64,
    completed_now: bool,
) -> Result<Option<Entry>, ApiError> {
    let row = sqlx::query_as::<_, EntryRow>(concat!(
        entry_select!(""),
        " where e.user_id = $1 and e.title_id = $2 and ",
        visible!("t")
    ))
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|r| r.into_entry(completed_now)))
}
