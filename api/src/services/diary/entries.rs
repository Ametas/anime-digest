//! Записи дневника: создание, чтение, изменение, удаление, списки и сводка. Правила — в [`super::rules`].
//!
//! Каждая операция — одна транзакция: запись, счётчик лимита, журнал `diary.events` и событие outbox фиксируются вместе или
//! не фиксируются совсем. Изменения принимают абсолютные значения и идемпотентны; запись блокируется `FOR UPDATE`,
//! поэтому параллельные изменения не теряются.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;

use super::{
    MAX_ENTRIES_FEATURE, Status, double_option,
    rules::{self, Changes, EntryState, Patch},
};
use crate::{
    error::ApiError,
    services::{
        catalog::visibility::{self, TitleFacts},
        entitlements, events,
        events::topic,
    },
};

pub const MAX_PAGE: i64 = 50;
const DEFAULT_PAGE: i64 = 8;

/// Тайтл рядом с записью: достаточно, чтобы нарисовать строку списка и карточку.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TitleBrief {
    pub id: i64,
    pub name: String,
    pub name_orig: String,
    pub kind: Option<String>,
    pub year: Option<i32>,
    /// `anons`, `ongoing`, `released`.
    pub release_status: String,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    pub score: Option<f64>,
    pub poster_url: Option<String>,
    /// Допущенные источники, давшие данные тайтла (заполняется при выдаче).
    pub sources: Vec<crate::services::catalog::personal::TitleSource>,
    /// Франшиза каталога, в которой не меньше двух видимых тайтлов (иначе `null`): по ней открывается экран франшизы (заполняется при выдаче).
    pub franchise_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Entry {
    pub title: TitleBrief,
    pub status: Status,
    pub progress: i32,
    pub rating: Option<i16>,
    pub note: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    /// Истинно только в ответе на запрос, который перевёл запись в `completed` (бот предлагает оценку).
    pub completed_now: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreateResult {
    /// `false`, если запись по этому тайтлу уже была (возвращена существующая без изменений).
    pub created: bool,
    pub entry: Entry,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateEntry {
    pub title_id: i64,
    /// По умолчанию `planned`.
    pub status: Option<Status>,
    pub progress: Option<i32>,
    pub rating: Option<i16>,
    pub note: Option<String>,
}

/// Изменение записи: абсолютные значения. Отсутствующее поле не меняется; `null` у `rating` и `note` очищает.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchEntry {
    pub status: Option<Status>,
    /// На какой серии пользователь остановился (целевое значение, а не «+1»).
    pub progress: Option<i32>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<i16>, nullable = true)]
    pub rating: Option<Option<i16>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>, nullable = true)]
    pub note: Option<Option<String>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StatusCounts {
    pub planned: i64,
    pub watching: i64,
    pub completed: i64,
    pub on_hold: i64,
    pub dropped: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Summary {
    pub counts: StatusCounts,
    /// Видимых записей всего.
    pub total: i64,
    /// Те же счётчики в строках списка, сгруппированного по франшизам (`GET /me/diary/groups`): франшиза с несколькими записями — одна строка,
    /// она считается в каждом статусе, в котором у неё есть запись.
    pub grouped: StatusCounts,
    /// Строк в списке по франшизам на вкладке «Все».
    pub grouped_total: i64,
    /// Лимит записей на тарифе; пусто = безлимит.
    pub limit: Option<i64>,
    /// Сколько записей занято по счётчику лимита.
    pub used: i64,
    pub remaining: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EntryPage {
    pub items: Vec<Entry>,
    /// Курсор следующей страницы; пусто на последней. Непрозрачная строка: передавайте как есть.
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    /// Недавно изменённые первыми.
    Recent,
    /// По названию.
    Name,
}

// ---------- выборка записи с тайтлом ----------

macro_rules! entry_select {
    ($extra:literal) => {
        concat!(
            "select t.id as t_id, coalesce(t.name_ru, t.name_orig) as t_name, t.name_orig as t_name_orig, t.kind as t_kind,
                    extract(year from t.aired_on)::int as t_year, t.release_status as t_release_status,
                    t.episodes_total as t_episodes_total, t.episodes_aired as t_episodes_aired,
                    t.score::float8 as t_score, t.poster_url as t_poster_url,
                    e.status, e.progress, e.rating, e.note, e.started_at, e.finished_at, e.updated_at",
            $extra,
            "
             from diary.entries e join catalog.titles t on t.id = e.title_id"
        )
    };
}

#[derive(FromRow)]
struct EntryRow {
    t_id: i64,
    t_name: String,
    t_name_orig: String,
    t_kind: Option<String>,
    t_year: Option<i32>,
    t_release_status: String,
    t_episodes_total: Option<i32>,
    t_episodes_aired: i32,
    t_score: Option<f64>,
    t_poster_url: Option<String>,
    status: Status,
    progress: i32,
    rating: Option<i16>,
    note: Option<String>,
    started_at: Option<DateTime<Utc>>,
    finished_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
}

impl EntryRow {
    fn into_entry(self, completed_now: bool) -> Entry {
        Entry {
            title: TitleBrief {
                id: self.t_id,
                name: self.t_name,
                name_orig: self.t_name_orig,
                kind: self.t_kind,
                year: self.t_year,
                release_status: self.t_release_status,
                episodes_total: self.t_episodes_total,
                episodes_aired: self.t_episodes_aired,
                score: self.t_score,
                poster_url: self.t_poster_url,
                sources: Vec::new(),
                franchise_id: None,
            },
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
struct ListRow {
    #[sqlx(flatten)]
    row: EntryRow,
    sort_key: String,
}

async fn fetch_entry(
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

pub async fn get(db: &PgPool, user_id: i64, title_id: i64) -> Result<Entry, ApiError> {
    let mut conn = db.acquire().await?;
    fetch_entry(&mut conn, user_id, title_id, false)
        .await?
        .ok_or_else(|| ApiError::NotFound("entry not found".into()))
}

// ---------- журнал и события ----------

async fn journal(
    conn: &mut PgConnection,
    user_id: i64,
    title_id: i64,
    kind: &str,
    payload: Value,
) -> Result<(), ApiError> {
    sqlx::query(
        "insert into diary.events (user_id, title_id, kind, payload) values ($1, $2, $3, $4)",
    )
    .bind(user_id)
    .bind(title_id)
    .bind(kind)
    .bind(payload)
    .execute(conn)
    .await?;
    Ok(())
}

fn changes_json(c: &Changes) -> Value {
    let mut m = serde_json::Map::new();
    if let Some((from, to)) = c.status {
        m.insert("status".into(), json!({"from": from, "to": to}));
    }
    if let Some((from, to)) = c.progress {
        m.insert("progress".into(), json!({"from": from, "to": to}));
    }
    if let Some((from, to)) = c.rating {
        m.insert("rating".into(), json!({"from": from, "to": to}));
    }
    if c.note {
        m.insert("note".into(), json!(true));
    }
    Value::Object(m)
}

fn event_data(entry_id: i64, title_id: i64, s: &EntryState, extra: Value) -> Value {
    let mut v = json!({
        "entry_id": entry_id, "title_id": title_id,
        "status": s.status, "progress": s.progress, "rating": s.rating,
    });
    if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    v
}

/// Журнал `diary.events` по изменениям: по записи на каждое изменённое поле. Текст заметки в журнал не пишется.
async fn journal_changes(
    conn: &mut PgConnection,
    user_id: i64,
    title_id: i64,
    c: &Changes,
) -> Result<(), ApiError> {
    if let Some((from, to)) = c.status {
        journal(
            conn,
            user_id,
            title_id,
            "status",
            json!({"from": from, "to": to}),
        )
        .await?;
    }
    if let Some((from, to)) = c.progress {
        journal(
            conn,
            user_id,
            title_id,
            "progress",
            json!({"from": from, "to": to}),
        )
        .await?;
    }
    if let Some((from, to)) = c.rating {
        journal(
            conn,
            user_id,
            title_id,
            "rating",
            json!({"from": from, "to": to}),
        )
        .await?;
    }
    if c.note {
        journal(conn, user_id, title_id, "note", json!({})).await?;
    }
    Ok(())
}

// ---------- создание ----------

/// Создаёт запись (лимит тарифа проверяется в этой же транзакции). Если запись уже есть, возвращает её (`created = false`).
pub async fn create(db: &PgPool, user_id: i64, req: CreateEntry) -> Result<CreateResult, ApiError> {
    create_with(db, user_id, req, None).await
}

/// То же; `provider` — источник данных, если запись добавлена из результата живого поиска: он попадает в журнал и в событие `diary.entry_added`
/// отдельным полем `provider` (поле `source` занято: `api` или `import`).
pub async fn create_with(
    db: &PgPool,
    user_id: i64,
    req: CreateEntry,
    provider: Option<&str>,
) -> Result<CreateResult, ApiError> {
    let mut tx = db.begin().await?;
    let facts = visibility::require_visible(&mut tx, req.title_id).await?;
    let patch = Patch {
        status: req.status,
        progress: req.progress,
        rating: req.rating.map(Some),
        note: req.note.map(Some),
    };
    let out = rules::apply(&EntryState::blank(), &patch, &facts, Utc::now())?;
    let s = &out.state;
    let entry_id: Option<i64> = sqlx::query_scalar(
        "insert into diary.entries (user_id, title_id, status, progress, rating, note, started_at, finished_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8)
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
    entitlements::consume_conn(&mut tx, user_id, MAX_ENTRIES_FEATURE, Some(1)).await?;
    journal(
        &mut tx,
        user_id,
        facts.id,
        "added",
        match provider {
            Some(p) => json!({"status": s.status, "progress": s.progress, "rating": s.rating, "provider": p}),
            None => json!({"status": s.status, "progress": s.progress, "rating": s.rating}),
        },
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

// ---------- изменение ----------

#[derive(FromRow)]
struct Locked {
    id: i64,
    status: Status,
    progress: i32,
    rating: Option<i16>,
    note: Option<String>,
    started_at: Option<DateTime<Utc>>,
    finished_at: Option<DateTime<Utc>>,
}

pub async fn patch(
    db: &PgPool,
    user_id: i64,
    title_id: i64,
    req: PatchEntry,
) -> Result<Entry, ApiError> {
    let mut tx = db.begin().await?;
    let row: Locked = sqlx::query_as(
        "select id, status, progress, rating, note, started_at, finished_at from diary.entries
         where user_id = $1 and title_id = $2 for update",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::NotFound("entry not found".into()))?;
    let facts: TitleFacts = visibility::require_visible(&mut tx, title_id).await?;
    let prev = EntryState {
        status: row.status,
        progress: row.progress,
        rating: row.rating,
        note: row.note,
        started_at: row.started_at,
        finished_at: row.finished_at,
    };
    let patch = Patch {
        status: req.status,
        progress: req.progress,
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
        "update diary.entries set status = $2, progress = $3, rating = $4, note = $5, started_at = $6, finished_at = $7
         where id = $1",
    )
    .bind(row.id)
    .bind(s.status)
    .bind(s.progress)
    .bind(s.rating)
    .bind(&s.note)
    .bind(s.started_at)
    .bind(s.finished_at)
    .execute(&mut *tx)
    .await?;
    journal_changes(&mut tx, user_id, title_id, &out.changes).await?;
    events::emit(
        &mut tx,
        topic::DIARY_ENTRY_UPDATED,
        Some(user_id),
        event_data(
            row.id,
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
            event_data(row.id, title_id, s, json!({"finished_at": s.finished_at})),
        )
        .await?;
    }
    let entry = fetch_entry(&mut tx, user_id, title_id, out.completed_now)
        .await?
        .ok_or_else(|| ApiError::internal(anyhow::anyhow!("updated entry is not visible")))?;
    tx.commit().await?;
    Ok(entry)
}

// ---------- удаление ----------

pub async fn delete(db: &PgPool, user_id: i64, title_id: i64) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let removed: Option<(i64, Status, i32)> = sqlx::query_as(
        "delete from diary.entries where user_id = $1 and title_id = $2 returning id, status, progress",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (entry_id, status, progress) =
        removed.ok_or_else(|| ApiError::NotFound("entry not found".into()))?;
    // Место на тарифе освобождается.
    entitlements::release_conn(&mut tx, user_id, MAX_ENTRIES_FEATURE, 1).await?;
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

// ---------- списки и сводка ----------

pub async fn summary(db: &PgPool, user_id: i64) -> Result<Summary, ApiError> {
    let rows: Vec<(Status, i64)> = sqlx::query_as(concat!(
        "select e.status, count(*) from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and ",
        visible!("t"),
        " group by e.status"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let count = |s: Status| rows.iter().find(|(st, _)| *st == s).map_or(0, |(_, n)| *n);
    let counts = StatusCounts {
        planned: count(Status::Planned),
        watching: count(Status::Watching),
        completed: count(Status::Completed),
        on_hold: count(Status::OnHold),
        dropped: count(Status::Dropped),
    };
    // строки списка по франшизам: у франшизы свой идентификатор группы, у записи вне франшизы — отрицательный id тайтла
    let grouped_rows: Vec<(Status, i64)> = sqlx::query_as(concat!(
        "select e.status, count(distinct coalesce(ft.franchise_id, -e.title_id))
         from diary.entries e join catalog.titles t on t.id = e.title_id
         left join catalog.franchise_titles ft on ft.title_id = e.title_id
         where e.user_id = $1 and ",
        visible!("t"),
        " group by e.status"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let grouped_total: i64 = sqlx::query_scalar(concat!(
        "select count(distinct coalesce(ft.franchise_id, -e.title_id))
         from diary.entries e join catalog.titles t on t.id = e.title_id
         left join catalog.franchise_titles ft on ft.title_id = e.title_id
         where e.user_id = $1 and ",
        visible!("t")
    ))
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let gcount = |s: Status| {
        grouped_rows
            .iter()
            .find(|(st, _)| *st == s)
            .map_or(0, |(_, n)| *n)
    };
    let grouped = StatusCounts {
        planned: gcount(Status::Planned),
        watching: gcount(Status::Watching),
        completed: gcount(Status::Completed),
        on_hold: gcount(Status::OnHold),
        dropped: gcount(Status::Dropped),
    };
    let feature = entitlements::feature(db, user_id, MAX_ENTRIES_FEATURE).await?;
    let (limit, used) = match feature {
        Some(f) if f.enabled => (f.limit, f.used.unwrap_or(0)),
        _ => (Some(0), 0),
    };
    Ok(Summary {
        total: rows.iter().map(|(_, n)| *n).sum(),
        grouped,
        grouped_total,
        counts,
        limit,
        used,
        remaining: limit.map(|l| (l - used).max(0)),
    })
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    /// Для `recent` — время изменения (RFC 3339, микросекунды), для `name` — ключ сортировки.
    k: String,
    id: i64,
}

fn encode_cursor(c: &Cursor) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(c).unwrap_or_default())
}

fn decode_cursor(s: &str) -> Result<Cursor, ApiError> {
    URL_SAFE_NO_PAD
        .decode(s)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or_else(|| ApiError::invalid("invalid cursor"))
}

/// Записи пользователя по списку тайтлов (видимые), в порядке `title_ids`. Для группированного списка.
pub(super) async fn entries_by_titles(
    db: &PgPool,
    user_id: i64,
    title_ids: &[i64],
) -> Result<Vec<Entry>, ApiError> {
    let rows: Vec<EntryRow> = sqlx::query_as(concat!(
        entry_select!(""),
        " where e.user_id = $1 and e.title_id = any($2) and ",
        visible!("t")
    ))
    .bind(user_id)
    .bind(title_ids)
    .fetch_all(db)
    .await?;
    let mut entries: Vec<Entry> = rows.into_iter().map(|r| r.into_entry(false)).collect();
    entries.sort_by_key(|e| {
        title_ids
            .iter()
            .position(|id| *id == e.title.id)
            .unwrap_or(usize::MAX)
    });
    Ok(entries)
}

/// Соседи записи по франшизе для кнопок «Пред» и «След»: только записи дневника этого пользователя в порядке выхода.
#[derive(Debug, Serialize, ToSchema)]
pub struct EntryNeighbors {
    /// Предыдущая по выходу запись пользователя в той же франшизе.
    pub prev_title_id: Option<i64>,
    /// Следующая по выходу запись пользователя в той же франшизе.
    pub next_title_id: Option<i64>,
    /// Номер этой записи среди записей пользователя во франшизе (с 1); 0 — тайтл не во франшизе или записи нет.
    pub index: i32,
    /// Сколько записей пользователя во франшизе; 0 — тайтл не во франшизе. Соседей нет, пока записей меньше двух.
    pub total: i32,
}

/// Соседи записи по франшизе (в порядке выхода). Тайтл без франшизы или единственная запись во франшизе — без соседей.
pub async fn neighbors(
    db: &PgPool,
    user_id: i64,
    title_id: i64,
) -> Result<EntryNeighbors, ApiError> {
    let ids: Vec<i64> = sqlx::query_scalar(concat!(
        "select t.id from diary.entries e
         join catalog.titles t on t.id = e.title_id
         join catalog.franchise_titles ft on ft.title_id = t.id
         where e.user_id = $1 and ft.franchise_id = (select franchise_id from catalog.franchise_titles where title_id = $2) and ",
        visible!("t"),
        " order by t.aired_on nulls last, t.id"
    ))
    .bind(user_id)
    .bind(title_id)
    .fetch_all(db)
    .await?;
    let pos = ids.iter().position(|id| *id == title_id);
    let none = EntryNeighbors {
        prev_title_id: None,
        next_title_id: None,
        index: 0,
        total: 0,
    };
    Ok(match pos {
        Some(i) if ids.len() > 1 => EntryNeighbors {
            prev_title_id: i.checked_sub(1).map(|p| ids[p]),
            next_title_id: ids.get(i + 1).copied(),
            index: i as i32 + 1,
            total: ids.len() as i32,
        },
        _ => none,
    })
}

/// Все видимые записи пользователя по тайтлам одной франшизы в порядке выхода (по дате, затем по id тайтла).
pub(super) async fn franchise_entries(
    db: &PgPool,
    user_id: i64,
    franchise_id: i64,
) -> Result<Vec<Entry>, ApiError> {
    let rows: Vec<EntryRow> = sqlx::query_as(concat!(
        entry_select!(""),
        " join catalog.franchise_titles ft on ft.title_id = t.id
          where e.user_id = $1 and ft.franchise_id = $2 and ",
        visible!("t"),
        " order by t.aired_on nulls last, t.id"
    ))
    .bind(user_id)
    .bind(franchise_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| r.into_entry(false)).collect())
}

/// Фильтры списков дневника: вкладка (статус), жанр каталога и оценка. Пустые поля — «все».
#[derive(Debug, Clone, Copy, Default)]
pub struct ListFilter {
    pub status: Option<Status>,
    pub genre: Option<i64>,
    pub rating: Option<i16>,
}

impl ListFilter {
    /// Оценка в списке допустима только 1..10.
    pub fn validate(&self) -> Result<(), ApiError> {
        match self.rating {
            Some(r) if !(1..=10).contains(&r) => {
                Err(ApiError::invalid("rating must be between 1 and 10"))
            }
            _ => Ok(()),
        }
    }
}

pub async fn list(
    db: &PgPool,
    user_id: i64,
    filter: ListFilter,
    sort: Sort,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<EntryPage, ApiError> {
    filter.validate()?;
    let (status, genre, rating) = (filter.status, filter.genre, filter.rating);
    let limit = limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_PAGE}")));
    }
    let cur = cursor.map(decode_cursor).transpose()?;
    let rows: Vec<ListRow> = match sort {
        Sort::Recent => {
            let ts: Option<DateTime<Utc>> = match &cur {
                Some(c) => Some(
                    DateTime::parse_from_rfc3339(&c.k)
                        .map_err(|_| ApiError::invalid("invalid cursor"))?
                        .with_timezone(&Utc),
                ),
                None => None,
            };
            sqlx::query_as(concat!(
                entry_select!(", to_char(e.updated_at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') as sort_key"),
                " where e.user_id = $1 and ",
                visible!("t"),
                " and ($2::text is null or e.status = $2)
                  and ($6::bigint is null or exists (select 1 from catalog.title_genres tg where tg.title_id = t.id and tg.genre_id = $6))
                  and ($7::smallint is null or e.rating = $7)
                  and ($3::timestamptz is null or (e.updated_at, e.title_id) < ($3, $4))
                order by e.updated_at desc, e.title_id desc limit $5"
            ))
            .bind(user_id)
            .bind(status)
            .bind(ts)
            .bind(cur.as_ref().map(|c| c.id))
            .bind(limit + 1)
            .bind(genre)
            .bind(rating)
            .fetch_all(db)
            .await?
        }
        Sort::Name => sqlx::query_as(concat!(
            entry_select!(", lower(coalesce(t.name_ru, t.name_orig)) as sort_key"),
            " where e.user_id = $1 and ",
            visible!("t"),
            " and ($2::text is null or e.status = $2)
              and ($6::bigint is null or exists (select 1 from catalog.title_genres tg where tg.title_id = t.id and tg.genre_id = $6))
              and ($7::smallint is null or e.rating = $7)
              and ($3::text is null or (lower(coalesce(t.name_ru, t.name_orig)), e.title_id) > ($3, $4))
            order by lower(coalesce(t.name_ru, t.name_orig)), e.title_id limit $5"
        ))
        .bind(user_id)
        .bind(status)
        .bind(cur.as_ref().map(|c| c.k.clone()))
        .bind(cur.as_ref().map(|c| c.id))
        .bind(limit + 1)
        .bind(genre)
        .bind(rating)
        .fetch_all(db)
        .await?,
    };
    let more = rows.len() as i64 > limit;
    let page: Vec<ListRow> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if more {
        page.last().map(|r| {
            let k = match sort {
                Sort::Recent => r
                    .row
                    .updated_at
                    .to_rfc3339_opts(SecondsFormat::Micros, true),
                Sort::Name => r.sort_key.clone(),
            };
            encode_cursor(&Cursor { k, id: r.row.t_id })
        })
    } else {
        None
    };
    Ok(EntryPage {
        items: page.into_iter().map(|r| r.row.into_entry(false)).collect(),
        next_cursor,
    })
}
