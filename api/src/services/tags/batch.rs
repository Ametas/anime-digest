//! Боевая разметка каталога пакетами (Message Batches API, −50 % цены): все видимые тайтлы, которых ещё нет в боевых прогонах текущей версии словаря,
//! уходят пакетами по `CHUNK` запросов, а фоновая задача раз в `TAGS_BATCH_POLL_SECS` спрашивает, не закончились ли они, и забирает результаты.
//! Ответ компактный (только теги), поэтому тайтл стоит в разы дешевле пилота. Прогон переживает перезапуск API: пакеты живут у поставщика, а `resume`
//! подхватывает опрос. 18+ не отправляем: выборка идёт через единый предикат видимости каталога.

use std::{collections::HashSet, time::Duration};

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    prompt,
    runs::{self, MAX_TOKENS, TagRunView},
    vocab::VOCAB_VERSION,
};
use crate::{
    error::ApiError,
    services::llm::{
        ChatRequest, EFFORTS, Llm, ModelSpec, Provider, Role, Turn,
        batch::{BatchRequest, Outcome},
    },
};

/// Сколько запросов в одном пакете: пакет грузится одним запросом, и слишком большое тело упирается в таймауты и прокси.
const CHUNK: usize = 2000;
/// Пакет стоит половину обычной цены.
const DISCOUNT: f64 = 0.5;
/// Оценка для предпросмотра: токенов карточки тайтла, кэшируемой системной части и ответа (по пилотам; уточняется плиткой прогона).
const EST_CARD_TOKENS: f64 = 450.0;
const EST_SYSTEM_TOKENS: f64 = 2800.0;
const EST_OUTPUT_TOKENS: f64 = 130.0;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StartBatch {
    /// Идентификатор модели (`GET /v1/admin/tags`); пакеты умеет только Anthropic.
    pub model: String,
    /// Усилие Claude; `null` — умолчание модели.
    pub effort: Option<String>,
    /// Сколько самых популярных ещё не размеченных тайтлов взять; `null` — все (в пределах `TAGS_BATCH_MAX_TITLES`).
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchPreview {
    /// Сколько тайтлов уйдёт в разметку.
    pub titles: i64,
    /// Сколько всего видимых тайтлов ещё не размечено боевым прогоном (до потолка запуска).
    pub pending_total: i64,
    /// Потолок тайтлов за один запуск.
    pub max_titles: i64,
    /// Оценка расхода, доллары; `null`, если цена модели неизвестна. Это прикидка, точный расход покажет прогон.
    pub estimated_cost: Option<f64>,
}

/// Сколько раз тайтл может закончиться ошибкой в боевых прогонах, прежде чем перестанет попадать в выборку: сбой, который повторяется, не лечится повтором,
/// а каждая попытка стоит денег.
const MAX_ATTEMPTS: i64 = 2;

/// Видимые тайтлы без боевой разметки текущей версии словаря, самые популярные первыми; тайтлы, не давшиеся `MAX_ATTEMPTS` раз, пропускаются.
async fn pending(db: &PgPool, limit: i64) -> Result<Vec<i64>, ApiError> {
    Ok(sqlx::query_scalar(concat!(
        "select t.id from catalog.titles t
         where ",
        visible!("t"),
        " and not exists (select 1 from catalog.tag_run_titles rt join catalog.tag_runs r on r.id = rt.run_id
                           where rt.title_id = t.id and r.mode = 'batch' and r.vocab_version = $1 and rt.error is null)
           and (select count(*) from catalog.tag_run_titles rt join catalog.tag_runs r on r.id = rt.run_id
                where rt.title_id = t.id and r.mode = 'batch' and r.vocab_version = $1 and rt.error is not null) < $3
         order by t.members desc nulls last, t.id limit $2"
    ))
    .bind(VOCAB_VERSION)
    .bind(limit)
    .bind(MAX_ATTEMPTS)
    .fetch_all(db)
    .await?)
}

fn model_for_batch<'a>(
    llm: &'a Llm,
    id: &str,
    effort: Option<&str>,
) -> Result<&'a ModelSpec, ApiError> {
    let model = llm
        .config()
        .model(id)
        .ok_or_else(|| ApiError::NotFound("model is not configured".into()))?;
    if model.provider != Provider::Anthropic {
        return Err(ApiError::invalid(
            "batches are only available for Anthropic models",
        ));
    }
    if effort.is_some_and(|e| !EFFORTS.contains(&e)) {
        return Err(ApiError::invalid(
            "effort must be low, medium, high, xhigh or max",
        ));
    }
    Ok(model)
}

fn wanted(llm: &Llm, limit: Option<i64>) -> Result<i64, ApiError> {
    let max = llm.config().tags_batch_max_titles;
    match limit {
        None => Ok(max),
        Some(n) if n >= 1 => Ok(n.min(max)),
        Some(_) => Err(ApiError::invalid("limit must be a positive number")),
    }
}

/// Сколько тайтлов уйдёт в разметку и сколько это примерно стоит.
pub async fn preview(
    db: &PgPool,
    llm: &Llm,
    model_id: &str,
    limit: Option<i64>,
) -> Result<BatchPreview, ApiError> {
    let model = model_for_batch(llm, model_id, None)?;
    let max = llm.config().tags_batch_max_titles;
    let all = pending(db, max).await?;
    let take = wanted(llm, limit)?.min(i64::try_from(all.len()).unwrap_or(i64::MAX));
    let per_title = model.price.map(|p| {
        (EST_CARD_TOKENS * p.input
            + EST_SYSTEM_TOKENS * p.cache_read
            + EST_OUTPUT_TOKENS * p.output)
            / 1_000_000.0
            * DISCOUNT
    });
    Ok(BatchPreview {
        titles: take,
        pending_total: i64::try_from(all.len()).unwrap_or(i64::MAX),
        max_titles: max,
        estimated_cost: per_title.map(|c| c * take as f64),
    })
}

/// Запускает боевой прогон: создаёт запись, отправляет пакеты и отдаёт ожидание результатов фоновой задаче.
pub async fn start(
    db: &PgPool,
    llm: &Llm,
    owner: i64,
    req: &StartBatch,
) -> Result<TagRunView, ApiError> {
    let model = model_for_batch(llm, &req.model, req.effort.as_deref())?.clone();
    let open: i64 = sqlx::query_scalar(
        "select count(*) from catalog.tag_runs where mode = 'batch' and status = 'running'",
    )
    .fetch_one(db)
    .await?;
    if open > 0 {
        return Err(ApiError::Conflict(
            "a batch run is already in progress".into(),
        ));
    }
    let ids = pending(db, wanted(llm, req.limit)?).await?;
    if ids.is_empty() {
        return Err(ApiError::Conflict(
            "every visible title is already tagged".into(),
        ));
    }
    let id: i64 = sqlx::query_scalar(
        "insert into catalog.tag_runs (model, effort, vocab_version, mode, planned, started_by) values ($1, $2, $3, 'batch', $4, $5) returning id",
    )
    .bind(&req.model)
    .bind(&req.effort)
    .bind(VOCAB_VERSION)
    .bind(i32::try_from(ids.len()).map_err(ApiError::internal)?)
    .bind(owner)
    .fetch_one(db)
    .await?;
    let run = runs::get(db, id).await?;
    let (db, llm, effort) = (db.clone(), llm.clone(), req.effort.clone());
    tokio::spawn(async move {
        submit(&db, &llm, id, &model, effort, ids).await;
        wait(&db, &llm, id, &model).await;
    });
    Ok(run)
}

fn request_for(t: &prompt::TitleInput, effort: &Option<String>) -> BatchRequest {
    BatchRequest {
        custom_id: format!("t{}", t.id),
        req: ChatRequest {
            system: prompt::system_blocks_compact(),
            turns: vec![Turn {
                role: Role::User,
                text: prompt::user_text(t),
            }],
            max_tokens: MAX_TOKENS,
            effort: effort.clone(),
        },
    }
}

/// Отправляет тайтлы пакетами. Тайтлы пакета, который не удалось создать, записываются ошибкой: остальные пакеты это не останавливает.
async fn submit(
    db: &PgPool,
    llm: &Llm,
    run_id: i64,
    model: &ModelSpec,
    effort: Option<String>,
    ids: Vec<i64>,
) {
    for chunk in ids.chunks(CHUNK) {
        let titles = match runs::inputs(db, chunk).await {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!(run = run_id, error = %e, "cannot read titles for a batch");
                continue;
            }
        };
        let items: Vec<BatchRequest> = titles.iter().map(|t| request_for(t, &effort)).collect();
        match llm.batch_create(model, &items).await {
            Ok(batch_id) => {
                let saved = sqlx::query("insert into catalog.tag_run_batches (run_id, batch_id, requests) values ($1, $2, $3)")
                    .bind(run_id)
                    .bind(&batch_id)
                    .bind(i32::try_from(items.len()).unwrap_or(i32::MAX))
                    .execute(db)
                    .await;
                if let Err(e) = saved {
                    // пакет создан и будет оплачен, но потерян для нас: громко, чтобы владелец увидел его в консоли поставщика
                    tracing::error!(run = run_id, batch = %batch_id, error = %e, "created a batch but cannot record it");
                }
            }
            Err(e) => {
                tracing::warn!(run = run_id, error = %e, "cannot create a batch");
                for t in &titles {
                    let _ = runs::store_error(
                        db,
                        run_id,
                        t.id,
                        false,
                        &format!("batch was not created: {e}"),
                        None,
                        None,
                    )
                    .await;
                }
            }
        }
    }
}

/// Ждёт окончания всех пакетов прогона, забирает результаты и закрывает прогон.
async fn wait(db: &PgPool, llm: &Llm, run_id: i64, model: &ModelSpec) {
    let pause = Duration::from_secs(llm.config().tags_batch_poll_secs);
    loop {
        let open: Vec<String> = sqlx::query_scalar("select batch_id from catalog.tag_run_batches where run_id = $1 and state = 'in_progress' order by batch_id")
            .bind(run_id)
            .fetch_all(db)
            .await
            .unwrap_or_default();
        if open.is_empty() {
            break;
        }
        for batch_id in &open {
            match llm.batch_ended(batch_id).await {
                Ok(true) => {
                    if let Err(e) = ingest(db, llm, run_id, model, batch_id).await {
                        tracing::warn!(run = run_id, batch = %batch_id, error = %e, "cannot ingest a batch");
                    }
                }
                Ok(false) => {}
                Err(e) => {
                    tracing::warn!(run = run_id, batch = %batch_id, error = %e, "cannot poll a batch")
                }
            }
        }
        let still: i64 = sqlx::query_scalar("select count(*) from catalog.tag_run_batches where run_id = $1 and state = 'in_progress'")
            .bind(run_id)
            .fetch_one(db)
            .await
            .unwrap_or(1);
        if still == 0 {
            break;
        }
        tokio::time::sleep(pause).await;
    }
    finish(db, run_id).await;
}

/// Сохраняет результаты закончившегося пакета. Уже сохранённые тайтлы пропускаются, поэтому повтор после сбоя безопасен.
async fn ingest(
    db: &PgPool,
    llm: &Llm,
    run_id: i64,
    model: &ModelSpec,
    batch_id: &str,
) -> Result<(), ApiError> {
    let lines = llm
        .batch_results(batch_id)
        .await
        .map_err(ApiError::internal)?;
    let stored: HashSet<i64> =
        sqlx::query_scalar("select title_id from catalog.tag_run_titles where run_id = $1")
            .bind(run_id)
            .fetch_all(db)
            .await?
            .into_iter()
            .collect();
    for line in lines {
        let Some(title_id) = line
            .custom_id
            .strip_prefix('t')
            .and_then(|n| n.parse::<i64>().ok())
        else {
            continue;
        };
        if stored.contains(&title_id) {
            continue;
        }
        let saved = match line.outcome {
            Outcome::Done(reply) => {
                let cost = reply.usage.cost(model.price).map(|c| c * DISCOUNT);
                match prompt::parse_compact(&reply.text) {
                    Ok(parsed) => {
                        runs::store(
                            db,
                            run_id,
                            title_id,
                            false,
                            &parsed,
                            Some(reply.usage),
                            cost,
                        )
                        .await
                    }
                    Err(e) => {
                        runs::store_error(db, run_id, title_id, false, &e, Some(reply.usage), cost)
                            .await
                    }
                }
            }
            Outcome::Failed(msg) => {
                runs::store_error(db, run_id, title_id, false, &msg, None, None).await
            }
        };
        if let Err(e) = saved {
            tracing::warn!(run = run_id, title = title_id, error = %e, "cannot store a batch result");
        }
    }
    sqlx::query(
        "update catalog.tag_run_batches set state = 'ended' where run_id = $1 and batch_id = $2",
    )
    .bind(run_id)
    .bind(batch_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Закрывает прогон: ошибка, только если не удалось ни одного тайтла; тайтлы без ответа поставщика отмечаем в тексте.
async fn finish(db: &PgPool, run_id: i64) {
    let res = sqlx::query(
        "update catalog.tag_runs set status = case when done = 0 then 'failed' else 'done' end,
                error = case when done = 0 then 'every title failed'
                             when done + failed < planned then (planned - done - failed)::text || ' titles got no answer' end,
                finished_at = now() where id = $1",
    )
    .bind(run_id)
    .execute(db)
    .await;
    if let Err(e) = res {
        tracing::warn!(run = run_id, error = %e, "cannot close a batch run");
    }
}

/// После перезапуска API продолжает ждать пакетные прогоны, которые ещё не закрыты: пакеты живут у поставщика.
pub async fn resume(db: &PgPool, llm: &Llm) -> Result<usize, ApiError> {
    let runs: Vec<(i64, String)> = sqlx::query_as(
        "select id, model from catalog.tag_runs where mode = 'batch' and status = 'running'",
    )
    .fetch_all(db)
    .await?;
    let mut resumed = 0;
    for (id, model_id) in runs {
        let Some(model) = llm.config().model(&model_id).cloned() else {
            sqlx::query("update catalog.tag_runs set status = 'failed', error = 'the model is no longer configured', finished_at = now() where id = $1")
                .bind(id)
                .execute(db)
                .await?;
            continue;
        };
        let (db, llm) = (db.clone(), llm.clone());
        tokio::spawn(async move { wait(&db, &llm, id, &model).await });
        resumed += 1;
    }
    Ok(resumed)
}
