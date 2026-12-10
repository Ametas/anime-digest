//! Признак «побочная история» у тайтлов франшиз каталога (`catalog.franchise_titles.side_story`): единственное место записи. Пишут экран состава
//! франшизы (когда его открыли) и воркер (добор по всем франшизам); читают дневник и рекомендации.

use sqlx::PgPool;

/// Записывает признаки (`true` — побочная). Меняет только отличающиеся значения; возвращает, сколько тайтлов изменилось.
pub async fn store(db: &PgPool, flags: &[(i64, bool)]) -> Result<u64, sqlx::Error> {
    if flags.is_empty() {
        return Ok(0);
    }
    let (ids, side): (Vec<i64>, Vec<bool>) = flags.iter().copied().unzip();
    Ok(sqlx::query(
        "update catalog.franchise_titles ft set side_story = v.side
         from unnest($1::bigint[], $2::boolean[]) as v(title_id, side)
         where ft.title_id = v.title_id and ft.side_story is distinct from v.side",
    )
    .bind(&ids)
    .bind(&side)
    .execute(db)
    .await?
    .rows_affected())
}
