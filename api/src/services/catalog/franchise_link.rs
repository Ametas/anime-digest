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
    // заблокированные вручную тайтлы ни к чему не привязываются и франшизы не связывают
    let title_ids: Vec<i64> = sqlx::query_scalar(
        "select t from unnest($1::bigint[]) as t
         where not exists (select 1 from catalog.franchise_blocks b where b.title_id = t)",
    )
    .bind(title_ids)
    .fetch_all(&mut *tx)
    .await?;
    if title_ids.is_empty() {
        return Ok(None);
    }
    let title_ids = title_ids.as_slice();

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

/// Результат отсоединения тайтла.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct DetachResult {
    pub title_id: i64,
    /// Франшиза, из которой тайтл вынут; `null`, если он ни в какой не состоял.
    pub franchise_id: Option<i64>,
    /// Тайтл заблокирован для автоматической привязки (всегда `true` после вызова).
    pub blocked: bool,
}

/// Результат роспуска франшизы.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct DissolveResult {
    pub franchise_id: i64,
    /// Сколько тайтлов было во франшизе.
    pub titles: i64,
    /// Сколько франшиз собрано заново из слагов Shikimori (без заблокированных тайтлов).
    pub rebuilt: i64,
}

/// Вынуть тайтл из франшизы и запретить автоматическую привязку (идемпотентно). Опустевшая франшиза удаляется.
pub async fn detach(tx: &mut PgConnection, title_id: i64) -> Result<DetachResult> {
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(LOCK)
        .execute(&mut *tx)
        .await?;
    let franchise_id: Option<i64> = sqlx::query_scalar(
        "delete from catalog.franchise_titles where title_id = $1 returning franchise_id",
    )
    .bind(title_id)
    .fetch_optional(&mut *tx)
    .await?;
    sqlx::query(
        "insert into catalog.franchise_blocks (title_id) values ($1) on conflict do nothing",
    )
    .bind(title_id)
    .execute(&mut *tx)
    .await?;
    if let Some(f) = franchise_id {
        sqlx::query(
            "delete from catalog.franchises f where f.id = $1
             and not exists (select 1 from catalog.franchise_titles t where t.franchise_id = f.id)",
        )
        .bind(f)
        .execute(&mut *tx)
        .await?;
    }
    Ok(DetachResult {
        title_id,
        franchise_id,
        blocked: true,
    })
}

/// Снять блокировку: тайтл снова привязывается к франшизе по слагу Shikimori из сохранённой записи (если она есть). Идемпотентно.
pub async fn allow(tx: &mut PgConnection, title_id: i64) -> Result<()> {
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(LOCK)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.franchise_blocks where title_id = $1")
        .bind(title_id)
        .execute(&mut *tx)
        .await?;
    rebuild_from_records(tx, &[title_id]).await?;
    Ok(())
}

/// Пересобрать франшизы указанных тайтлов по слагам Shikimori из их сохранённых записей (заблокированные пропускаются). Возвращает число затронутых франшиз.
pub async fn rebuild_from_records(tx: &mut PgConnection, title_ids: &[i64]) -> Result<i64> {
    let groups: Vec<(String, Vec<i64>)> = sqlx::query_as(
        "select payload ->> 'franchise', array_agg(distinct title_id)
         from catalog.source_records
         where provider = 'shikimori' and media_type = 'anime' and title_id = any($1)
           and coalesce(payload ->> 'franchise', '') <> ''
         group by 1",
    )
    .bind(title_ids)
    .fetch_all(&mut *tx)
    .await?;
    let mut touched = 0;
    for (key, ids) in groups {
        if link(&mut *tx, "shikimori", &key, &ids).await?.is_some() {
            touched += 1;
        }
    }
    Ok(touched)
}

/// Распустить франшизу: удалить её и ключи, затем пересобрать франшизы её тайтлов по слагам Shikimori. Ошибочно склеенные группы расходятся, если
/// склейку делал общий тайтл, которого теперь нет в автоматике (см. [`detach`]). `None`, если франшизы нет.
pub async fn dissolve(tx: &mut PgConnection, franchise_id: i64) -> Result<Option<DissolveResult>> {
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(LOCK)
        .execute(&mut *tx)
        .await?;
    let ids: Vec<i64> =
        sqlx::query_scalar("select title_id from catalog.franchise_titles where franchise_id = $1")
            .bind(franchise_id)
            .fetch_all(&mut *tx)
            .await?;
    let existed = sqlx::query("delete from catalog.franchises where id = $1")
        .bind(franchise_id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        > 0;
    if !existed {
        return Ok(None);
    }
    let rebuilt = rebuild_from_records(tx, &ids).await?;
    Ok(Some(DissolveResult {
        franchise_id,
        titles: ids.len() as i64,
        rebuilt,
    }))
}
