//! Самолечение имён друзей. Имя человека у друзей — его alias, иначе имя из Telegram (`hub.users.display_name`), иначе «Без имени».
//! Имя из Telegram приходит от самого человека при его обращении к боту; пока он не писал после появления поля, у него «Без имени».
//! Бот может спросить Telegram о друзьях без имени (`getChat`) и прислать результат: API отдаёт только Telegram-идентификаторы друзей
//! без имени (только клиенту с сервисным токеном, на экраны они не попадают) и принимает имена только для друзей спрашивающего и
//! только вместо пустых: уже известное имя не перезаписывается.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::error::ApiError;

/// Сколько друзей без имени отдаём за раз: бот спрашивает Telegram по одному, пачка небольшая.
const BATCH: i64 = 10;

#[derive(Debug, Serialize, ToSchema)]
pub struct UnnamedFriend {
    /// Telegram-идентификатор друга, чтобы бот спросил его имя у Telegram. Пользователю не показывается.
    pub telegram_id: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UnnamedFriends {
    pub items: Vec<UnnamedFriend>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TelegramName {
    pub telegram_id: i64,
    /// Имя и фамилия из Telegram.
    pub name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutNames {
    pub items: Vec<TelegramName>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NamesSaved {
    /// Сколько имён записано (чужие, известные и пустые пропускаются).
    pub saved: i64,
}

/// Друзья без alias и без имени из Telegram (не заблокированные, активные).
pub async fn unnamed(db: &PgPool, user_id: i64) -> Result<UnnamedFriends, ApiError> {
    let ids: Vec<String> = sqlx::query_scalar(
        "select i.external_id
         from friends.links l
         cross join lateral (select case when l.user_a = $1 then l.user_b else l.user_a end as other_id) o
         join hub.users u on u.id = o.other_id and u.status = 'active'
         join hub.identities i on i.user_id = u.id and i.provider = 'telegram'
         left join friends.settings s on s.user_id = u.id
         where (l.user_a = $1 or l.user_b = $1)
           and nullif(u.display_name, '') is null and nullif(s.alias, '') is null
         order by l.id
         limit $2",
    )
    .bind(user_id)
    .bind(BATCH)
    .fetch_all(db)
    .await?;
    Ok(UnnamedFriends {
        items: ids
            .iter()
            .filter_map(|id| id.parse().ok())
            .map(|telegram_id| UnnamedFriend { telegram_id })
            .collect(),
    })
}

/// Записать имена из Telegram: только друзьям `user_id` и только там, где имени ещё нет.
pub async fn fill(db: &PgPool, user_id: i64, req: PutNames) -> Result<NamesSaved, ApiError> {
    let mut saved = 0;
    for item in req.items.into_iter().take(BATCH as usize) {
        let name: String = item
            .name
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .chars()
            .take(64)
            .collect();
        if name.is_empty() {
            continue;
        }
        saved += sqlx::query(
            "update hub.users u set display_name = $3
             where u.id = (select user_id from hub.identities where provider = 'telegram' and external_id = $2)
               and nullif(u.display_name, '') is null
               and exists (select 1 from friends.links l where l.user_a = least($1, u.id) and l.user_b = greatest($1, u.id))",
        )
        .bind(user_id)
        .bind(item.telegram_id.to_string())
        .bind(name)
        .execute(db)
        .await?
        .rows_affected() as i64;
    }
    Ok(NamesSaved { saved })
}
