use super::*;
use sqlx::PgConnection;

/// Строка пачки, которой предстоит новая запись: что и в каком тайтле добавить.
type Candidate<'a> = (&'a Item, i64, &'a TitleFacts);

/// Применяет пачку одной транзакцией. `false` — задача уже не наша (перехвачена или остановлена), ничего не сделано.
pub(super) async fn apply_batch(
    db: &PgPool,
    cfg: &ImportConfig,
    job: &Claimed,
    space: &str,
    items: &[Item],
    resolved: HashMap<String, Resolution>,
) -> Result<bool> {
    let mut tx = db.begin().await?;
    let running: Option<String> =
        sqlx::query_scalar("select status from diary.import_jobs where id = $1 for update")
            .bind(job.id)
            .fetch_optional(&mut *tx)
            .await?;
    if running.as_deref() != Some("running") {
        return Ok(false);
    }
    let items = still_pending(&mut tx, job, items).await?;
    let (mut states, candidates) = classify_items(&mut tx, job, &items, &resolved).await?;

    // Лимит записей: берём сколько позволяет тариф; остаток — over_limit, и импорт на этом останавливается.
    let granted = if candidates.is_empty() {
        0
    } else {
        entitlements::consume_up_to_conn(
            &mut tx,
            job.user_id,
            entries_feature(job.media),
            candidates.len() as i64,
        )
        .await
        .map_err(|e| anyhow::anyhow!("limit: {e}"))? as usize
    };
    let conflicts = add_entries(&mut tx, job, &candidates, granted, &mut states).await?;
    if conflicts > 0 {
        entitlements::release_conn(&mut tx, job.user_id, entries_feature(job.media), conflicts)
            .await
            .map_err(|e| anyhow::anyhow!("limit: {e}"))?;
    }
    if granted < candidates.len() {
        states.extend(over_limit(&mut tx, job, space, &states).await?);
    }
    record_progress(&mut tx, cfg, job, &states).await?;
    tx.commit().await?;
    Ok(true)
}

/// Только строки, которые всё ещё ждут: другой воркер мог уже применить часть пачки.
async fn still_pending<'a>(
    tx: &mut PgConnection,
    job: &Claimed,
    items: &'a [Item],
) -> Result<Vec<&'a Item>> {
    let ids: Vec<String> = items.iter().map(|i| i.external_id.clone()).collect();
    let pending: HashSet<String> = sqlx::query_scalar(
        "select external_id from diary.import_items
         where job_id = $1 and state = 'pending' and external_id = any($2) for update",
    )
    .bind(job.id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    Ok(items
        .iter()
        .filter(|i| pending.contains(&i.external_id))
        .collect())
}

/// Разбор строк: сразу решённые (`exists`, `adult`, `not_found`) и кандидаты на новую запись.
async fn classify_items<'a>(
    tx: &mut PgConnection,
    job: &Claimed,
    items: &[&'a Item],
    resolved: &'a HashMap<String, Resolution>,
) -> Result<(Vec<(String, &'static str)>, Vec<Candidate<'a>>)> {
    let title_ids: Vec<i64> = items
        .iter()
        .filter_map(|i| match resolved.get(&i.external_id) {
            Some(Resolution::Title { title_id, .. }) => Some(*title_id),
            _ => None,
        })
        .collect();
    let existing: HashSet<i64> = sqlx::query_scalar(
        "select title_id from diary.entries where user_id = $1 and title_id = any($2)",
    )
    .bind(job.user_id)
    .bind(&title_ids)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();

    let mut states: Vec<(String, &'static str)> = Vec::with_capacity(items.len());
    let mut candidates: Vec<Candidate> = Vec::new();
    for item in items {
        match resolved.get(&item.external_id) {
            Some(Resolution::Title { title_id, .. }) if existing.contains(title_id) => {
                states.push((item.external_id.clone(), "exists"))
            }
            Some(Resolution::Title { title_id, facts }) => {
                candidates.push((item, *title_id, facts))
            }
            Some(Resolution::Adult) => states.push((item.external_id.clone(), "adult")),
            _ => states.push((item.external_id.clone(), "not_found")),
        }
    }
    Ok((states, candidates))
}

/// Добавляет записи первым `granted` кандидатам (остальные — `over_limit`), пишет журнал и события. Возвращает число конфликтов:
/// кто-то добавил этот тайтл вручную между проверкой и вставкой, их место в лимите возвращается.
async fn add_entries(
    tx: &mut PgConnection,
    job: &Claimed,
    candidates: &[Candidate<'_>],
    granted: usize,
    states: &mut Vec<(String, &'static str)>,
) -> Result<i64> {
    let now = chrono::Utc::now();
    let mut conflicts = 0;
    for (i, (item, title_id, facts)) in candidates.iter().enumerate() {
        if i >= granted {
            states.push((item.external_id.clone(), "over_limit"));
            continue;
        }
        let s = entry_state(item, facts, now);
        let entry_id: Option<i64> = sqlx::query_scalar(
            "insert into diary.entries (user_id, title_id, status, progress, rating, note, started_at, finished_at, progress_volumes)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             on conflict (user_id, title_id) do nothing returning id",
        )
        .bind(job.user_id)
        .bind(title_id)
        .bind(s.status)
        .bind(s.progress)
        .bind(s.rating)
        .bind(&s.note)
        .bind(s.started_at)
        .bind(s.finished_at)
        .bind(s.volumes)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(entry_id) = entry_id else {
            conflicts += 1;
            states.push((item.external_id.clone(), "exists"));
            continue;
        };
        sqlx::query("insert into diary.events (user_id, title_id, kind, payload) values ($1, $2, 'added', $3)")
            .bind(job.user_id)
            .bind(title_id)
            .bind(json!({"status": s.status, "progress": s.progress, "rating": s.rating, "imported": true}))
            .execute(&mut *tx)
            .await?;
        events::emit(
            &mut *tx,
            topic::DIARY_ENTRY_ADDED,
            Some(job.user_id),
            json!({"entry_id": entry_id, "title_id": title_id, "status": s.status, "progress": s.progress,
                   "rating": s.rating, "source": "import"}),
        )
        .await?;
        states.push((item.external_id.clone(), "added"));
    }
    Ok(conflicts)
}

/// Место кончилось: что с остальными строками задачи. Уже есть в дневнике — так и говорим, прочее «не поместилось» (каталог для них не спрашиваем).
async fn over_limit(
    tx: &mut PgConnection,
    job: &Claimed,
    space: &str,
    decided: &[(String, &'static str)],
) -> Result<Vec<(String, &'static str)>> {
    let decided: Vec<&str> = decided.iter().map(|(id, _)| id.as_str()).collect();
    let rest: Vec<(String, bool)> = sqlx::query_as(
        "select i.external_id,
                exists (select 1 from catalog.title_external_ids x
                        join diary.entries e on e.title_id = x.title_id and e.user_id = $2
                        where x.provider = $3 and x.media_type = $4 and x.external_id = i.external_id)
         from diary.import_items i
         where i.job_id = $1 and i.state = 'pending' and i.external_id <> all($5) for update of i",
    )
    .bind(job.id)
    .bind(job.user_id)
    .bind(space)
    .bind(job.media.as_str())
    .bind(&decided)
    .fetch_all(tx)
    .await?;
    Ok(rest
        .into_iter()
        .map(|(id, mine)| (id, if mine { "exists" } else { "over_limit" }))
        .collect())
}

/// Состояния строк и счётчики задачи: считаем только реально перешедшие из pending (идемпотентность).
async fn record_progress(
    tx: &mut PgConnection,
    cfg: &ImportConfig,
    job: &Claimed,
    states: &[(String, &'static str)],
) -> Result<()> {
    let (row_ids, row_states): (Vec<String>, Vec<&str>) = states.iter().cloned().unzip();
    let moved: Vec<String> = sqlx::query_scalar(
        "update diary.import_items i set state = d.state
         from unnest($2::text[], $3::text[]) as d(id, state)
         where i.job_id = $1 and i.external_id = d.id and i.state = 'pending' returning i.state",
    )
    .bind(job.id)
    .bind(&row_ids)
    .bind(&row_states)
    .fetch_all(&mut *tx)
    .await?;
    let n = |s: &str| moved.iter().filter(|m| m.as_str() == s).count() as i32;
    sqlx::query(
        "update diary.import_jobs set processed = processed + $2, added = added + $3, skipped = skipped + $4,
                skipped_adult = skipped_adult + $5, not_found = not_found + $6, over_limit = over_limit + $7,
                attempts = 0, locked_until = now() + make_interval(secs => $8::float8)
         where id = $1",
    )
    .bind(job.id)
    .bind(moved.len() as i32)
    .bind(n("added"))
    .bind(n("exists"))
    .bind(n("adult"))
    .bind(n("not_found"))
    .bind(n("over_limit"))
    .bind(cfg.lease_secs)
    .execute(&mut *tx)
    .await?;
    Ok(())
}
