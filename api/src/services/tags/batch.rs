//! Боевая разметка каталога пакетами (Message Batches API, −50 % цены; у поставщиков без пакетов — обычными запросами по четыре за раз, полная цена): все видимые тайтлы, которых ещё нет в боевых прогонах текущей версии словаря,
//! уходят пакетами по `CHUNK` запросов, а фоновая задача раз в `TAGS_BATCH_POLL_SECS` спрашивает, не закончились ли они, и забирает результаты.
//! Ответ компактный (только теги), поэтому тайтл стоит в разы дешевле пилота. Прогон переживает перезапуск API: пакеты живут у поставщика, а `resume`
//! подхватывает опрос. 18+ не отправляем: выборка идёт через единый предикат видимости каталога.

use std::{collections::HashSet, sync::Arc, time::Duration};

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tokio::{sync::Semaphore, task::JoinSet};
use utoipa::ToSchema;

use super::{
    prompt,
    runs::{self, MAX_TOKENS, TagRunView},
    vocab::{self, VOCAB_VERSION},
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
    /// Идентификатор модели (`GET /v1/admin/tags`). У Anthropic прогон идёт пакетом (половина цены), у остальных поставщиков — обычными запросами.
    pub model: String,
    /// Усилие Claude; `null` — умолчание модели. Для моделей без усилия игнорируется.
    pub effort: Option<String>,
    /// Сколько самых популярных ещё не размеченных тайтлов взять; `null` — все (в пределах `TAGS_BATCH_MAX_TITLES`).
    pub limit: Option<i64>,
    /// Версия словаря (`v2` или `v3`); `null` — действующая.
    pub vocab_version: Option<String>,
    /// Пилотная выборка вместо всего каталога: франшизы из вашего дневника целиком и столько случайных (по хешу, одних и тех же при каждом запуске) голов франшиз.
    pub sample_heads: Option<i64>,
}

/// Что размечаем: версия словаря и, если задана, пилотная выборка.
#[derive(Debug, Clone)]
pub struct Scope {
    pub vocab: &'static str,
    pub sample_heads: Option<i64>,
}

impl Scope {
    /// Разбирает версию словаря и размер выборки из запроса.
    pub fn parse(vocab_version: Option<&str>, sample_heads: Option<i64>) -> Result<Self, ApiError> {
        let vocab = match vocab_version {
            None => VOCAB_VERSION,
            Some(v) => vocab::known(v)
                .ok_or_else(|| ApiError::invalid("vocab_version must be v2 or v3"))?,
        };
        if sample_heads.is_some_and(|n| !(1..=SAMPLE_MAX_HEADS).contains(&n)) {
            return Err(ApiError::invalid(format!(
                "sample_heads must be 1..{SAMPLE_MAX_HEADS}"
            )));
        }
        Ok(Scope {
            vocab,
            sample_heads,
        })
    }
}

/// Потолок пилотной выборки голов франшиз.
const SAMPLE_MAX_HEADS: i64 = 5000;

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

/// Сколько раз тайтл может закончиться ошибкой в боевых прогонах, прежде чем перестанет попадать в выборку (временные сбои поставщика — перегрузка, обрыв связи, помечаются `transient:` и не считаются): сбой, который повторяется, не лечится повтором,
/// а каждая попытка стоит денег.
const MAX_ATTEMPTS: i64 = 2;

/// Видимые тайтлы без боевой разметки этой версии словаря, самые популярные первыми; тайтлы, не давшиеся `MAX_ATTEMPTS` раз, пропускаются. С выборкой — только
/// франшизы дневника `owner` (все их тайтлы: профиль и «франшиза без одной» нужны целиком) и `heads` случайных голов франшиз.
///
/// `count_manual`: считать ли размеченными тайтлы, теги которых внесены вручную (`manual:…`). Ручной пилот их считает (порция не повторяется), пакет через API нет:
/// он должен переразметить ту же выборку моделью, чтобы подтвердить ручной результат.
pub(super) async fn pending(
    db: &PgPool,
    scope: &Scope,
    owner: i64,
    limit: i64,
    count_manual: bool,
) -> Result<Vec<i64>, ApiError> {
    Ok(sqlx::query_scalar(concat!(
        "select t.id from catalog.titles t
         where ",
        visible!("t"),
        " and not ",
        tagged_in!("t", "$1", "($6 or r.model not like 'manual:%')"),
        " and (select count(*) from catalog.tag_run_titles rt join catalog.tag_runs r on r.id = rt.run_id
                where rt.title_id = t.id and r.mode = 'batch' and r.vocab_version = $1 and rt.error is not null and rt.error not like 'transient:%') < $3
           and ($4::bigint is null
                or t.id in (select e.title_id from diary.entries e where e.user_id = $5)
                or t.id in (select m.title_id from diary.entries e
                            join catalog.franchise_titles f on f.title_id = e.title_id
                            join catalog.franchise_titles m on m.franchise_id = f.franchise_id where e.user_id = $5)
                or t.id in (select h.id from catalog.titles h where ",
        visible!("h"),
        " and ",
        franchise_head!("h"),
        " order by md5(h.id::text) limit $4))
         order by t.members desc nulls last, t.id limit $2"
    ))
    .bind(scope.vocab)
    .bind(limit)
    .bind(MAX_ATTEMPTS)
    .bind(scope.sample_heads)
    .bind(owner)
    .bind(count_manual)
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
    if model.provider.supports_effort() && effort.is_some_and(|e| !EFFORTS.contains(&e)) {
        return Err(ApiError::invalid(
            "effort must be low, medium, high, xhigh or max",
        ));
    }
    Ok(model)
}

/// Пакет у Anthropic стоит половину обычной цены; остальные поставщики берут полную.
fn discount(model: &ModelSpec) -> f64 {
    if model.provider == Provider::Anthropic {
        DISCOUNT
    } else {
        1.0
    }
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
    owner: i64,
    model_id: &str,
    limit: Option<i64>,
    scope: &Scope,
) -> Result<BatchPreview, ApiError> {
    let model = model_for_batch(llm, model_id, None)?;
    let max = llm.config().tags_batch_max_titles;
    let all = pending(db, scope, owner, max, false).await?;
    let take = wanted(llm, limit)?.min(i64::try_from(all.len()).unwrap_or(i64::MAX));
    let per_title = model.price.map(|p| {
        (EST_CARD_TOKENS * p.input
            + EST_SYSTEM_TOKENS * p.cache_read
            + EST_OUTPUT_TOKENS * p.output)
            / 1_000_000.0
            * discount(model)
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
    let effort = req
        .effort
        .clone()
        .filter(|_| model.provider.supports_effort());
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
    let scope = Scope::parse(req.vocab_version.as_deref(), req.sample_heads)?;
    let ids = pending(db, &scope, owner, wanted(llm, req.limit)?, false).await?;
    if ids.is_empty() {
        return Err(ApiError::Conflict(
            "every visible title is already tagged".into(),
        ));
    }
    let id: i64 = sqlx::query_scalar(
        "insert into catalog.tag_runs (model, effort, vocab_version, mode, planned, started_by) values ($1, $2, $3, 'batch', $4, $5) returning id",
    )
    .bind(&req.model)
    .bind(&effort)
    .bind(scope.vocab)
    .bind(i32::try_from(ids.len()).map_err(ApiError::internal)?)
    .bind(owner)
    .fetch_one(db)
    .await?;
    let run = runs::get(db, id).await?;
    let (db, llm) = (db.clone(), llm.clone());
    tokio::spawn(async move {
        if model.provider == Provider::Anthropic {
            submit(&db, &llm, id, &model, effort, scope.vocab, ids).await;
            wait(&db, &llm, id, &model, scope.vocab).await;
        } else {
            run_live(&db, &llm, id, &model, scope.vocab, ids).await;
        }
    });
    Ok(run)
}

fn request_for(t: &prompt::TitleInput, effort: &Option<String>, vocab: &str) -> BatchRequest {
    BatchRequest {
        custom_id: format!("t{}", t.id),
        req: ChatRequest {
            system: prompt::system_blocks_compact_in(vocab),
            turns: vec![Turn {
                role: Role::User,
                text: prompt::user_text(t),
            }],
            max_tokens: MAX_TOKENS,
            effort: effort.clone(),
        },
    }
}

/// Разметка поставщиком без пакетов: тайтлы идут обычными запросами по `LlmConfig::concurrency` за раз, результат сохраняется сразу, цена полная.
/// Сбой одного тайтла записывается ошибкой и не останавливает остальные. Прогон не переживает перезапуск API: после него `resume` закроет его
/// с пометкой «тайтлов без ответа», а оставшиеся тайтлы попадут в следующий запуск (размеченные пропускаются).
async fn run_live(
    db: &PgPool,
    llm: &Llm,
    run_id: i64,
    model: &ModelSpec,
    vocab: &'static str,
    ids: Vec<i64>,
) {
    let gate = Arc::new(Semaphore::new(llm.config().concurrency(model.provider)));
    let mut jobs = JoinSet::new();
    for chunk in ids.chunks(CHUNK) {
        let titles = match runs::inputs(db, chunk).await {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!(run = run_id, error = %e, "cannot read titles for a live run");
                continue;
            }
        };
        for title in titles {
            let (db, llm, model, gate) = (db.clone(), llm.clone(), model.clone(), gate.clone());
            jobs.spawn(async move {
                let Ok(_permit) = gate.acquire_owned().await else {
                    return;
                };
                let req = request_for(&title, &None, vocab).req;
                let saved = match llm.chat(&model, &req).await {
                    Ok(reply) => {
                        let cost = reply.usage.cost(model.price);
                        match prompt::parse_compact_in(vocab, &reply.text) {
                            Ok(parsed) => {
                                runs::store(&db, run_id, title.id, false, &parsed, Some(reply.usage), cost).await
                            }
                            Err(e) => {
                                runs::store_error(&db, run_id, title.id, false, &e, Some(reply.usage), cost).await
                            }
                        }
                    }
                    Err(e) => {
                        runs::store_error(&db, run_id, title.id, false, &failure_text(&e), None, None).await
                    }
                };
                if let Err(e) = saved {
                    tracing::warn!(run = run_id, title = title.id, error = %e, "cannot store a live result");
                }
            });
        }
    }
    while jobs.join_next().await.is_some() {}
    finish(db, run_id).await;
}

/// Текст ошибки запроса для журнала: у временных сбоев поставщика (перегрузка, обрыв) метка `transient:`, по ней выборка не считает их попытками тайтла.
fn failure_text(e: &crate::services::llm::LlmError) -> String {
    if e.is_transient() {
        format!("transient: {e}")
    } else {
        e.to_string()
    }
}

/// Отправляет тайтлы пакетами. Тайтлы пакета, который не удалось создать, записываются ошибкой: остальные пакеты это не останавливает.
async fn submit(
    db: &PgPool,
    llm: &Llm,
    run_id: i64,
    model: &ModelSpec,
    effort: Option<String>,
    vocab: &str,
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
        let items: Vec<BatchRequest> = titles
            .iter()
            .map(|t| request_for(t, &effort, vocab))
            .collect();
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
async fn wait(db: &PgPool, llm: &Llm, run_id: i64, model: &ModelSpec, vocab: &str) {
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
                    if let Err(e) = ingest(db, llm, run_id, model, vocab, batch_id).await {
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
    vocab: &str,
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
                let cost = reply.usage.cost(model.price).map(|c| c * discount(model));
                match prompt::parse_compact_in(vocab, &reply.text) {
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
    let runs: Vec<(i64, String, String)> = sqlx::query_as(
        "select id, model, vocab_version from catalog.tag_runs where mode = 'batch' and status = 'running'",
    )
    .fetch_all(db)
    .await?;
    let mut resumed = 0;
    for (id, model_id, vocab_version) in runs {
        let Some(model) = llm.config().model(&model_id).cloned() else {
            sqlx::query("update catalog.tag_runs set status = 'failed', error = 'the model is no longer configured', finished_at = now() where id = $1")
                .bind(id)
                .execute(db)
                .await?;
            continue;
        };
        let vocab = Scope::parse(Some(&vocab_version), None)?.vocab;
        let (db, llm) = (db.clone(), llm.clone());
        tokio::spawn(async move { wait(&db, &llm, id, &model, vocab).await });
        resumed += 1;
    }
    Ok(resumed)
}
