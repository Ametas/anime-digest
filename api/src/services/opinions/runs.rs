//! Запуск генерации: самые популярные тайтлы без текста, по запросу на текст. Идёт в фоне, останавливается из админки; уже написанное остаётся.
//! Текст с замечаниями модель один раз переписывает, а что не исправилось, владелец увидит рядом с текстом.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use anime_mascots::{Mascot, opinion};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tokio::{sync::Semaphore, task::JoinSet};
use utoipa::ToSchema;

use super::{LANGS, source, voice};
use crate::{
    error::ApiError,
    services::{
        arena::settings::effort_of,
        llm::{ChatRequest, Llm, ModelSpec, Role, Turn},
        providers::MediaType,
    },
};

/// Сколько тайтлов берёт один запуск.
pub const MAX_TITLES: i64 = 3000;
/// С запасом на размышления модели: сам текст занимает около 200 токенов.
const MAX_TOKENS: u32 = 6000;
/// Столько сбоев поставщика подряд — и запуск останавливается: кончились деньги, неверный ключ или модель недоступна.
const MAX_STREAK: usize = 5;
/// Оценка текста, пока своих запусков у модели нет: вход и выход в токенах вместе с переписыванием и выбором маскота.
const EST_INPUT_TOKENS: f64 = 5400.0;
const EST_OUTPUT_TOKENS: f64 = 2400.0;

/// Что запустить.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StartOpinionRun {
    pub model: String,
    /// Сколько самых популярных тайтлов без текста взять.
    pub limit: i64,
    /// Языки текстов: `ru`, `en`.
    pub langs: Vec<String>,
    /// Раздел каталога; без значения — аниме.
    #[serde(default)]
    pub media: MediaType,
}

/// Что уйдёт в работу и примерно во сколько обойдётся.
#[derive(Debug, Serialize, ToSchema)]
pub struct OpinionPreview {
    pub titles: i64,
    pub texts: i64,
    /// Сколько всего тайтлов раздела ждут текста.
    pub pending_titles: i64,
    /// Доллары; `null` — у модели не указаны цены.
    pub estimated_cost: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum OpinionRunStatus {
    Running,
    Done,
    Stopped,
    Failed,
}

/// Запуск генерации.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct OpinionRun {
    pub id: i64,
    pub model: String,
    pub status: OpinionRunStatus,
    pub planned: i32,
    pub done: i32,
    pub failed: i32,
    pub cost: f64,
    /// Последняя ошибка.
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

macro_rules! run_cols {
    () => {
        "id, model, status, planned, done, failed, cost::float8 as cost, error, created_at, finished_at"
    };
}

/// Один тайтл запуска: тексты на его языках пишутся друг за другом одним маскотом.
#[derive(Debug, Clone)]
struct Job {
    title_id: i64,
    langs: Vec<String>,
}

fn check(req: &StartOpinionRun) -> Result<(), ApiError> {
    if !(1..=MAX_TITLES).contains(&req.limit) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_TITLES}")));
    }
    if req.langs.is_empty() || req.langs.iter().any(|l| !LANGS.contains(&l.as_str())) {
        return Err(ApiError::invalid("langs must be ru, en or both"));
    }
    Ok(())
}

fn texts(jobs: &[Job]) -> usize {
    jobs.iter().map(|j| j.langs.len()).sum()
}

fn model_of<'a>(llm: &'a Llm, id: &str) -> Result<&'a ModelSpec, ApiError> {
    llm.config()
        .model(id)
        .ok_or_else(|| ApiError::NotFound("model is not configured".into()))
}

/// Тексты, которых ещё нет (или владелец их отклонил), у самых популярных тайтлов с описанием на нужном языке; и сколько тайтлов ждёт всего.
async fn pending(db: &PgPool, req: &StartOpinionRun) -> Result<(Vec<Job>, i64), ApiError> {
    let rows: Vec<(i64, String, i64, i64)> = sqlx::query_as(concat!(
        "with waiting as (
            select t.id, l.lang, dense_rank() over (order by t.members desc nulls last, t.id) as place
            from catalog.titles t cross join (select distinct unnest($1::text[]) as lang) l
            left join catalog.title_texts x on x.title_id = t.id and x.lang = l.lang
            where ",
        visible_media!("t", "$2"),
        " and char_length(case when l.lang = 'ru' then t.description else x.description end) >= 80
              and not exists (select 1 from catalog.mascot_opinions o
                              where o.title_id = t.id and o.lang = l.lang and o.status <> 'rejected'))
         select id, lang, place, (select max(place) from waiting) from waiting where place <= $3 order by place, lang desc"
    ))
    .bind(&req.langs)
    .bind(req.media.as_str())
    .bind(req.limit)
    .fetch_all(db)
    .await?;
    let total = rows.first().map_or(0, |r| r.3);
    let mut jobs: Vec<Job> = Vec::new();
    for (title_id, lang, ..) in rows {
        match jobs.last_mut().filter(|j| j.title_id == title_id) {
            Some(job) => job.langs.push(lang),
            None => jobs.push(Job {
                title_id,
                langs: vec![lang],
            }),
        }
    }
    Ok((jobs, total))
}

/// Цена одного текста: по прошлым запускам этой модели, а без них по ценам за токены.
async fn price_of_text(db: &PgPool, model: &ModelSpec) -> Result<Option<f64>, ApiError> {
    let known: Option<f64> = sqlx::query_scalar(
        "select (sum(cost) / nullif(sum(done), 0))::float8 from catalog.opinion_runs where model = $1 and cost > 0",
    )
    .bind(&model.id)
    .fetch_one(db)
    .await?;
    Ok(known.filter(|c| *c > 0.0).or_else(|| {
        model
            .price
            .map(|p| (EST_INPUT_TOKENS * p.input + EST_OUTPUT_TOKENS * p.output) / 1_000_000.0)
    }))
}

/// Оценка перед запуском; ничего не тратит.
pub async fn preview(
    db: &PgPool,
    llm: &Llm,
    req: &StartOpinionRun,
) -> Result<OpinionPreview, ApiError> {
    check(req)?;
    let model = model_of(llm, &req.model)?;
    let (jobs, pending_titles) = pending(db, req).await?;
    let texts = i64::try_from(texts(&jobs)).map_err(ApiError::internal)?;
    Ok(OpinionPreview {
        titles: pending_titles.min(req.limit),
        texts,
        pending_titles,
        estimated_cost: price_of_text(db, model).await?.map(|c| c * texts as f64),
    })
}

/// Создаёт запуск и отдаёт работу фоновой задаче. Одновременно идёт только один.
pub async fn start(
    db: &PgPool,
    llm: &Llm,
    owner: i64,
    req: &StartOpinionRun,
) -> Result<OpinionRun, ApiError> {
    check(req)?;
    let model = model_of(llm, &req.model)?.clone();
    let (jobs, _) = pending(db, req).await?;
    if jobs.is_empty() {
        return Err(ApiError::Conflict("every title already has a text".into()));
    }
    let run: OpinionRun = sqlx::query_as(concat!(
        "insert into catalog.opinion_runs (model, planned, started_by) values ($1, $2, $3) returning ",
        run_cols!()
    ))
    .bind(&model.id)
    .bind(i32::try_from(texts(&jobs)).map_err(ApiError::internal)?)
    .bind(owner)
    .fetch_one(db)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            ApiError::Conflict("a run is already in progress".into())
        }
        _ => e.into(),
    })?;
    let work = Worker {
        effort: effort_of(db, &model.id)
            .await?
            .filter(|_| model.provider.supports_effort()),
        db: db.clone(),
        llm: llm.tagged("opinions"),
        model,
        run: run.id,
        streak: Arc::default(),
    };
    tokio::spawn(work.all(jobs));
    Ok(run)
}

/// Останавливает запуск: начатые запросы дописываются, новых не будет.
pub async fn stop(db: &PgPool, id: i64) -> Result<OpinionRun, ApiError> {
    sqlx::query("update catalog.opinion_runs set status = 'stopped', finished_at = now() where id = $1 and status = 'running'")
        .bind(id)
        .execute(db)
        .await?;
    sqlx::query_as(concat!(
        "select ",
        run_cols!(),
        " from catalog.opinion_runs where id = $1"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("run not found".into()))
}

pub async fn list(db: &PgPool) -> Result<Vec<OpinionRun>, ApiError> {
    Ok(sqlx::query_as(concat!(
        "select ",
        run_cols!(),
        " from catalog.opinion_runs order by id desc limit 20"
    ))
    .fetch_all(db)
    .await?)
}

/// Запуск, оборванный перезапуском API. Ненаписанное попадёт в следующий.
pub async fn fail_stale(db: &PgPool) -> Result<u64, ApiError> {
    Ok(sqlx::query("update catalog.opinion_runs set status = 'failed', error = 'the api was restarted', finished_at = now() where status = 'running'")
        .execute(db)
        .await?
        .rows_affected())
}

/// Исполнитель одного запуска.
#[derive(Clone)]
struct Worker {
    db: PgPool,
    llm: Llm,
    model: ModelSpec,
    effort: Option<String>,
    run: i64,
    /// Сбоев подряд.
    streak: Arc<AtomicUsize>,
}

/// Готовый текст с оставшимися замечаниями и ценой.
struct Written {
    text: String,
    notes: Vec<String>,
}

impl Worker {
    async fn all(self, jobs: Vec<Job>) {
        let gate = Arc::new(Semaphore::new(
            self.llm.config().concurrency(self.model.provider),
        ));
        let mut tasks = JoinSet::new();
        for job in jobs {
            let (me, gate) = (self.clone(), gate.clone());
            tasks.spawn(async move {
                let Ok(_permit) = gate.acquire_owned().await else {
                    return;
                };
                if let Err(e) = me.one(&job).await {
                    tracing::warn!(run = me.run, title = job.title_id, error = %e, "cannot store a mascot opinion");
                }
            });
        }
        while tasks.join_next().await.is_some() {}
        let closed = sqlx::query(
            "update catalog.opinion_runs set status = case when done = 0 then 'failed' else 'done' end, finished_at = now()
             where id = $1 and status = 'running'",
        )
        .bind(self.run)
        .execute(&self.db)
        .await;
        if let Err(e) = closed {
            tracing::error!(run = self.run, error = %e, "cannot close an opinion run");
        }
    }

    async fn running(&self) -> Result<bool, ApiError> {
        Ok(
            sqlx::query_scalar("select status = 'running' from catalog.opinion_runs where id = $1")
                .bind(self.run)
                .fetch_one(&self.db)
                .await?,
        )
    }

    async fn one(&self, job: &Job) -> Result<(), ApiError> {
        let mut mascot = None;
        for lang in &job.langs {
            if !self.running().await? {
                return Ok(());
            }
            let Some(source) = source::load(&self.db, job.title_id, lang).await? else {
                self.failed("the title is hidden now").await?;
                continue;
            };
            let m = match mascot {
                Some(m) => m,
                None => *mascot.insert(self.voice(job.title_id, &source).await?),
            };
            self.text(job.title_id, lang, m, &source).await?;
        }
        Ok(())
    }

    /// Кто говорит о тайтле: уже выбранный, а если его нет — кого назовёт модель. Не назвала — запасное правило по жанрам.
    async fn voice(&self, title_id: i64, source: &source::Source) -> Result<Mascot, ApiError> {
        if let Some(known) = voice::of(&self.db, title_id).await? {
            return Ok(known);
        }
        let req = ChatRequest {
            system: vec![opinion::casting()],
            turns: vec![Turn {
                role: Role::User,
                text: source.card.clone(),
            }],
            pictures: Vec::new(),
            max_tokens: MAX_TOKENS,
            effort: self.effort.clone(),
        };
        let named = match self.ask(&req).await {
            Ok(answer) => opinion::cast(&answer),
            // сбой поставщика посчитает запрос самого текста; выбор не запоминаем, в следующий раз спросим снова
            Err(_) => return Ok(source.likely),
        };
        let (m, reason) = named.unwrap_or((source.likely, String::new()));
        voice::chosen(&self.db, title_id, m, &reason).await
    }

    async fn text(
        &self,
        title_id: i64,
        lang: &str,
        m: Mascot,
        source: &source::Source,
    ) -> Result<(), ApiError> {
        match self.write(m, &source.card, lang != "ru").await {
            Ok(written) => {
                self.streak.store(0, Ordering::Relaxed);
                self.store(title_id, lang, m, &written).await
            }
            Err(e) => {
                self.failed(&e).await?;
                if self.streak.fetch_add(1, Ordering::Relaxed) + 1 >= MAX_STREAK {
                    sqlx::query("update catalog.opinion_runs set status = 'failed', finished_at = now() where id = $1 and status = 'running'")
                        .bind(self.run)
                        .execute(&self.db)
                        .await?;
                }
                Ok(())
            }
        }
    }

    /// Текст и одна попытка исправить замечания; из двух остаётся тот, к которому их меньше.
    async fn write(&self, m: Mascot, card: &str, english: bool) -> Result<Written, String> {
        let user = |text: String| Turn {
            role: Role::User,
            text,
        };
        let mut req = ChatRequest {
            system: vec![opinion::system(m, english)],
            turns: vec![user(card.to_owned())],
            pictures: Vec::new(),
            max_tokens: MAX_TOKENS,
            effort: self.effort.clone(),
        };
        let first = self.ask(&req).await?;
        let notes = opinion::notes(m, english, &first, card);
        let first = Written { text: first, notes };
        if first.notes.is_empty() {
            return Ok(first);
        }
        req.turns.push(Turn {
            role: Role::Assistant,
            text: first.text.clone(),
        });
        req.turns.push(user(opinion::again(&first.notes, english)));
        // второй запрос не удался: первый текст уже оплачен, отдаём владельцу его
        let Ok(text) = self.ask(&req).await else {
            return Ok(first);
        };
        let notes = opinion::notes(m, english, &text, card);
        let better = notes.len() <= first.notes.len();
        Ok(if better {
            Written { text, notes }
        } else {
            first
        })
    }

    /// Ответ модели одним абзацем; цена сразу записана в запуск.
    async fn ask(&self, req: &ChatRequest) -> Result<String, String> {
        let reply = self
            .llm
            .chat(&self.model, req)
            .await
            .map_err(|e| e.to_string())?;
        if let Some(cost) = reply.usage.cost(self.model.price) {
            sqlx::query(
                "update catalog.opinion_runs set cost = cost + $2::float8::numeric where id = $1",
            )
            .bind(self.run)
            .bind(cost)
            .execute(&self.db)
            .await
            .map_err(|e| e.to_string())?;
        }
        let text: String = opinion::clean(&reply.text)
            .chars()
            .take(super::review::MAX_CHARS)
            .collect();
        if text.is_empty() {
            return Err("the model returned an empty text".into());
        }
        Ok(text)
    }

    async fn store(
        &self,
        title_id: i64,
        lang: &str,
        m: Mascot,
        w: &Written,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.begin().await?;
        // одобренное и правленое владельцем, пока шёл запрос, не трогаем
        sqlx::query(
            "insert into catalog.mascot_opinions as o (title_id, lang, mascot, text, notes, run_id) values ($1, $2, $3, $4, $5, $6)
             on conflict (title_id, lang) do update set mascot = excluded.mascot, text = excluded.text, notes = excluded.notes,
                 run_id = excluded.run_id, status = 'draft', updated_at = now()
             where o.status = 'rejected'",
        )
        .bind(title_id)
        .bind(lang)
        .bind(m.key())
        .bind(&w.text)
        .bind(&w.notes)
        .bind(self.run)
        .execute(&mut *tx)
        .await?;
        sqlx::query("update catalog.opinion_runs set done = done + 1 where id = $1")
            .bind(self.run)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn failed(&self, error: &str) -> Result<(), ApiError> {
        sqlx::query(
            "update catalog.opinion_runs set failed = failed + 1, error = $2 where id = $1",
        )
        .bind(self.run)
        .bind(error.chars().take(300).collect::<String>())
        .execute(&self.db)
        .await?;
        Ok(())
    }
}
