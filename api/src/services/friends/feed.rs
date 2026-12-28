//! Экран «Друзья» целиком (`docs/friends-design.md`): что друзья смотрят сейчас, когда были активны, и общая лента «Что нового». Кто что открыл,
//! решает только [`access::open_friends`]; выключатели профиля («смотрит сейчас», активность) действуют и здесь. Кеша нет: отзыв действует сразу.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    access::{self, OpenFriend},
    profile::ProfileWatching,
    view::{self, EventRow, FriendEvent, shown_event},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{brief::TitleBriefRow, language},
        diary::cursor::Cursor,
    },
};

/// Обложек на карточке друга.
const WATCHING: i64 = 4;

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendNow {
    pub link_id: i64,
    /// Последняя отметка в дневнике; поля нет, если друг не открыл вам ленту.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_active: Option<DateTime<Utc>>,
    /// Что друг смотрит и читает сейчас, последнее отмеченное первым; пусто, если нечего показать или он это скрыл.
    pub watching: Vec<ProfileWatching>,
}

/// Только друзья, открывшие вам дневник (уровень `list` и выше).
#[derive(Debug, Serialize, ToSchema)]
pub struct FriendsNow {
    pub items: Vec<FriendNow>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedItem {
    pub link_id: i64,
    /// Имя друга: его alias, иначе имя из хаба.
    pub name: String,
    pub event: FriendEvent,
    /// Тайтл уже есть в вашем дневнике.
    pub in_diary: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendsFeed {
    pub items: Vec<FeedItem>,
    /// Курсор следующей страницы; пусто на последней.
    pub next_cursor: Option<String>,
}

#[derive(FromRow)]
struct WatchingRow {
    owner_id: i64,
    #[sqlx(flatten)]
    title: TitleBriefRow,
    progress: i32,
}

#[derive(FromRow)]
struct FeedRow {
    owner_id: i64,
    in_diary: bool,
    #[sqlx(flatten)]
    event: EventRow,
}

fn owners(friends: &[OpenFriend], shows: fn(&OpenFriend) -> bool) -> Vec<i64> {
    friends
        .iter()
        .filter(|f| shows(f))
        .map(|f| f.other)
        .collect()
}

/// Обложки «смотрит сейчас» всех друзей одним запросом.
async fn watching(
    db: &PgPool,
    owners: &[i64],
) -> Result<HashMap<i64, Vec<ProfileWatching>>, ApiError> {
    let rows: Vec<WatchingRow> = sqlx::query_as(concat!(
        "select o.id as owner_id, w.* from unnest($1::bigint[]) o(id)
         cross join lateral (select ",
        title_brief_cols!("t"),
        ", e.progress, e.updated_at from diary.entries e join catalog.titles t on t.id = e.title_id
           where e.user_id = o.id and e.status = 'watching' and ",
        visible_any!("t"),
        " order by e.updated_at desc, e.title_id desc limit $2) w
         order by o.id, w.updated_at desc, w.t_id desc"
    ))
    .bind(owners)
    .bind(WATCHING)
    .fetch_all(db)
    .await?;
    let mut by_owner: HashMap<i64, Vec<ProfileWatching>> = HashMap::new();
    for r in rows {
        by_owner
            .entry(r.owner_id)
            .or_default()
            .push(ProfileWatching {
                title: r.title.into(),
                progress: r.progress,
            });
    }
    Ok(by_owner)
}

/// Когда каждый в последний раз отмечал что-то в дневнике. Считаются только события, которые видны в ленте: скрытый тайтл времени не выдаёт.
async fn last_active(db: &PgPool, owners: &[i64]) -> Result<HashMap<i64, DateTime<Utc>>, ApiError> {
    let rows: Vec<(i64, DateTime<Utc>)> = sqlx::query_as(concat!(
        "select o.id, l.created_at from unnest($1::bigint[]) o(id)
         cross join lateral (select ev.created_at from diary.events ev join catalog.titles t on t.id = ev.title_id
           where ev.user_id = o.id and ",
        shown_event!(),
        " and ",
        visible_any!("t"),
        " order by ev.created_at desc limit 1) l"
    ))
    .bind(owners)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Карточки друзей: что смотрят и когда были активны.
pub async fn now(db: &PgPool, viewer: i64) -> Result<FriendsNow, ApiError> {
    let friends = access::open_friends(db, viewer).await?;
    let mut covers = watching(db, &owners(&friends, |f| f.show_watching)).await?;
    let titles = covers.values_mut().flatten().map(|w| &mut w.title);
    language::briefs_for(db, viewer, titles.collect()).await?;
    let active = last_active(db, &owners(&friends, OpenFriend::activity_open)).await?;
    Ok(FriendsNow {
        items: friends
            .into_iter()
            .map(|f| FriendNow {
                link_id: f.link_id,
                last_active: active.get(&f.other).copied(),
                watching: covers.remove(&f.other).unwrap_or_default(),
            })
            .collect(),
    })
}

/// Общая лента: события всех, кто открыл вам историю, новые первыми. Серии, отмеченные подряд, и исправленная оценка дают одну строку —
/// последнюю за полсуток, иначе один вечер одного человека занял бы всю ленту.
pub async fn feed(
    db: &PgPool,
    viewer: i64,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<FriendsFeed, ApiError> {
    let limit = view::page_size(limit)?;
    let cur = cursor.map(view::decode_cursor).transpose()?;
    let friends = access::open_friends(db, viewer).await?;
    let mut rows: Vec<FeedRow> = sqlx::query_as(concat!(
        "select p.*, exists (select 1 from diary.entries m where m.user_id = $1 and m.title_id = p.t_id) as in_diary
         from (select o.id as owner_id, x.* from unnest($2::bigint[]) o(id)
               cross join lateral (select ev.id, ev.kind, ev.payload, ev.created_at, ",
        title_brief_cols!("t"),
        " from diary.events ev join catalog.titles t on t.id = ev.title_id
                 where ev.user_id = o.id and ",
        shown_event!(),
        " and ",
        visible_any!("t"),
        " and ($3::timestamptz is null or (ev.created_at, ev.id) < ($3, $4))
                   and not (ev.kind in ('progress', 'rating') and exists (
                       select 1 from diary.events n
                       where n.user_id = ev.user_id and n.title_id = ev.title_id and n.kind = ev.kind
                         and (n.created_at, n.id) > (ev.created_at, ev.id) and n.created_at < ev.created_at + interval '12 hours'))
                 order by ev.created_at desc, ev.id desc limit $5) x
               order by x.created_at desc, x.id desc limit $5) p
         order by p.created_at desc, p.id desc"
    ))
    .bind(viewer)
    .bind(owners(&friends, OpenFriend::activity_open))
    .bind(cur.map(|c| c.0))
    .bind(cur.map(|c| c.1))
    .bind(limit + 1)
    .fetch_all(db)
    .await?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let next_cursor = rows
        .last()
        .filter(|_| more)
        .map(|r| Cursor::at(r.event.created_at, r.event.id).encode());
    let by_id: HashMap<i64, &OpenFriend> = friends.iter().map(|f| (f.other, f)).collect();
    let mut feed = FriendsFeed {
        items: rows
            .into_iter()
            .filter_map(|r| {
                let f = by_id.get(&r.owner_id)?;
                Some(FeedItem {
                    link_id: f.link_id,
                    name: f.name.clone(),
                    event: r.event.into(),
                    in_diary: r.in_diary,
                })
            })
            .collect(),
        next_cursor,
    };
    let titles = feed.items.iter_mut().map(|i| &mut i.event.title);
    language::briefs_for(db, viewer, titles.collect()).await?;
    Ok(feed)
}
