//! Чтение данных друга: дневник и история. Доступ определяет только [`access::resolve`] (связь есть, блокировки нет) и уровень, который друг выдал
//! спрашивающему. Заметки не показываются никогда; оценки — с уровня `ratings`; лента событий — с уровня `history`. Закрытое не обозначается ни `null`, ни счётчиком:
//! при недостаточном уровне ответ пустой, а `access` называет текущий уровень. Кеша нет: отзыв действует сразу.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::access::{self, Level};
use crate::services::providers::MediaType;
use crate::{
    error::ApiError,
    services::{
        catalog::brief::{TitleBrief, TitleBriefRow},
        diary::{
            Status,
            cursor::Cursor,
            entries::{self, StatusCounts},
        },
    },
};

/// Тома есть только у манги: у аниме поля нет, а не ноль.
macro_rules! manga_volumes {
    () => {
        "case when t.media_type = 'manga' then e.progress_volumes end as progress_volumes"
    };
}

const DEFAULT_PAGE: i64 = 10;
const MAX_PAGE: i64 = 30;

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendEntry {
    pub title: TitleBrief,
    pub status: Status,
    /// Серия, у манги — глава.
    pub progress: i32,
    /// Прочитано томов; только у манги.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress_volumes: Option<i32>,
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
    /// Сколько у друга записей в каждом статусе (для вкладок; не зависит от фильтра `status`). При `none` — нули.
    pub counts: StatusCounts,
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

/// Друг, у которого есть тайтл: что он разрешил видеть и что у него в дневнике.
#[derive(Debug, Serialize, ToSchema)]
pub struct TitleFriend {
    pub link_id: i64,
    /// Как человек называется у друзей: его alias, иначе имя из хаба.
    pub name: String,
    /// Что друг разрешил вам смотреть (здесь всегда `list` или выше: закрытые друзья не показываются).
    pub access: Level,
    pub status: Status,
    /// Серия, у манги — глава.
    pub progress: i32,
    /// Прочитано томов; только у манги.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress_volumes: Option<i32>,
    /// Оценка друга: только с уровня `ratings`; иначе поля нет в ответе.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<i16>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TitleFriends {
    pub items: Vec<TitleFriend>,
}

#[derive(FromRow)]
struct TitleFriendRow {
    link_id: i64,
    name: String,
    level: String,
    status: String,
    progress: i32,
    progress_volumes: Option<i32>,
    rating: Option<i16>,
}

/// Друзья, у которых этот тайтл есть в дневнике, одним запросом. Права те же, что у [`diary`]: связь не заблокирована, друг выдал уровень `list` и выше
/// (друзья с уровнем `none` не показываются вовсе, чтобы не выдать, что тайтл у них есть); оценка — с `ratings`; скрытые тайтлы и хентай не показываются.
pub async fn title_friends(
    db: &PgPool,
    viewer: i64,
    title_id: i64,
) -> Result<TitleFriends, ApiError> {
    let rows: Vec<TitleFriendRow> = sqlx::query_as(concat!(
        "select l.id as link_id, ",
        person_name!("os.alias", "u.display_name"),
        " as name, ",
        effective_level!("g.level", "os.default_level"),
        " as level, e.status, e.progress, ",
        manga_volumes!(),
        ", e.rating
         from friends.links l
         cross join lateral (select case when l.user_a = $1 then l.user_b else l.user_a end as other_id) o
         join hub.users u on u.id = o.other_id and u.status = 'active'
         left join friends.settings os on os.user_id = o.other_id
         left join friends.grants g on g.owner_id = o.other_id and g.friend_id = $1
         join diary.entries e on e.user_id = o.other_id and e.title_id = $2
         join catalog.titles t on t.id = e.title_id
         where (l.user_a = $1 or l.user_b = $1) and ",
        visible_any!("t"),
        " and not exists (select 1 from friends.blocks b
                           where (b.blocker_id = $1 and b.blocked_id = o.other_id)
                              or (b.blocked_id = $1 and b.blocker_id = o.other_id))
         order by name, l.id limit 200"
    ))
    .bind(viewer)
    .bind(title_id)
    .fetch_all(db)
    .await?;
    Ok(TitleFriends {
        items: rows
            .into_iter()
            .filter_map(|r| {
                let access = Level::parse(&r.level);
                (access >= Level::List).then(|| TitleFriend {
                    link_id: r.link_id,
                    name: r.name,
                    access,
                    status: serde_json::from_value(serde_json::Value::String(r.status))
                        .unwrap_or(Status::Planned),
                    progress: r.progress,
                    progress_volumes: r.progress_volumes,
                    rating: if access >= Level::Ratings {
                        r.rating
                    } else {
                        None
                    },
                })
            })
            .collect(),
    })
}

fn decode_cursor(c: &str) -> Result<(DateTime<Utc>, i64), ApiError> {
    let c = Cursor::decode(c)?;
    Ok((c.time()?, c.id))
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
    #[sqlx(flatten)]
    title: TitleBriefRow,
    status: String,
    progress: i32,
    progress_volumes: Option<i32>,
    rating: Option<i16>,
    updated_at: DateTime<Utc>,
}

/// Дневник друга по выданному уровню (`list` и выше), записи по недавним изменениям; хентай и скрытые тайтлы не показываются.
pub async fn diary(
    db: &PgPool,
    viewer: i64,
    link_id: i64,
    media: MediaType,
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
            counts: StatusCounts::default(),
        });
    }
    let rows: Vec<EntryRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", e.status, e.progress, ",
        manga_volumes!(),
        ", e.rating, e.updated_at
         from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and ",
        visible_media!("t", "$6"),
        " and ($2::text is null or e.status = $2)
           and ($3::timestamptz is null or (e.updated_at, e.title_id) < ($3, $4))
         order by e.updated_at desc, e.title_id desc limit $5"
    ))
    .bind(r.other)
    .bind(status)
    .bind(cur.map(|c| c.0))
    .bind(cur.map(|c| c.1))
    .bind(limit + 1)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let more = rows.len() as i64 > limit;
    let page: Vec<EntryRow> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if more {
        page.last()
            .map(|r| Cursor::at(r.updated_at, r.title.t_id).encode())
    } else {
        None
    };
    let show_ratings = r.level >= Level::Ratings;
    Ok(FriendDiary {
        access: r.level,
        next_cursor,
        counts: entries::status_counts(db, r.other, media).await?,
        items: page
            .into_iter()
            .map(|e| FriendEntry {
                title: e.title.into(),
                status: serde_json::from_value(serde_json::Value::String(e.status))
                    .unwrap_or(Status::Planned),
                progress: e.progress,
                progress_volumes: e.progress_volumes,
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
    #[sqlx(flatten)]
    title: TitleBriefRow,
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
    media: MediaType,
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
    let (items, next_cursor) = events_page(db, r.other, media, cur, limit).await?;
    Ok(FriendHistory {
        access: r.level,
        items,
        next_cursor,
    })
}

/// Страница событий владельца без проверки прав: вызывающий уже проверил уровень (`history`, профиль). Курсор следующей страницы — в втором значении.
pub async fn events_page(
    db: &PgPool,
    owner: i64,
    media: MediaType,
    cur: Option<(DateTime<Utc>, i64)>,
    limit: i64,
) -> Result<(Vec<FriendEvent>, Option<String>), ApiError> {
    let rows: Vec<EventRow> = sqlx::query_as(concat!(
        "select ev.id, ev.kind, ev.payload, ev.created_at, ",
        title_brief_cols!("t"),
        "
         from diary.events ev join catalog.titles t on t.id = ev.title_id
         where ev.user_id = $1 and ev.kind in ('added', 'status', 'progress', 'rating') and ",
        visible_media!("t", "$5"),
        " and not (ev.kind = 'added' and coalesce((ev.payload->>'imported')::boolean, false))
           and ($2::timestamptz is null or (ev.created_at, ev.id) < ($2, $3))
         order by ev.created_at desc, ev.id desc limit $4"
    ))
    .bind(owner)
    .bind(cur.map(|c| c.0))
    .bind(cur.map(|c| c.1))
    .bind(limit + 1)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let more = rows.len() as i64 > limit;
    let page: Vec<EventRow> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if more {
        page.last().map(|r| Cursor::at(r.created_at, r.id).encode())
    } else {
        None
    };
    let items = page
        .into_iter()
        .map(|e| FriendEvent {
            data: sanitize(&e.kind, &e.payload),
            kind: e.kind,
            at: e.created_at,
            title: e.title.into(),
        })
        .collect();
    Ok((items, next_cursor))
}
