//! Прогоны разметки: выборка тайтлов (из дневника владельца и случайные популярные), фоновое выполнение с ограниченным параллелизмом,
//! счётчики и стоимость по ходу. Пилот: владелец проверяет результат вручную, поэтому в выборку входят знакомые ему тайтлы.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use tokio::{sync::Semaphore, task::JoinSet};
use utoipa::ToSchema;

use super::{
    prompt::{self, Parsed, TitleInput},
    vocab::VOCAB_VERSION,
};
use crate::{
    error::ApiError,
    services::llm::{ChatRequest, EFFORTS, Llm},
};

/// Верхняя граница одного прогона.
pub const MAX_RUN_TITLES: i64 = 300;
/// Сколько запросов к модели идёт одновременно.
pub(super) const CONCURRENCY: usize = 4;
/// Потолок ответа на один тайтл, токены (с размышлениями).
pub(super) const MAX_TOKENS: u32 = 4000;
/// Случайные тайтлы берём из самых популярных: на малоизвестных модель опирается на память, и проверять их нечем.
const POPULAR_POOL: i64 = 3000;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StartRun {
    /// Идентификатор модели арены (`GET /v1/admin/tags`).
    pub model: String,
    /// Усилие Claude; `null` — умолчание модели.
    pub effort: Option<String>,
    /// Сколько тайтлов взять из дневника владельца (их он оценит надёжнее всего).
    pub diary: i64,
    /// Сколько случайных популярных тайтлов каталога добавить.
    pub random: i64,
}

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct TagRunView {
    pub id: i64,
    pub model: String,
    pub effort: Option<String>,
    pub vocab_version: String,
    /// `pilot` (выборка для проверки владельцем) или `batch` (боевая разметка каталога пакетами).
    pub mode: String,
    /// `running`, `done` или `failed`.
    pub status: String,
    pub planned: i32,
    pub done: i32,
    pub failed: i32,
    /// Расход на прогон, доллары.
    pub cost: f64,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

macro_rules! run_cols {
    () => {
        "id, model, effort, vocab_version, mode, status, planned, done, failed, cost::float8 as cost, error, created_at, finished_at"
    };
}

/// Сколько тайтлов осталось разметить сегодня.
pub async fn left_today(db: &PgPool, llm: &Llm) -> Result<i64, ApiError> {
    let used: i64 = sqlx::query_scalar(
        "select coalesce(sum(planned), 0)::bigint from catalog.tag_runs where created_at > now() - interval '1 day'",
    )
    .fetch_one(db)
    .await?;
    Ok((llm.config().tags_daily_titles - used).max(0))
}

async fn sample(
    db: &PgPool,
    owner: i64,
    diary: i64,
    random: i64,
) -> Result<Vec<(i64, bool)>, ApiError> {
    let mut picked: Vec<(i64, bool)> = sqlx::query_scalar::<_, i64>(concat!(
        "select t.id from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.status <> 'planned' and ",
        visible!("t"),
        " order by random() limit $2"
    ))
    .bind(owner)
    .bind(diary)
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|id| (id, true))
    .collect();
    let ids: Vec<i64> = picked.iter().map(|(id, _)| *id).collect();
    let rest: Vec<i64> = sqlx::query_scalar(concat!(
        "select id from (
             select t.id from catalog.titles t
             where ",
        visible!("t"),
        " and t.description is not null and char_length(t.description) > 80 and t.id <> all($1)
               and t.kind in ('tv', 'movie', 'ova', 'ona')
             order by t.members desc, t.id limit $3
         ) pool order by random() limit $2"
    ))
    .bind(&ids)
    .bind(random)
    .bind(POPULAR_POOL)
    .fetch_all(db)
    .await?;
    picked.extend(rest.into_iter().map(|id| (id, false)));
    Ok(picked)
}

pub(super) async fn inputs(db: &PgPool, ids: &[i64]) -> Result<Vec<TitleInput>, ApiError> {
    Ok(sqlx::query_as(
        "select t.id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, extract(year from t.aired_on)::int as year, t.kind,
                t.episodes_total, t.description,
                coalesce((select array_agg(g.name_ru order by g.id) from catalog.title_genres tg
                          join catalog.genres g on g.id = tg.genre_id and not g.is_adult where tg.title_id = t.id), '{}') as genres
         from catalog.titles t where t.id = any($1)",
    )
    .bind(ids)
    .fetch_all(db)
    .await?)
}

/// Запускает прогон: проверяет параметры и суточный предел, собирает выборку и отдаёт выполнение фоновой задаче.
pub async fn start(
    db: &PgPool,
    llm: &Llm,
    owner: i64,
    req: &StartRun,
) -> Result<TagRunView, ApiError> {
    let Some(model) = llm.config().model(&req.model) else {
        return Err(ApiError::NotFound("model is not configured".into()));
    };
    if let Some(e) = &req.effort
        && (!model.provider.supports_effort() || !EFFORTS.contains(&e.as_str()))
    {
        return Err(ApiError::invalid(
            "effort must be low, medium, high, xhigh or max and the model must support it",
        ));
    }
    if req.diary < 0
        || req.random < 0
        || req.diary + req.random < 1
        || req.diary + req.random > MAX_RUN_TITLES
    {
        return Err(ApiError::invalid(format!(
            "a run takes 1..{MAX_RUN_TITLES} titles"
        )));
    }
    let picked = sample(db, owner, req.diary, req.random).await?;
    if picked.is_empty() {
        return Err(ApiError::Conflict(
            "there are no titles to tag with these parameters".into(),
        ));
    }
    if (picked.len() as i64) > left_today(db, llm).await? {
        return Err(ApiError::RateLimited {
            retry_after_secs: 3600,
        });
    }
    let run: TagRunView = sqlx::query_as(concat!(
        "insert into catalog.tag_runs (model, effort, vocab_version, planned, started_by) values ($1, $2, $3, $4, $5) returning ",
        run_cols!()
    ))
    .bind(&req.model)
    .bind(&req.effort)
    .bind(VOCAB_VERSION)
    .bind(i32::try_from(picked.len()).map_err(ApiError::internal)?)
    .bind(owner)
    .fetch_one(db)
    .await?;
    let (db, llm, model, effort, id) = (
        db.clone(),
        llm.clone(),
        model.clone(),
        req.effort.clone(),
        run.id,
    );
    tokio::spawn(async move {
        if let Err(e) = execute(&db, &llm, id, &model, effort, picked).await {
            tracing::warn!(run = id, error = %e, "tag run failed");
            let _ = sqlx::query("update catalog.tag_runs set status = 'failed', error = $2, finished_at = now() where id = $1")
                .bind(id)
                .bind(e.to_string())
                .execute(&db)
                .await;
        }
    });
    Ok(run)
}

async fn execute(
    db: &PgPool,
    llm: &Llm,
    run_id: i64,
    model: &crate::services::llm::ModelSpec,
    effort: Option<String>,
    picked: Vec<(i64, bool)>,
) -> Result<(), ApiError> {
    let ids: Vec<i64> = picked.iter().map(|(id, _)| *id).collect();
    let titles = inputs(db, &ids).await?;
    let in_diary: std::collections::HashMap<i64, bool> = picked.into_iter().collect();
    let gate = Arc::new(Semaphore::new(CONCURRENCY));
    let mut jobs = JoinSet::new();
    for title in titles {
        let (db, llm, model, effort, gate) = (
            db.clone(),
            llm.clone(),
            model.clone(),
            effort.clone(),
            gate.clone(),
        );
        let diary = in_diary.get(&title.id).copied().unwrap_or(false);
        jobs.spawn(async move {
            let Ok(_permit) = gate.acquire_owned().await else { return };
            let req = ChatRequest {
                system: prompt::system_blocks(),
                turns: vec![crate::services::llm::Turn { role: crate::services::llm::Role::User, text: prompt::user_text(&title) }],
                max_tokens: MAX_TOKENS,
                effort,
            };
            let result = llm.chat(&model, &req).await;
            let stored = match result {
                Ok(reply) => match prompt::parse(&reply.text, &[title.name.as_str(), title.name_orig.as_str()]) {
                    Ok(parsed) => store(&db, run_id, title.id, diary, &parsed, Some(reply.usage), reply.usage.cost(model.price)).await,
                    Err(e) => store_error(&db, run_id, title.id, diary, &e, Some(reply.usage), reply.usage.cost(model.price)).await,
                },
                Err(e) => store_error(&db, run_id, title.id, diary, &e.to_string(), None, None).await,
            };
            if let Err(e) = stored {
                tracing::warn!(run = run_id, title = title.id, error = %e, "cannot store a tagging result");
            }
        });
    }
    while jobs.join_next().await.is_some() {}
    sqlx::query(
        "update catalog.tag_runs set status = case when failed = planned then 'failed' else 'done' end,
                error = case when failed = planned then 'every title failed' end, finished_at = now() where id = $1",
    )
    .bind(run_id)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn store(
    db: &PgPool,
    run_id: i64,
    title_id: i64,
    diary: bool,
    p: &Parsed,
    usage: Option<crate::services::llm::Usage>,
    cost: Option<f64>,
) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    sqlx::query(
        "insert into catalog.tag_run_titles (run_id, title_id, in_diary, vibe, extra, unknown, usage, cost)
         values ($1, $2, $3, $4, $5, $6, $7, $8::float8::numeric)",
    )
    .bind(run_id)
    .bind(title_id)
    .bind(diary)
    .bind(&p.vibe)
    .bind(&p.extra)
    .bind(p.unknown)
    .bind(usage.map(sqlx::types::Json))
    .bind(cost)
    .execute(&mut *tx)
    .await?;
    for t in &p.tags {
        sqlx::query("insert into catalog.title_tags (run_id, title_id, tag, level, confidence, source) values ($1, $2, $3, $4, $5, $6)")
            .bind(run_id)
            .bind(title_id)
            .bind(t.tag)
            .bind(t.level)
            .bind(t.confidence)
            .bind(t.source.map(prompt::Source::code))
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("update catalog.tag_runs set done = done + 1, cost = cost + coalesce($2::float8, 0)::numeric where id = $1")
        .bind(run_id)
        .bind(cost)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn store_error(
    db: &PgPool,
    run_id: i64,
    title_id: i64,
    diary: bool,
    error: &str,
    usage: Option<crate::services::llm::Usage>,
    cost: Option<f64>,
) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    sqlx::query(
        "insert into catalog.tag_run_titles (run_id, title_id, in_diary, error, usage, cost) values ($1, $2, $3, $4, $5, $6::float8::numeric)",
    )
    .bind(run_id)
    .bind(title_id)
    .bind(diary)
    .bind(error.chars().take(300).collect::<String>())
    .bind(usage.map(sqlx::types::Json))
    .bind(cost)
    .execute(&mut *tx)
    .await?;
    sqlx::query("update catalog.tag_runs set failed = failed + 1, cost = cost + coalesce($2::float8, 0)::numeric where id = $1")
        .bind(run_id)
        .bind(cost)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Пилотные прогоны, оборванные перезапуском API, помечаем неудавшимися; пакетные ждут ответа у поставщика и подхватываются заново (`batch::resume`).
pub async fn fail_stale(db: &PgPool) -> Result<u64, ApiError> {
    Ok(sqlx::query("update catalog.tag_runs set status = 'failed', error = 'the api was restarted', finished_at = now() where status = 'running' and mode = 'pilot'")
        .execute(db)
        .await?
        .rows_affected())
}

pub async fn list(db: &PgPool) -> Result<Vec<TagRunView>, ApiError> {
    Ok(sqlx::query_as(concat!(
        "select ",
        run_cols!(),
        " from catalog.tag_runs order by id desc limit 30"
    ))
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &PgPool, id: i64) -> Result<TagRunView, ApiError> {
    sqlx::query_as(concat!(
        "select ",
        run_cols!(),
        " from catalog.tag_runs where id = $1"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("run not found".into()))
}
