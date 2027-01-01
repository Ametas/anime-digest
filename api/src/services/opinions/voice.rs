//! Кто из маскотов говорит о тайтле: один на все языки. Первый раз выбирает модель (`anime_mascots::opinion::casting`), владелец может поменять.

use anime_mascots::Mascot;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

use super::mascot;
use crate::error::ApiError;

/// Выбранный маскот.
#[derive(Debug, Serialize, ToSchema)]
pub struct OpinionVoice {
    pub mascot: Mascot,
    /// Почему он, словами модели.
    pub reason: Option<String>,
    /// Выбран владельцем, а не моделью.
    pub manual: bool,
}

/// Выбранный маскот. Тексты, написанные до появления выбора, тоже считаются: второй язык тайтла не заговорит другим голосом.
pub(super) async fn of(db: &PgPool, title_id: i64) -> Result<Option<Mascot>, ApiError> {
    let key: Option<String> = sqlx::query_scalar(
        "select coalesce((select mascot from catalog.opinion_voices where title_id = $1),
                         (select mascot from catalog.mascot_opinions where title_id = $1 and status <> 'rejected' order by lang desc limit 1))",
    )
    .bind(title_id)
    .fetch_one(db)
    .await?;
    Ok(key.map(|k| mascot(&k)))
}

/// Запоминает выбор модели. Владелец мог успеть решить сам: тогда остаётся его выбор, он и возвращается.
pub(super) async fn chosen(
    db: &PgPool,
    title_id: i64,
    m: Mascot,
    reason: &str,
) -> Result<Mascot, ApiError> {
    let key: String = sqlx::query_scalar(
        "insert into catalog.opinion_voices as v (title_id, mascot, reason) values ($1, $2, nullif($3, ''))
         on conflict (title_id) do update set updated_at = v.updated_at returning mascot",
    )
    .bind(title_id)
    .bind(m.key())
    .bind(reason)
    .fetch_one(db)
    .await?;
    Ok(mascot(&key))
}

/// Выбор владельца.
pub(super) async fn set(
    conn: &mut PgConnection,
    titles: &[i64],
    m: Mascot,
) -> Result<(), ApiError> {
    sqlx::query(
        "insert into catalog.opinion_voices (title_id, mascot, manual) select distinct x, $2, true from unnest($1::bigint[]) x
         where exists (select 1 from catalog.titles t where t.id = x)
         on conflict (title_id) do update set mascot = excluded.mascot, reason = null, manual = true, updated_at = now()",
    )
    .bind(titles)
    .bind(m.key())
    .execute(conn)
    .await?;
    Ok(())
}
