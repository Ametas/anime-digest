//! Опрос моделей: каждая видит кадры каждого тайтла дважды в разном порядке и отвечает номерами. Опрос идёт в фоне; ответ пишется сразу, поэтому
//! после обрыва или сбоя поставщика повторный запуск спрашивает только то, чего не хватает.

use std::collections::HashSet;

use sqlx::PgPool;
use tokio::task::JoinSet;

use super::{STALE_SECS, StoredTitle, row};
use crate::{
    error::ApiError,
    services::{
        arena::settings::effort_of,
        llm::{Llm, ModelSpec},
        shots::{self, Choice, MIN_FRAMES, PATIENCE},
    },
    state::AppState,
};

const MAX_MODELS: usize = 4;

async fn save(
    db: &PgPool,
    test: i64,
    model: &str,
    title: i64,
    pass: i16,
    got: Result<Choice, String>,
) -> Result<(), ApiError> {
    let (best, unfit, latency, error) = match got {
        Ok(o) => (o.best, o.unfit, Some(o.latency_ms), None),
        Err(e) => (
            vec![],
            vec![],
            None,
            Some(e.chars().take(300).collect::<String>()),
        ),
    };
    let mut tx = db.begin().await?;
    sqlx::query(
        "insert into arena.frame_answers (test_id, model, title_id, pass, best, unfit, latency_ms, error)
         values ($1, $2, $3, $4, $5, $6, $7, $8)
         on conflict (test_id, model, title_id, pass) do update
         set best = excluded.best, unfit = excluded.unfit, latency_ms = excluded.latency_ms, error = excluded.error, created_at = now()",
    )
    .bind(test)
    .bind(model)
    .bind(title)
    .bind(pass)
    .bind(best)
    .bind(unfit)
    .bind(latency)
    .bind(error)
    .execute(&mut *tx)
    .await?;
    sqlx::query("update arena.frame_tests set running_since = now() where id = $1")
        .bind(test)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Модель и то, на что она уже ответила.
struct Asked {
    model: ModelSpec,
    effort: Option<String>,
    /// Тайтл и номер показа.
    done: HashSet<(i64, i16)>,
}

struct Job {
    db: PgPool,
    llm: Llm,
    base: Option<String>,
    test: i64,
    models: Vec<Asked>,
}

async fn run(job: &Job, titles: &[StoredTitle]) -> Result<(), ApiError> {
    for title in titles {
        let left: Vec<_> = job
            .models
            .iter()
            .flat_map(|a| {
                [1i16, 2]
                    .into_iter()
                    .filter(|pass| !a.done.contains(&(title.title_id, *pass)))
                    .map(move |pass| (a.model.clone(), a.effort.clone(), pass))
            })
            .collect();
        if left.is_empty() {
            continue;
        }
        let frames = shots::pictures(&title.frames, job.base.as_deref()).await;
        let mut asks = JoinSet::new();
        for (model, effort, pass) in left {
            let (llm, frames, name) = (job.llm.clone(), frames.clone(), title.name.clone());
            asks.spawn(async move {
                let got = if frames.len() < MIN_FRAMES {
                    Err("the source did not give the pictures".to_string())
                } else {
                    shots::choose(&llm, &model, effort, &name, frames).await
                };
                (model.id, pass, got)
            });
        }
        while let Some(done) = asks.join_next().await {
            let (model, pass, got) = done.map_err(ApiError::internal)?;
            save(&job.db, job.test, &model, title.title_id, pass, got).await?;
        }
    }
    Ok(())
}

/// Запускает опрос выбранных моделей и сразу возвращается. С первого запуска отметки закрыты; неудавшиеся ответы спрашиваются заново.
pub async fn ask(state: &AppState, id: i64, models: &[String]) -> Result<(), ApiError> {
    let llm = state.models().await?.tagged("arena").within(PATIENCE);
    let ids: HashSet<&String> = models.iter().collect();
    if ids.is_empty() || ids.len() > MAX_MODELS {
        return Err(ApiError::invalid(format!(
            "choose from 1 to {MAX_MODELS} models"
        )));
    }
    let mut chosen = Vec::new();
    for id in ids {
        let model = llm
            .config()
            .model(id)
            .ok_or_else(|| ApiError::NotFound("model is not configured".into()))?
            .clone();
        let effort = effort_of(&state.db, id).await?;
        chosen.push((model, effort));
    }
    let test = row(&state.db, id).await?;
    if !super::ready(&test.marks) {
        return Err(ApiError::Conflict(
            "mark at least one good and one bad frame first".into(),
        ));
    }
    let started = sqlx::query(
        "update arena.frame_tests set asked_at = coalesce(asked_at, now()), running_since = now()
         where id = $1 and (running_since is null or running_since <= now() - make_interval(secs => $2))",
    )
    .bind(id)
    .bind(STALE_SECS)
    .execute(&state.db)
    .await?
    .rows_affected();
    if started == 0 {
        return Err(ApiError::Conflict(
            "the models are already answering".into(),
        ));
    }
    let done: Vec<(String, i64, i16)> = sqlx::query_as(
        "select model, title_id, pass from arena.frame_answers where test_id = $1 and error is null",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    let job = Job {
        db: state.db.clone(),
        llm,
        base: shots::base(state.providers.config()),
        test: id,
        models: chosen
            .into_iter()
            .map(|(model, effort)| {
                let done = done
                    .iter()
                    .filter(|d| d.0 == model.id)
                    .map(|d| (d.1, d.2))
                    .collect();
                Asked {
                    model,
                    effort,
                    done,
                }
            })
            .collect(),
    };
    tokio::spawn(async move {
        if let Err(e) = run(&job, &test.titles).await {
            tracing::warn!(test = id, error = ?e, "frame test stopped");
        }
        let _ = sqlx::query("update arena.frame_tests set running_since = null where id = $1")
            .bind(id)
            .execute(&job.db)
            .await;
    });
    Ok(())
}
