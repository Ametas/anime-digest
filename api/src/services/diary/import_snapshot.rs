//! Снимок списка импорта: записи списка (из внешнего сервиса или файла) приводятся к нашим правилам и пишутся в `diary.import_items`
//! вместе со счётчиками задачи. Одно место для обоих путей: воркер вызывает его после скачивания списка, API — после разбора файла.

use sqlx::PgConnection;
use std::collections::HashSet;
use uuid::Uuid;

use super::{Status, rules};
use crate::services::providers::{ListEntry, ListStatus};

/// Статус списка → статус записи дневника.
pub fn status_of(s: ListStatus) -> Status {
    match s {
        ListStatus::Planned => Status::Planned,
        ListStatus::Watching => Status::Watching,
        ListStatus::Completed => Status::Completed,
        ListStatus::OnHold => Status::OnHold,
        ListStatus::Dropped => Status::Dropped,
    }
}

/// Пишет записи списка в снимок задачи и ставит `list_loaded`; дубли по id отбрасываются. `space` — пространство id списка
/// (`Provider::list_id_space`): для Shikimori id ещё и числовой ключ `shikimori_id`. Вызывать внутри транзакции задачи.
pub async fn write(
    conn: &mut PgConnection,
    job_id: Uuid,
    space: &str,
    entries: &[ListEntry],
) -> sqlx::Result<()> {
    let mut seen: HashSet<&str> = HashSet::new();
    let (mut ids, mut statuses, mut progress, mut ratings, mut notes, mut states) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    let mut volumes: Vec<i32> = vec![];
    for entry in entries {
        let ListEntry {
            external_id,
            status,
            progress: done,
            volumes: read,
            rating,
            note,
            adult,
        } = entry;
        if !seen.insert(external_id.as_str()) {
            continue;
        }
        ids.push(external_id.clone());
        statuses.push(status_of(*status).as_str().to_string());
        progress.push((*done).max(0));
        volumes.push((*read).max(0));
        ratings.push(*rating);
        notes.push(
            note.as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(|t| t.chars().take(rules::MAX_NOTE_CHARS).collect::<String>()),
        );
        // Источник сам знает, что это 18+ (или не знает: тогда решит итоговый тайтл каталога при разборе пачки).
        states.push(if *adult == Some(true) {
            "adult"
        } else {
            "pending"
        });
    }
    sqlx::query(
        "insert into diary.import_items (job_id, shikimori_id, external_id, status, progress, rating, note, state, progress_volumes)
         select $1, case when u.id ~ '^[0-9]+$' and length(u.id) < 18 and $8 = 'shikimori' then u.id::bigint end, u.id,
                u.status, u.progress, u.rating, u.note, u.state, u.volumes
         from unnest($2::text[], $3::text[], $4::int[], $5::smallint[], $6::text[], $7::text[], $9::int[])
              as u(id, status, progress, rating, note, state, volumes)
         on conflict do nothing",
    )
    .bind(job_id)
    .bind(&ids)
    .bind(&statuses)
    .bind(&progress)
    .bind(&ratings)
    .bind(&notes)
    .bind(&states)
    .bind(space)
    .bind(&volumes)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "update diary.import_jobs j set list_loaded = true,
                total = s.total, processed = s.processed, skipped_adult = s.adult, not_found = s.nf
         from (select count(*)::int as total,
                      count(*) filter (where state <> 'pending')::int as processed,
                      count(*) filter (where state = 'adult')::int as adult,
                      count(*) filter (where state = 'not_found')::int as nf
               from diary.import_items where job_id = $1) s
         where j.id = $1",
    )
    .bind(job_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
