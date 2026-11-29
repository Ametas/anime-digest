//! Франшиза как сущность каталога: привязка тайтлов и слияние франшиз.
//!
//! Источник говорит «эти тайтлы — одна франшиза» (слаг Shikimori у тайтла, состав у AniLiberty и Annict). Здесь это превращается в запись каталога:
//! тайтлы по ключу `(источник, ключ)` попадают в одну франшизу; если они уже состоят в разных франшизах или ключ уже привязан к другой — франшизы
//! сливаются в ту, что создана раньше (меньший id). Так «старый» тайтл, сохранённый отдельно, подтягивается в франшизу автоматически, а франшизы
//! разных источников склеиваются по общим тайтлам. Тайтл состоит не более чем в одной франшизе. Правила живут здесь, а не в триггерах БД.

use anyhow::Result;
use sqlx::PgConnection;

/// Один процесс слияния за раз: франшизы связываются редко и коротко, а общая блокировка исключает взаимные ожидания при слиянии нескольких.
const LOCK: &str = "catalog.franchises";

/// Привязывает тайтлы к франшизе с ключом `(provider, key)`, создавая или сливая франшизы. Возвращает id итоговой франшизы.
/// Вызывать внутри транзакции: блокировка действует до её конца. Пустой список или пустой ключ — ничего не делает (`None`).
pub async fn link(
    tx: &mut PgConnection,
    provider: &str,
    key: &str,
    title_ids: &[i64],
) -> Result<Option<i64>> {
    let key = key.trim();
    if key.is_empty() || key.len() > 200 || title_ids.is_empty() {
        return Ok(None);
    }
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(LOCK)
        .execute(&mut *tx)
        .await?;

    // франшизы, которые уже затронуты: по ключу и по тайтлам
    let mut found: Vec<i64> = sqlx::query_scalar(
        "select franchise_id from catalog.franchise_keys where provider = $1 and key = $2
         union
         select franchise_id from catalog.franchise_titles where title_id = any($3)
         order by 1",
    )
    .bind(provider)
    .bind(key)
    .bind(title_ids)
    .fetch_all(&mut *tx)
    .await?;
    found.sort_unstable();

    let target = match found.first() {
        Some(t) => *t,
        None => {
            sqlx::query_scalar("insert into catalog.franchises default values returning id")
                .fetch_one(&mut *tx)
                .await?
        }
    };
    // слияние: всё из остальных переезжает в целевую, пустые франшизы удаляются
    for other in found.iter().skip(1) {
        sqlx::query(
            "update catalog.franchise_titles set franchise_id = $1 where franchise_id = $2",
        )
        .bind(target)
        .bind(other)
        .execute(&mut *tx)
        .await?;
        sqlx::query("update catalog.franchise_keys set franchise_id = $1 where franchise_id = $2")
            .bind(target)
            .bind(other)
            .execute(&mut *tx)
            .await?;
        sqlx::query("delete from catalog.franchises where id = $1")
            .bind(other)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "insert into catalog.franchise_keys (provider, key, franchise_id) values ($1, $2, $3)
         on conflict (provider, key) do update set franchise_id = excluded.franchise_id",
    )
    .bind(provider)
    .bind(key)
    .bind(target)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into catalog.franchise_titles (title_id, franchise_id)
         select t, $1 from unnest($2::bigint[]) as t
         on conflict (title_id) do nothing",
    )
    .bind(target)
    .bind(title_ids)
    .execute(&mut *tx)
    .await?;
    Ok(Some(target))
}
