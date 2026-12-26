//! Единственное место проверки прав на данные друга. Все чтения чужих данных идут через [`resolve`]: связь должна существовать, не быть
//! заблокированной ни в одну сторону, а уровень видимости задаёт сам владелец. Никакого кеша: отзыв действует сразу.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::friend_not_found;
use crate::error::ApiError;

/// Что владелец показывает другу. Уровни вложены: каждый следующий включает предыдущие. Заметки не показываются никогда.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Ничего.
    None,
    /// Тайтлы, статус и прогресс.
    List,
    /// Плюс собственные оценки.
    Ratings,
    /// Плюс лента событий (добавил, сменил статус, отметил серию).
    History,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::List => "list",
            Self::Ratings => "ratings",
            Self::History => "history",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "list" => Self::List,
            "ratings" => Self::Ratings,
            "history" => Self::History,
            _ => Self::None,
        }
    }
}

/// Собеседник по связи и что он разрешил смотреть спрашивающему.
#[derive(Debug, Clone, Copy)]
pub struct Resolved {
    pub other: i64,
    /// Уровень, который `other` выдал `viewer`.
    pub level: Level,
}

/// Проверить связь `link_id` для `viewer`: она есть, `viewer` в ней участник, ни одна сторона не блокирует другую. Иначе — единый `friend_not_found`.
pub async fn resolve(db: &PgPool, viewer: i64, link_id: i64) -> Result<Resolved, ApiError> {
    let row: Option<(i64, String)> = sqlx::query_as(concat!(
        "select o.other_id, ",
        effective_level!("g.level", "os.default_level"),
        " as level
         from friends.links l
         cross join lateral (select case when l.user_a = $1 then l.user_b else l.user_a end as other_id) o
         left join friends.grants g on g.owner_id = o.other_id and g.friend_id = $1
         left join friends.settings os on os.user_id = o.other_id
         where l.id = $2 and (l.user_a = $1 or l.user_b = $1)
           and not exists (select 1 from friends.blocks b
                           where (b.blocker_id = $1 and b.blocked_id = o.other_id)
                              or (b.blocked_id = $1 and b.blocker_id = o.other_id))"
    ))
    .bind(viewer)
    .bind(link_id)
    .fetch_optional(db)
    .await?;
    let (other, level) = row.ok_or_else(friend_not_found)?;
    Ok(Resolved {
        other,
        level: Level::parse(&level),
    })
}

/// Друг, который открыл спрашивающему свой дневник, и что из этого он показывает.
#[derive(Debug, Clone, FromRow)]
pub struct OpenFriend {
    pub link_id: i64,
    pub other: i64,
    /// Имя у друзей: alias, иначе имя из хаба.
    pub name: String,
    level: String,
    /// Выключатели блоков профиля (`friends.profile_settings`): «смотрит сейчас» и активность.
    pub show_watching: bool,
    pub show_activity: bool,
}

impl OpenFriend {
    pub fn level(&self) -> Level {
        Level::parse(&self.level)
    }

    /// Можно ли показывать активность (лента, время последней отметки): уровень `history` и блок активности не выключен.
    pub fn activity_open(&self) -> bool {
        self.level() >= Level::History && self.show_activity
    }
}

/// Все друзья, открывшие `viewer` хотя бы список, по имени: то же правило, что у [`resolve`], одним запросом на всех.
pub async fn open_friends(db: &PgPool, viewer: i64) -> Result<Vec<OpenFriend>, ApiError> {
    let rows: Vec<OpenFriend> = sqlx::query_as(concat!(
        "select l.id as link_id, o.other_id as other, ",
        person_name!("os.alias", "u.display_name"),
        " as name, ",
        effective_level!("g.level", "os.default_level"),
        " as level, coalesce(ps.show_watching, true) as show_watching, coalesce(ps.show_activity, true) as show_activity
         from friends.links l
         cross join lateral (select case when l.user_a = $1 then l.user_b else l.user_a end as other_id) o
         join hub.users u on u.id = o.other_id and u.status = 'active'
         left join friends.settings os on os.user_id = o.other_id
         left join friends.grants g on g.owner_id = o.other_id and g.friend_id = $1
         left join friends.profile_settings ps on ps.user_id = o.other_id
         where (l.user_a = $1 or l.user_b = $1)
           and not exists (select 1 from friends.blocks b
                           where (b.blocker_id = $1 and b.blocked_id = o.other_id)
                              or (b.blocked_id = $1 and b.blocker_id = o.other_id))
         order by name, l.id limit 200"
    ))
    .bind(viewer)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter(|f| f.level() >= Level::List)
        .collect())
}

/// Связь есть и не заблокирована, без чтения уровня (для отправки тайтла, настроек).
pub async fn require_friend(db: &PgPool, viewer: i64, link_id: i64) -> Result<i64, ApiError> {
    Ok(resolve(db, viewer, link_id).await?.other)
}

/// Заблокированы ли пользователи друг для друга (в любую сторону).
pub async fn is_blocked(db: &PgPool, a: i64, b: i64) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar(
        "select exists (select 1 from friends.blocks where (blocker_id = $1 and blocked_id = $2) or (blocker_id = $2 and blocked_id = $1))",
    )
    .bind(a)
    .bind(b)
    .fetch_one(db)
    .await?)
}
