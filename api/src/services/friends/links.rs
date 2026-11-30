//! Список друзей, удаление из друзей, настройки видимости по другу.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    FEATURE_FRIENDS,
    access::{self, Level},
    emit, friend_not_found, link_event, sever,
};
use crate::{error::ApiError, services::entitlements};

/// Друг в списке. Идентификатор — только `link_id`; Telegram-данных и сведений о ботах нет.
#[derive(Debug, Serialize, ToSchema)]
pub struct FriendItem {
    pub link_id: i64,
    /// Как человек называется у друзей: его alias, иначе имя из хаба.
    pub name: String,
    pub since: DateTime<Utc>,
    /// Что я показываю этому другу.
    pub i_show: Level,
    /// Что он показывает мне (`none` — мне закрыто).
    pub they_show: Level,
    /// Принимаю ли я от него рекомендации.
    pub accept_shares: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FriendList {
    pub items: Vec<FriendItem>,
    /// Предел числа друзей по тарифу; пусто — без предела.
    pub limit: Option<i64>,
    pub used: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutPrefs {
    /// Что показывать этому другу; отсутствует — не менять.
    pub level: Option<Level>,
    /// Принимать ли от него рекомендации; отсутствует — не менять.
    pub accept_shares: Option<bool>,
}

#[derive(FromRow)]
struct Row {
    link_id: i64,
    name: String,
    since: DateTime<Utc>,
    i_show: String,
    they_show: String,
    accept_shares: bool,
}

impl From<Row> for FriendItem {
    fn from(r: Row) -> Self {
        Self {
            link_id: r.link_id,
            name: r.name,
            since: r.since,
            i_show: Level::parse(&r.i_show),
            they_show: Level::parse(&r.they_show),
            accept_shares: r.accept_shares,
        }
    }
}

const SELECT: &str = "select l.id as link_id,
        coalesce(nullif(s.alias, ''), nullif(u.display_name, ''), 'Без имени') as name,
        l.created_at as since,
        coalesce(mine.level, 'none') as i_show, coalesce(theirs.level, 'none') as they_show,
        coalesce(mine.accept_shares, true) as accept_shares
    from friends.links l
    cross join lateral (select case when l.user_a = $1 then l.user_b else l.user_a end as other_id) o
    join hub.users u on u.id = o.other_id and u.status = 'active'
    left join friends.settings s on s.user_id = o.other_id
    left join friends.grants mine on mine.owner_id = $1 and mine.friend_id = o.other_id
    left join friends.grants theirs on theirs.owner_id = o.other_id and theirs.friend_id = $1
    where (l.user_a = $1 or l.user_b = $1)
      and not exists (select 1 from friends.blocks b where (b.blocker_id = $1 and b.blocked_id = o.other_id) or (b.blocker_id = o.other_id and b.blocked_id = $1))";

pub async fn list(db: &PgPool, user_id: i64) -> Result<FriendList, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} order by name, l.id limit 200"
    )))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let f = entitlements::feature(db, user_id, FEATURE_FRIENDS).await?;
    let used = rows.len() as i64;
    Ok(FriendList {
        items: rows.into_iter().map(Into::into).collect(),
        limit: f.as_ref().and_then(|f| f.limit),
        used: f.as_ref().and_then(|f| f.used).unwrap_or(used),
    })
}

pub async fn get(db: &PgPool, user_id: i64, link_id: i64) -> Result<FriendItem, ApiError> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} and l.id = $2")))
        .bind(user_id)
        .bind(link_id)
        .fetch_optional(db)
        .await?;
    row.map(Into::into).ok_or_else(friend_not_found)
}

/// Убрать из друзей: доступ пропадает сразу у обоих, ожидающие отправки и неотправленные уведомления между ними гасятся.
pub async fn remove(db: &PgPool, user_id: i64, link_id: i64) -> Result<(), ApiError> {
    let r = access::resolve(db, user_id, link_id).await?;
    let mut tx = db.begin().await?;
    if sever(&mut tx, user_id, r.other).await? {
        emit(
            &mut tx,
            "friends.link_removed",
            user_id,
            link_event(link_id),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Изменить, что показывать этому другу, и принимать ли от него рекомендации. Отзыв (`none`) действует сразу.
pub async fn put_prefs(
    db: &PgPool,
    user_id: i64,
    link_id: i64,
    req: PutPrefs,
) -> Result<FriendItem, ApiError> {
    let r = access::resolve(db, user_id, link_id).await?;
    let mut tx = db.begin().await?;
    sqlx::query(
        "insert into friends.grants (owner_id, friend_id, level, accept_shares) values ($1, $2, coalesce($3, 'none'), coalesce($4, true))
         on conflict (owner_id, friend_id) do update set level = coalesce($3, friends.grants.level),
             accept_shares = coalesce($4, friends.grants.accept_shares), updated_at = now()",
    )
    .bind(user_id)
    .bind(r.other)
    .bind(req.level.map(Level::as_str))
    .bind(req.accept_shares)
    .execute(&mut *tx)
    .await?;
    if let Some(level) = req.level {
        emit(
            &mut tx,
            "friends.visibility_changed",
            user_id,
            serde_json::json!({ "link_id": link_id, "level": level.as_str() }),
        )
        .await?;
    }
    tx.commit().await?;
    get(db, user_id, link_id).await
}
