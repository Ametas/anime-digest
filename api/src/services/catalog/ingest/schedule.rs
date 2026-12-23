use super::*;

pub(super) type EventRow = (i64, String, ScheduleKind, f64, DateTime<Utc>, TimePrecision);

/// Одно событие на ключ таблицы (тайтл, источник, вид, серия). Номер серии в таблице `numeric(7, 2)`: серии 4.001 и 4.004 для неё одна.
/// Из повторов остаётся точное время, а при равной точности более раннее: так итог не зависит от порядка ответа источника.
/// Без этого один пакет с повтором ключа падает целиком (`ON CONFLICT DO UPDATE command cannot affect row a second time`).
pub(super) fn dedup_events(rows: &[EventRow]) -> Vec<EventRow> {
    let mut best: std::collections::HashMap<(i64, &str, &str, i64), &EventRow> =
        std::collections::HashMap::new();
    for row in rows {
        let key = (
            row.0,
            row.1.as_str(),
            row.2.as_str(),
            (row.3 * 100.0).round() as i64,
        );
        let better = |old: &&EventRow| {
            let rank = |r: &EventRow| (r.5 != TimePrecision::Exact, r.4);
            rank(row) < rank(old)
        };
        match best.get(&key) {
            Some(old) if !better(old) => {}
            _ => {
                best.insert(key, row);
            }
        }
    }
    let mut out: Vec<EventRow> = best.into_values().cloned().collect();
    out.sort_by(|a, b| {
        (a.0, &a.1, a.2.as_str(), a.3.to_bits()).cmp(&(b.0, &b.1, b.2.as_str(), b.3.to_bits()))
    });
    out
}

pub(super) async fn upsert_events(tx: &mut PgConnection, rows: &[EventRow]) -> Result<u64> {
    write_events(tx, rows, true).await
}

/// Дозагрузка заполняет только пробелы. Актуальное расписание может уточнять время.
pub(crate) async fn insert_dub_history(
    tx: &mut PgConnection,
    title: i64,
    events: &[ScheduleEvent],
) -> Result<u64> {
    let rows: Vec<_> = events
        .iter()
        .map(|e| {
            (
                title,
                e.provider.clone(),
                e.kind,
                e.episode,
                e.at,
                e.precision,
            )
        })
        .collect();
    write_events(tx, &rows, false).await
}

async fn write_events(
    tx: &mut PgConnection,
    rows: &[EventRow],
    update_existing: bool,
) -> Result<u64> {
    let rows = dedup_events(rows);
    if rows.is_empty() {
        return Ok(0);
    }
    let titles: Vec<i64> = rows.iter().map(|r| r.0).collect();
    let providers: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
    let kinds: Vec<&str> = rows.iter().map(|r| r.2.as_str()).collect();
    let episodes: Vec<f64> = rows.iter().map(|r| r.3).collect();
    let ats: Vec<DateTime<Utc>> = rows.iter().map(|r| r.4).collect();
    let precisions: Vec<&str> = rows.iter().map(|r| r.5.as_str()).collect();
    let changed: Vec<(Option<DateTime<Utc>>, DateTime<Utc>)> = sqlx::query_as(
        "insert into catalog.schedule_events (title_id, provider, kind, episode, at, precision)
         select * from unnest($1::bigint[], $2::text[], $3::text[], $4::float8[], $5::timestamptz[], $6::text[])
         on conflict (title_id, provider, kind, episode) do update
             set at = excluded.at, precision = excluded.precision, fetched_at = now()
         where $7 and (catalog.schedule_events.at, catalog.schedule_events.precision) is distinct from (excluded.at, excluded.precision)
         returning old.at, new.at",
    )
    .bind(&titles)
    .bind(&providers)
    .bind(&kinds)
    .bind(&episodes)
    .bind(&ats)
    .bind(&precisions)
    .bind(update_existing)
    .fetch_all(&mut *tx)
    .await?;
    let times: Vec<_> = changed
        .iter()
        .flat_map(|(was, at)| [*was, Some(*at)])
        .flatten()
        .collect();
    schedule_changed(tx, &times).await?;
    Ok(changed.len() as u64)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn row(title: i64, episode: f64, hours: i64, precision: TimePrecision) -> EventRow {
        let base = DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap();
        (
            title,
            "shikimori".to_string(),
            ScheduleKind::AirJp,
            episode,
            base + chrono::Duration::hours(hours),
            precision,
        )
    }

    #[test]
    fn a_repeated_key_leaves_one_event_regardless_of_order() {
        let a = row(1, 4.0, 5, TimePrecision::Day);
        let b = row(1, 4.0, 9, TimePrecision::Exact);
        let c = row(1, 4.0, 7, TimePrecision::Exact);
        assert_eq!(
            dedup_events(&[a.clone(), b.clone(), c.clone()]),
            vec![c.clone()]
        );
        assert_eq!(
            dedup_events(&[c.clone(), b, a]),
            vec![c],
            "точное время и более раннее из точных"
        );
    }

    #[test]
    fn episodes_equal_after_rounding_to_two_places_are_one_key() {
        let rows = [
            row(1, 4.001, 5, TimePrecision::Exact),
            row(1, 4.004, 6, TimePrecision::Exact),
        ];
        assert_eq!(dedup_events(&rows).len(), 1);
        assert_eq!(
            dedup_events(&[
                row(1, 4.0, 5, TimePrecision::Exact),
                row(1, 4.5, 5, TimePrecision::Exact),
                row(2, 4.0, 5, TimePrecision::Exact)
            ])
            .len(),
            3
        );
    }
}
