//! Блокировка: связь исчезает, доступ и ожидающие отправки/уведомления гасятся, заблокированного не уведомляют.
//! Блокируют друга (по `link_id`); заблокированный для блокирующего неразличим с посторонним.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{access, emit, sever};
use crate::error::ApiError;

#[derive(Debug, Serialize, ToSchema)]
pub struct BlockItem {
    /// Идентификатор блокировки (для снятия).
    pub id: i64,
    /// Имя заблокированного (его alias, иначе имя из хаба).
    pub name: String,
    pub since: DateTime<Utc>,
}

/// Заблокировать друга. Повтор безопасен: связи уже нет, а блокировка одна.
pub async fn block(db: &PgPool, user_id: i64, link_id: i64) -> Result<(), ApiError> {
    let r = access::resolve(db, user_id, link_id).await?;
    let mut tx = db.begin().await?;
    sqlx::query("insert into friends.blocks (blocker_id, blocked_id) values ($1, $2) on conflict do nothing")
        .bind(user_id)
        .bind(r.other)
        .execute(&mut *tx)
        .await?;
    sever(&mut tx, user_id, r.other).await?;
    emit(&mut tx, "friends.blocked", user_id, serde_json::json!({})).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn list(db: &PgPool, user_id: i64) -> Result<Vec<BlockItem>, ApiError> {
    let rows: Vec<(i64, String, DateTime<Utc>)> = sqlx::query_as(concat!(
        "select b.id, ",
        person_name!("s.alias", "u.display_name"),
        ", b.created_at
         from friends.blocks b join hub.users u on u.id = b.blocked_id left join friends.settings s on s.user_id = b.blocked_id
         where b.blocker_id = $1 order by b.created_at desc, b.id desc limit 200"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, since)| BlockItem { id, name, since })
        .collect())
}

/// Снять блокировку (идемпотентно); дружба не восстанавливается — нужно новое приглашение.
pub async fn unblock(db: &PgPool, user_id: i64, block_id: i64) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let removed = sqlx::query("delete from friends.blocks where id = $1 and blocker_id = $2")
        .bind(block_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if removed > 0 {
        emit(&mut tx, "friends.unblocked", user_id, serde_json::json!({})).await?;
    }
    tx.commit().await?;
    Ok(())
}
