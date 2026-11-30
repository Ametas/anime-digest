//! Чтение данных друга: дневник и история. Доступ определяет только [`access::resolve`] (связь есть, блокировки нет) и уровень, который друг выдал
//! спрашивающему. Заметки не показываются никогда; оценки — с уровня `ratings`; лента событий — с уровня `history`. Закрытое не обозначается ни `null`, ни счётчиком:
//! при недостаточном уровне ответ пустой, а `access` называет текущий уровень. Кеша нет: отзыв действует сразу.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::access::{self, Level};
use crate::{
    error::ApiError,
    services::diary::{Status, entries::TitleBrief},
};

const DEFAULT_PAGE: i64 = 10;
const MAX_PAGE: i64 = 30;

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendEntry {
    pub title: TitleBrief,
    pub status: Status,
    pub progress: i32,
    /// Оценка друга: только если он выдал уровень `ratings` или выше; иначе поля нет в ответе.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<i16>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendDiary {
    /// Что друг разрешил вам смотреть: `none`, `list`, `ratings`, `history`. При `none` записей и счётчиков нет.
    pub access: Level,
    pub items: Vec<FriendEntry>,
    /// Курсор следующей страницы; пусто на последней.
    pub next_cursor: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendEvent {
    /// `added`, `status`, `progress`, `rating`.
    pub kind: String,
    pub title: TitleBrief,
    pub at: DateTime<Utc>,
    /// Только разрешённые поля события (`status`, `progress`, `from`, `to`); заметки и служебные флаги не отдаются.
    pub data: serde_json::Value,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendHistory {
    pub access: Level,
    pub items: Vec<FriendEvent>,
    pub next_cursor: Option<String>,
}

/// Поля тайтла из строки запроса: структура вместо десятка аргументов.
struct BriefRow {
    id: i64,
    name: String,
    name_orig: String,
    kind: Option<String>,
    year: Option<i32>,
    release_status: String,
    episodes_total: Option<i32>,
    episodes_aired: i32,
    score: Option<f64>,
    poster_url: Option<String>,
}

fn brief(r: BriefRow) -> TitleBrief {
    TitleBrief {
        id: r.id,
        name: r.name,
        name_orig: r.name_orig,
        kind: r.kind,
        year: r.year,
        release_status: r.release_status,
        episodes_total: r.episodes_total,
        episodes_aired: r.episodes_aired,
        score: r.score,
        poster_url: r.poster_url,
        sources: Vec::new(),
        franchise_id: None,
    }
}

fn encode_cursor(at: DateTime<Utc>, id: i64) -> String {
    URL_SAFE_NO_PAD.encode(format!(
        "{}|{id}",
        at.to_rfc3339_opts(SecondsFormat::Micros, true)
    ))
}

fn decode_cursor(c: &str) -> Result<(DateTime<Utc>, i64), ApiError> {
    let bad = || ApiError::invalid("invalid cursor");
    let raw =
        String::from_utf8(URL_SAFE_NO_PAD.decode(c).map_err(|_| bad())?).map_err(|_| bad())?;
    let (ts, id) = raw.split_once('|').ok_or_else(bad)?;
    Ok((
        DateTime::parse_from_rfc3339(ts)
            .map_err(|_| bad())?
            .with_timezone(&Utc),
        id.parse().map_err(|_| bad())?,
    ))
}

fn page_size(limit: Option<i64>) -> Result<i64, ApiError> {
    let limit = limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_PAGE}")));
    }
    Ok(limit)
}

#[derive(FromRow)]
struct EntryRow {
    t_id: i64,
    name: String,
    name_orig: String,
    kind: Option<String>,
    year: Option<i32>,
    release_status: String,
    episodes_total: Option<i32>,
    episodes_aired: i32,
    score: Option<f64>,
    poster_url: Option<String>,
    status: String,
    progress: i32,
    rating: Option<i16>,
    updated_at: DateTime<Utc>,
}

/// Дневник друга по выданному уровню (`list` и выше), записи по недавним изменениям; хентай и скрытые тайтлы не показываются.
pub async fn diary(
    db: &PgPool,
    viewer: i64,
    link_id: i64,
    status: Option<Status>,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<FriendDiary, ApiError> {
    let limit = page_size(limit)?;
    let cur = cursor.map(decode_cursor).transpose()?;
    let r = access::resolve(db, viewer, link_id).await?;
    if r.level < Level::List {
        return Ok(FriendDiary {
            access: r.level,
            items: Vec::new(),
            next_cursor: None,
        });
    }
    let rows: Vec<EntryRow> = sqlx::query_as(concat!(
        "select t.id as t_id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind, extract(year from t.aired_on)::int as year,
                t.release_status, t.episodes_total, t.episodes_aired, t.score::float8 as score, t.poster_url,
                e.status, e.progress, e.rating, e.updated_at
         from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and ",
        visible!("t"),
        " and ($2::text is null or e.status = $2)
           and ($3::timestamptz is null or (e.updated_at, e.title_id) < ($3, $4))
         order by e.updated_at desc, e.title_id desc limit $5"
    ))
    .bind(r.other)
    .bind(status)
    .bind(cur.map(|c| c.0))
    .bind(cur.map(|c| c.1))
    .bind(limit + 1)
    .fetch_all(db)
    .await?;
    let more = rows.len() as i64 > limit;
    let page: Vec<EntryRow> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if more {
        page.last().map(|r| encode_cursor(r.updated_at, r.t_id))
    } else {
        None
    };
    let show_ratings = r.level >= Level::Ratings;
    Ok(FriendDiary {
        access: r.level,
        next_cursor,
        items: page
            .into_iter()
            .map(|e| FriendEntry {
                title: brief(BriefRow {
                    id: e.t_id,
                    name: e.name,
                    name_orig: e.name_orig,
                    kind: e.kind,
                    year: e.year,
                    release_status: e.release_status,
                    episodes_total: e.episodes_total,
                    episodes_aired: e.episodes_aired,
                    score: e.score,
                    poster_url: e.poster_url,
                }),
                status: serde_json::from_value(serde_json::Value::String(e.status))
                    .unwrap_or(Status::Planned),
                progress: e.progress,
                rating: if show_ratings { e.rating } else { None },
                updated_at: e.updated_at,
            })
            .collect(),
    })
}

#[derive(FromRow)]
struct EventRow {
    id: i64,
    kind: String,
    payload: serde_json::Value,
    created_at: DateTime<Utc>,
    t_id: i64,
    name: String,
    name_orig: String,
    t_kind: Option<String>,
    year: Option<i32>,
    release_status: String,
    episodes_total: Option<i32>,
    episodes_aired: i32,
    score: Option<f64>,
    poster_url: Option<String>,
}

/// Оставляет в полезной нагрузке события только то, что можно показать другу.
fn sanitize(kind: &str, payload: &serde_json::Value) -> serde_json::Value {
    let keys: &[&str] = match kind {
        "added" => &["status", "progress"],
        _ => &["from", "to"],
    };
    let mut out = serde_json::Map::new();
    for k in keys {
        if let Some(v) = payload.get(*k) {
            out.insert((*k).to_string(), v.clone());
        }
    }
    serde_json::Value::Object(out)
}

/// Лента событий друга (`history`): добавил, сменил статус, отметил серию, оценил. Заметки и удаления не показываются.
pub async fn history(
    db: &PgPool,
    viewer: i64,
    link_id: i64,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<FriendHistory, ApiError> {
    let limit = page_size(limit)?;
    let cur = cursor.map(decode_cursor).transpose()?;
    let r = access::resolve(db, viewer, link_id).await?;
    if r.level < Level::History {
        return Ok(FriendHistory {
            access: r.level,
            items: Vec::new(),
            next_cursor: None,
        });
    }
    let rows: Vec<EventRow> = sqlx::query_as(concat!(
        "select ev.id, ev.kind, ev.payload, ev.created_at, t.id as t_id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind as t_kind,
                extract(year from t.aired_on)::int as year, t.release_status, t.episodes_total, t.episodes_aired, t.score::float8 as score, t.poster_url
         from diary.events ev join catalog.titles t on t.id = ev.title_id
         where ev.user_id = $1 and ev.kind in ('added', 'status', 'progress', 'rating') and ",
        visible!("t"),
        " and not (ev.kind = 'added' and coalesce((ev.payload->>'imported')::boolean, false))
           and ($2::timestamptz is null or (ev.created_at, ev.id) < ($2, $3))
         order by ev.created_at desc, ev.id desc limit $4"
    ))
    .bind(r.other)
    .bind(cur.map(|c| c.0))
    .bind(cur.map(|c| c.1))
    .bind(limit + 1)
    .fetch_all(db)
    .await?;
    let more = rows.len() as i64 > limit;
    let page: Vec<EventRow> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if more {
        page.last().map(|r| encode_cursor(r.created_at, r.id))
    } else {
        None
    };
    Ok(FriendHistory {
        access: r.level,
        next_cursor,
        items: page
            .into_iter()
            .map(|e| FriendEvent {
                data: sanitize(&e.kind, &e.payload),
                kind: e.kind,
                at: e.created_at,
                title: brief(BriefRow {
                    id: e.t_id,
                    name: e.name,
                    name_orig: e.name_orig,
                    kind: e.t_kind,
                    year: e.year,
                    release_status: e.release_status,
                    episodes_total: e.episodes_total,
                    episodes_aired: e.episodes_aired,
                    score: e.score,
                    poster_url: e.poster_url,
                }),
            })
            .collect(),
    })
}
