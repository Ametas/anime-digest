//! Импорт списка пользователя из Shikimori (воркер).
//!
//! Поток: воркер «арендует» задачу (`locked_until`), скачивает публичный список целиком в снимок `diary.import_items`
//! (статусы Shikimori отображаются в наши, 18+ отмечаются сразу), затем обрабатывает снимок пачками:
//! недостающие тайтлы подгружает через лимитер, а записи, счётчики задачи и состояния строк меняет **одной транзакцией**.
//! Поэтому падение воркера в любой точке не создаёт дублей и не теряет прогресс: необработанные строки остаются `pending`,
//! после окончания аренды задачу подхватывает любой воркер.
//!
//! Правила: существующие записи не перезаписываются (`exists`); 18+ пропускаются (`adult`); тайтлы, которых нет в каталоге и
//! на Shikimori, — `not_found`; упёрлись в лимит записей тарифа — импорт останавливается на лимите, остаток — `over_limit`.
//! События: `diary.entry_added` на каждую запись (источник `import`); события завершения не шлются: импорт переносит
//! историю, а не отмечает просмотр.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use anyhow::Result;
use serde_json::json;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::services::{
    catalog::{sync, visibility::TitleFacts},
    diary::{
        MAX_ENTRIES_FEATURE, Status,
        imports::map_status,
        rules::{self, EntryState, Patch},
    },
    entitlements, events,
    events::topic,
    shikimori::{Class, ShikiError, Shikimori, graphql::AnimeQuery},
};

/// Воркер готов ждать слот лимитера долго.
const WAIT: Duration = Duration::from_secs(120);
const RATES_PAGE: u32 = 5000;
const MAX_RATES_PAGES: u32 = 20;

#[derive(Debug, Clone)]
pub struct ImportConfig {
    /// Сколько тайтлов обрабатывается за одну транзакцию.
    pub batch: usize,
    /// На сколько секунд воркер арендует задачу; упавший воркер перестаёт её продлевать.
    pub lease_secs: f64,
    /// Через сколько секунд повторить после сбоя сети.
    pub retry_delay_secs: f64,
    /// После стольких сбоев подряд задача считается проваленной (`shikimori_unavailable`).
    pub max_failures: i32,
}

impl Default for ImportConfig {
    fn default() -> Self {
        Self {
            batch: 50,
            lease_secs: 180.0,
            retry_delay_secs: 20.0,
            max_failures: 20,
        }
    }
}

#[derive(FromRow)]
struct Claimed {
    id: Uuid,
    user_id: i64,
    external_username: String,
    list_loaded: bool,
}

enum Outcome {
    /// Задача завершена успешно.
    Finished,
    /// Задача провалена с кодом ошибки.
    Failed(&'static str),
    /// Сеть недоступна: пробуем позже.
    Transient(String),
}

#[derive(FromRow, Clone)]
struct Item {
    shikimori_id: i64,
    status: String,
    progress: i32,
    rating: Option<i16>,
    note: Option<String>,
}

#[derive(Clone)]
enum Resolution {
    Title { title_id: i64, facts: TitleFacts },
    Adult,
    NotFound,
}

/// Берёт одну задачу и ведёт её до конца (или до сбоя). Возвращает число обработанных тайтлов.
pub async fn run_pending(db: &PgPool, shiki: &Shikimori, cfg: &ImportConfig) -> Result<usize> {
    let claimed: Option<Claimed> = sqlx::query_as(
        "update diary.import_jobs set status = 'running', locked_until = now() + make_interval(secs => $1::float8)
         where id = (select id from diary.import_jobs
                     where status in ('queued', 'running') and (locked_until is null or locked_until < now())
                     order by created_at limit 1 for update skip locked)
         returning id, user_id, external_username, list_loaded",
    )
    .bind(cfg.lease_secs)
    .fetch_optional(db)
    .await?;
    let Some(job) = claimed else {
        return Ok(0);
    };
    let (outcome, done) = process(db, shiki, cfg, &job).await?;
    match outcome {
        Outcome::Finished => {
            sqlx::query(
                "update diary.import_jobs set status = 'done', finished_at = now(), locked_until = null
                 where id = $1 and status = 'running'",
            )
            .bind(job.id)
            .execute(db)
            .await?;
        }
        Outcome::Failed(code) => fail(db, job.id, code).await?,
        Outcome::Transient(reason) => {
            let attempts: i32 = sqlx::query_scalar(
                "update diary.import_jobs set attempts = attempts + 1,
                        locked_until = now() + make_interval(secs => $2::float8)
                 where id = $1 and status = 'running' returning attempts",
            )
            .bind(job.id)
            .bind(cfg.retry_delay_secs)
            .fetch_optional(db)
            .await?
            .unwrap_or(0);
            tracing::warn!(job = %job.id, attempts, reason, "import paused: shikimori unavailable");
            if attempts >= cfg.max_failures {
                fail(db, job.id, "shikimori_unavailable").await?;
            }
        }
    }
    Ok(done)
}

async fn fail(db: &PgPool, id: Uuid, code: &str) -> Result<()> {
    sqlx::query(
        "update diary.import_jobs set status = 'failed', error = $2, finished_at = now(), locked_until = null
         where id = $1 and status = 'running'",
    )
    .bind(id)
    .bind(code)
    .execute(db)
    .await?;
    tracing::info!(job = %id, code, "import failed");
    Ok(())
}

async fn touch_lease(db: &PgPool, id: Uuid, cfg: &ImportConfig) -> Result<()> {
    sqlx::query(
        "update diary.import_jobs set locked_until = now() + make_interval(secs => $2::float8)
         where id = $1 and status = 'running'",
    )
    .bind(id)
    .bind(cfg.lease_secs)
    .execute(db)
    .await?;
    Ok(())
}

async fn process(
    db: &PgPool,
    shiki: &Shikimori,
    cfg: &ImportConfig,
    job: &Claimed,
) -> Result<(Outcome, usize)> {
    if !job.list_loaded {
        match load_list(db, shiki, job).await? {
            None => {}
            Some(stop) => return Ok((stop, 0)),
        }
    }
    let mut done = 0;
    loop {
        touch_lease(db, job.id, cfg).await?;
        let items: Vec<Item> = sqlx::query_as(
            "select shikimori_id, status, progress, rating, note from diary.import_items
             where job_id = $1 and state = 'pending' order by shikimori_id limit $2",
        )
        .bind(job.id)
        .bind(cfg.batch as i64)
        .fetch_all(db)
        .await?;
        if items.is_empty() {
            return Ok((Outcome::Finished, done));
        }
        let resolved = match resolve(db, shiki, cfg, job, &items).await? {
            Ok(r) => r,
            Err(stop) => return Ok((stop, done)),
        };
        if !apply_batch(db, cfg, job, &items, resolved).await? {
            // задачу перехватил другой воркер или она остановлена: не мешаем
            return Ok((Outcome::Transient("job taken over".into()), done));
        }
        done += items.len();
    }
}

fn stop_for(err: ShikiError) -> Outcome {
    match err {
        ShikiError::NotFound => Outcome::Failed("profile_not_found"),
        ShikiError::Forbidden => Outcome::Failed("profile_private"),
        other => Outcome::Transient(other.to_string()),
    }
}

/// Скачивает весь публичный список в снимок. `None` — готово, `Some` — задачу надо остановить.
async fn load_list(db: &PgPool, shiki: &Shikimori, job: &Claimed) -> Result<Option<Outcome>> {
    let user = match shiki
        .user_by_nickname(Class::Worker, WAIT, &job.external_username)
        .await
    {
        Ok(u) => u,
        Err(e) => return Ok(Some(stop_for(e))),
    };
    let all = match fetch_rates(shiki, user.id, None).await {
        Ok(v) => v,
        Err(e) => return Ok(Some(stop_for(e))),
    };
    // Второй проход с censored=true: чего в нём нет, то Shikimori считает 18+ (так 18+ считается без запроса деталей).
    let safe: HashSet<i64> = match fetch_rates(shiki, user.id, Some(true)).await {
        Ok(v) => v
            .iter()
            .filter_map(|r| r.anime.as_ref().map(|a| a.id))
            .collect(),
        Err(e) => return Ok(Some(stop_for(e))),
    };
    if all.is_empty() {
        return Ok(Some(Outcome::Failed("empty_list")));
    }

    let mut seen = HashSet::new();
    let (mut ids, mut statuses, mut progress, mut ratings, mut notes, mut states) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    for rate in &all {
        let Some(anime) = &rate.anime else { continue };
        if !seen.insert(anime.id) {
            continue;
        }
        let mapped = map_status(&rate.status);
        ids.push(anime.id);
        statuses.push(mapped.unwrap_or(Status::Planned).as_str().to_string());
        progress.push(rate.episodes.clamp(0, i32::MAX as i64) as i32);
        ratings.push((1..=10).contains(&rate.score).then_some(rate.score as i16));
        notes.push(
            rate.text
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(|t| t.chars().take(rules::MAX_NOTE_CHARS).collect::<String>()),
        );
        states.push(if mapped.is_none() {
            "not_found"
        } else if !safe.contains(&anime.id) {
            "adult"
        } else {
            "pending"
        });
    }

    let mut tx = db.begin().await?;
    sqlx::query(
        "insert into diary.import_items (job_id, shikimori_id, external_id, status, progress, rating, note, state)
         select $1, u.id, u.id::text, u.status, u.progress, u.rating, u.note, u.state
         from unnest($2::bigint[], $3::text[], $4::int[], $5::smallint[], $6::text[], $7::text[])
              as u(id, status, progress, rating, note, state)
         on conflict do nothing",
    )
    .bind(job.id)
    .bind(&ids)
    .bind(&statuses)
    .bind(&progress)
    .bind(&ratings)
    .bind(&notes)
    .bind(&states)
    .execute(&mut *tx)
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
    .bind(job.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(None)
}

async fn fetch_rates(
    shiki: &Shikimori,
    user_id: i64,
    censored: Option<bool>,
) -> Result<Vec<crate::services::shikimori::Rate>, ShikiError> {
    let mut all = Vec::new();
    for page in 1..=MAX_RATES_PAGES {
        let rows = shiki
            .user_anime_rates(Class::Worker, WAIT, user_id, page, RATES_PAGE, censored)
            .await?;
        let n = rows.len();
        all.extend(rows);
        if n < RATES_PAGE as usize {
            break;
        }
    }
    Ok(all)
}

#[derive(FromRow)]
struct CatalogRow {
    id: i64,
    shikimori_id: i64,
    episodes_total: Option<i32>,
    episodes_aired: i32,
    release_status: String,
    is_adult: bool,
    is_hidden: bool,
    verified: bool,
}

async fn catalog_rows(db: &PgPool, ids: &[i64]) -> Result<HashMap<i64, CatalogRow>> {
    let rows: Vec<CatalogRow> = sqlx::query_as(
        "select id, shikimori_id, episodes_total, episodes_aired, release_status, is_adult, is_hidden,
                synced_at is not null as verified
         from catalog.titles where media_type = 'anime' and shikimori_id = any($1)",
    )
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.shikimori_id, r)).collect())
}

fn classify(row: &CatalogRow) -> Resolution {
    if row.is_adult {
        Resolution::Adult
    } else if row.is_hidden {
        Resolution::NotFound
    } else {
        Resolution::Title {
            title_id: row.id,
            facts: TitleFacts {
                id: row.id,
                episodes_total: row.episodes_total,
                episodes_aired: row.episodes_aired,
                release_status: row.release_status.clone(),
            },
        }
    }
}

/// Сопоставляет пачку с каталогом; недостающие и непроверенные тайтлы подгружает ОДНИМ запросом GraphQL по `ids` (до 50),
/// через лимитер. Тайтл, которого Shikimori не вернул, — `not_found`. Ошибка сети — `Err(Outcome::Transient)`: ничего
/// не применяется, строки остаются `pending`.
async fn resolve(
    db: &PgPool,
    shiki: &Shikimori,
    cfg: &ImportConfig,
    job: &Claimed,
    items: &[Item],
) -> Result<Result<HashMap<i64, Resolution>, Outcome>> {
    let ids: Vec<i64> = items.iter().map(|i| i.shikimori_id).collect();
    let mut known = catalog_rows(db, &ids).await?;
    let unknown: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| !known.get(id).is_some_and(|r| r.verified))
        .collect();
    if !unknown.is_empty() {
        touch_lease(db, job.id, cfg).await?;
        let list = match shiki
            .animes(
                Class::Worker,
                WAIT,
                &AnimeQuery {
                    ids: unknown,
                    page: 1,
                    limit: 50,
                    // 18+ нужен тоже: тайтл сохраняется с is_adult и считается в отчёте как 18+
                    censored: Some(false),
                    ..AnimeQuery::default()
                },
            )
            .await
        {
            Ok(list) => list,
            Err(err) => return Ok(Err(Outcome::Transient(err.to_string()))),
        };
        let (base, hide) = (shiki.config().base_url.clone(), shiki.config().hide_r_plus);
        for anime in &list {
            match sync::map_detail(anime, &base, hide) {
                Ok(row) => {
                    sync::save_detail(db, &row).await?;
                }
                Err(err) => {
                    tracing::warn!(shikimori_id = anime.id, error = %err, "cannot map title, counting as not found");
                }
            }
        }
        known = catalog_rows(db, &ids).await?;
    }
    Ok(Ok(items
        .iter()
        .map(|item| {
            let resolution = match known.get(&item.shikimori_id) {
                Some(row) if row.verified => classify(row),
                _ => Resolution::NotFound,
            };
            (item.shikimori_id, resolution)
        })
        .collect()))
}

/// Состояние новой записи из строки импорта: данные Shikimori приводятся к правилам записи (потолок прогресса,
/// оценка не у `planned`), чтобы никакая строка не обрушила пачку.
fn entry_state(item: &Item, facts: &TitleFacts, now: chrono::DateTime<chrono::Utc>) -> EntryState {
    let status = Status::parse(&item.status).unwrap_or(Status::Planned);
    let mut progress = item.progress.max(0);
    if let Some(max) = facts.ceiling() {
        progress = progress.min(max);
    }
    let patch = Patch {
        status: Some(status),
        progress: Some(if status == Status::Planned {
            0
        } else {
            progress
        }),
        rating: (status != Status::Planned).then_some(item.rating),
        note: item.note.clone().map(Some),
    };
    match rules::apply(&EntryState::blank(), &patch, facts, now) {
        Ok(out) => out.state,
        Err(_) => EntryState::blank(),
    }
}

/// Применяет пачку одной транзакцией. `false` — задача уже не наша (перехвачена или остановлена), ничего не сделано.
async fn apply_batch(
    db: &PgPool,
    cfg: &ImportConfig,
    job: &Claimed,
    items: &[Item],
    resolved: HashMap<i64, Resolution>,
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
    // Только строки, которые всё ещё ждут: другой воркер мог уже применить часть пачки.
    let ids: Vec<i64> = items.iter().map(|i| i.shikimori_id).collect();
    let pending: HashSet<i64> = sqlx::query_scalar(
        "select shikimori_id from diary.import_items
         where job_id = $1 and state = 'pending' and shikimori_id = any($2) for update",
    )
    .bind(job.id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let items: Vec<&Item> = items
        .iter()
        .filter(|i| pending.contains(&i.shikimori_id))
        .collect();

    let title_ids: Vec<i64> = items
        .iter()
        .filter_map(|i| match resolved.get(&i.shikimori_id) {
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

    let mut states: Vec<(i64, &'static str)> = Vec::with_capacity(items.len());
    let mut candidates: Vec<(&Item, i64, &TitleFacts)> = Vec::new();
    for item in &items {
        match resolved.get(&item.shikimori_id) {
            Some(Resolution::Title { title_id, .. }) if existing.contains(title_id) => {
                states.push((item.shikimori_id, "exists"))
            }
            Some(Resolution::Title { title_id, facts }) => {
                candidates.push((item, *title_id, facts))
            }
            Some(Resolution::Adult) => states.push((item.shikimori_id, "adult")),
            _ => states.push((item.shikimori_id, "not_found")),
        }
    }

    // Лимит записей: берём сколько позволяет тариф; остаток — over_limit, и импорт на этом останавливается.
    let granted = if candidates.is_empty() {
        0
    } else {
        entitlements::consume_up_to_conn(
            &mut tx,
            job.user_id,
            MAX_ENTRIES_FEATURE,
            candidates.len() as i64,
        )
        .await
        .map_err(|e| anyhow::anyhow!("limit: {e}"))? as usize
    };
    let now = chrono::Utc::now();
    let mut conflicts = 0;
    for (i, (item, title_id, facts)) in candidates.iter().enumerate() {
        if i >= granted {
            states.push((item.shikimori_id, "over_limit"));
            continue;
        }
        let s = entry_state(item, facts, now);
        let entry_id: Option<i64> = sqlx::query_scalar(
            "insert into diary.entries (user_id, title_id, status, progress, rating, note, started_at, finished_at)
             values ($1, $2, $3, $4, $5, $6, $7, $8)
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
        .fetch_optional(&mut *tx)
        .await?;
        let Some(entry_id) = entry_id else {
            // кто-то добавил этот тайтл вручную между проверкой и вставкой
            conflicts += 1;
            states.push((item.shikimori_id, "exists"));
            continue;
        };
        sqlx::query("insert into diary.events (user_id, title_id, kind, payload) values ($1, $2, 'added', $3)")
            .bind(job.user_id)
            .bind(title_id)
            .bind(json!({"status": s.status, "progress": s.progress, "rating": s.rating, "imported": true}))
            .execute(&mut *tx)
            .await?;
        events::emit(
            &mut tx,
            topic::DIARY_ENTRY_ADDED,
            Some(job.user_id),
            json!({"entry_id": entry_id, "title_id": title_id, "status": s.status, "progress": s.progress,
                   "rating": s.rating, "source": "import"}),
        )
        .await?;
        states.push((item.shikimori_id, "added"));
    }
    if conflicts > 0 {
        entitlements::release_conn(&mut tx, job.user_id, MAX_ENTRIES_FEATURE, conflicts)
            .await
            .map_err(|e| anyhow::anyhow!("limit: {e}"))?;
    }

    // Состояния строк и счётчики задачи: считаем только реально перешедшие из pending (идемпотентность).
    let (row_ids, row_states): (Vec<i64>, Vec<&str>) = states.iter().cloned().unzip();
    let mut moved: Vec<String> = sqlx::query_scalar(
        "update diary.import_items i set state = d.state
         from unnest($2::bigint[], $3::text[]) as d(id, state)
         where i.job_id = $1 and i.shikimori_id = d.id and i.state = 'pending' returning i.state",
    )
    .bind(job.id)
    .bind(&row_ids)
    .bind(&row_states)
    .fetch_all(&mut *tx)
    .await?;
    if granted < candidates.len() {
        // Упёрлись в лимит: всё, что ещё не обработано, считаем «не поместилось» и останавливаемся.
        let rest: Vec<String> = sqlx::query_scalar(
            "update diary.import_items set state = 'over_limit' where job_id = $1 and state = 'pending' returning state",
        )
        .bind(job.id)
        .fetch_all(&mut *tx)
        .await?;
        moved.extend(rest);
    }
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
    tx.commit().await?;
    Ok(true)
}
