use super::*;

pub(super) type EventRow = (i64, String, ScheduleKind, f64, DateTime<Utc>, TimePrecision);

pub(super) async fn upsert_events(tx: &mut PgConnection, rows: &[EventRow]) -> Result<u64> {
    if rows.is_empty() {
        return Ok(0);
    }
    let titles: Vec<i64> = rows.iter().map(|r| r.0).collect();
    let providers: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
    let kinds: Vec<&str> = rows.iter().map(|r| r.2.as_str()).collect();
    let episodes: Vec<f64> = rows.iter().map(|r| r.3).collect();
    let ats: Vec<DateTime<Utc>> = rows.iter().map(|r| r.4).collect();
    let precisions: Vec<&str> = rows.iter().map(|r| r.5.as_str()).collect();
    Ok(sqlx::query(
        "insert into catalog.schedule_events (title_id, provider, kind, episode, at, precision)
         select * from unnest($1::bigint[], $2::text[], $3::text[], $4::float8[], $5::timestamptz[], $6::text[])
         on conflict (title_id, provider, kind, episode) do update
             set at = excluded.at, precision = excluded.precision, fetched_at = now()
         where (catalog.schedule_events.at, catalog.schedule_events.precision) is distinct from (excluded.at, excluded.precision)",
    )
    .bind(&titles)
    .bind(&providers)
    .bind(&kinds)
    .bind(&episodes)
    .bind(&ats)
    .bind(&precisions)
    .execute(tx)
    .await?
    .rows_affected())
}

/// Принимает события выхода серий: события неизвестных, скрытых и взрослых тайтлов отбрасываются, повторный приём ничего не меняет.
/// Возвращает, сколько событий записано или изменено.
pub async fn ingest_events(db: &PgPool, events: &[ScheduleEvent]) -> Result<u64> {
    if events.is_empty() {
        return Ok(0);
    }
    let providers: Vec<&str> = events.iter().map(|e| e.provider.as_str()).collect();
    let ids: Vec<&str> = events.iter().map(|e| e.external_id.as_str()).collect();
    let mapping = sqlx::query(concat!(
        "select e.provider, e.external_id, e.title_id
         from catalog.title_external_ids e
         join catalog.titles t on t.id = e.title_id and not ",
        excluded!("t"),
        "
         where e.media_type = 'anime' and (e.provider, e.external_id) in (select * from unnest($1::text[], $2::text[]))"
    ))
    .bind(&providers)
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let map: std::collections::HashMap<(String, String), i64> = mapping
        .iter()
        .map(|r| {
            (
                (
                    r.get::<String, _>("provider"),
                    r.get::<String, _>("external_id"),
                ),
                r.get::<i64, _>("title_id"),
            )
        })
        .collect();
    let rows: Vec<EventRow> = events
        .iter()
        .filter_map(|e| {
            map.get(&(e.provider.clone(), e.external_id.clone()))
                .map(|t| (*t, e.provider.clone(), e.kind, e.episode, e.at, e.precision))
        })
        .collect();
    let mut tx = db.begin().await?;
    let n = upsert_events(&mut tx, &rows).await?;
    tx.commit().await?;
    Ok(n)
}
