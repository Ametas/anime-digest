//! Разметка каталога поставщиком без пакетов (DeepSeek, Gemini): тайтлы идут порциями по `TAGS_LIVE_GROUP` карточек в одном запросе, словарь и правила
//! (одинаковый префикс, кэшируется поставщиком) отправляются один раз на порцию, запросов в разы меньше, чем по одному на тайтл. Ответ порции — по строке JSON
//! с номером на каждый тайтл (формат ручного пилота), расход токенов и цена делятся между тайтлами порции поровну. Цена полная, скидки пакета нет.
//!
//! Сбой одного тайтла (нет строки в ответе, строка не разобралась) не трогает остальных; сбой запроса целиком (перегрузка, обрыв) записывается всем тайтлам
//! порции. Временные сбои помечены `transient:` и не считаются попытками тайтла (`batch::pending`).

use std::sync::Arc;

use sqlx::PgPool;
use tokio::{sync::Semaphore, task::JoinSet};

use crate::{
    batch::finish,
    manual::{id_of, item_parsed, objects},
    prompt::{self, TitleInput},
    runs,
};
use anime_llm::{ChatRequest, Llm, LlmError, ModelSpec, Role, Turn};

/// Текст ошибки запроса для журнала: у временных сбоев поставщика (перегрузка, обрыв) метка `transient:`, по ней выборка не считает их попытками тайтла.
fn failure_text(e: &LlmError) -> String {
    if e.is_transient() {
        format!("transient: {e}")
    } else {
        e.to_string()
    }
}

/// Размечает `ids` порциями, по `concurrency` запросов за раз, и закрывает прогон. Прогон не переживает перезапуск API: после него `resume`
/// закроет его с пометкой «тайтлов без ответа», оставшиеся попадут в следующий запуск (размеченные пропускаются).
pub(super) async fn run(
    db: &PgPool,
    llm: &Llm,
    run_id: i64,
    model: &ModelSpec,
    vocab: &'static str,
    ids: Vec<i64>,
) {
    let cfg = llm.config();
    let gate = Arc::new(Semaphore::new(cfg.concurrency(model.provider)));
    let mut jobs = JoinSet::new();
    for group in ids.chunks(cfg.tags_live_group) {
        let (db, llm, model, gate, group) = (
            db.clone(),
            llm.clone(),
            model.clone(),
            gate.clone(),
            group.to_vec(),
        );
        jobs.spawn(async move {
            let Ok(_permit) = gate.acquire_owned().await else {
                return;
            };
            if let Err(e) = portion(&db, &llm, run_id, &model, vocab, &group).await {
                tracing::warn!(run = run_id, error = %e, "cannot tag a portion");
            }
        });
    }
    while jobs.join_next().await.is_some() {}
    finish(db, run_id).await;
}

/// Одна порция: карточки в запрос, строки ответа по номерам к тайтлам.
async fn portion(
    db: &PgPool,
    llm: &Llm,
    run_id: i64,
    model: &ModelSpec,
    vocab: &str,
    ids: &[i64],
) -> Result<(), anime_core::error::ApiError> {
    let titles = runs::inputs(db, ids).await?;
    // прогон размечает один раздел: порция целиком аниме или целиком манга
    let Some(media) = titles.first().map(|t| t.media_type) else {
        return Ok(());
    };
    let req = ChatRequest {
        pictures: Vec::new(),
        system: prompt::portion_system(vocab, media),
        turns: vec![Turn {
            role: Role::User,
            text: prompt::cards_text(&titles),
        }],
        max_tokens: llm.config().tags_group_max_tokens,
        effort: None,
    };
    match llm.tagged("tags").chat(model, &req).await {
        Ok(reply) => settle(db, run_id, model, vocab, &titles, &reply).await,
        Err(e) => {
            let text = failure_text(&e);
            for t in &titles {
                runs::store_error(db, run_id, t.id, false, &text, None, None).await?;
            }
            Ok(())
        }
    }
}

/// Раскладывает ответ порции по тайтлам и сохраняет каждый.
async fn settle(
    db: &PgPool,
    run_id: i64,
    model: &ModelSpec,
    vocab: &str,
    titles: &[TitleInput],
    reply: &anime_llm::Reply,
) -> Result<(), anime_core::error::ApiError> {
    let (items, _) = objects(&reply.text);
    let parts = i64::try_from(titles.len()).unwrap_or(1).max(1);
    for (i, t) in titles.iter().enumerate() {
        let usage = reply.usage.share(parts, i64::try_from(i).unwrap_or(0));
        let cost = usage.cost(model.price);
        let item = items.iter().find(|v| id_of(v) == Some(t.id));
        match item.map(|v| item_parsed(vocab, v)) {
            Some(Ok((parsed, _))) => {
                runs::store(db, run_id, t.id, false, &parsed, Some(usage), cost).await?
            }
            Some(Err(e)) => {
                runs::store_error(db, run_id, t.id, false, &e, Some(usage), cost).await?
            }
            None => {
                let why = reply.stop.as_deref().unwrap_or("no finish reason");
                let text = format!("transient: no answer for this title in the portion ({why})");
                runs::store_error(db, run_id, t.id, false, &text, Some(usage), cost).await?
            }
        }
    }
    Ok(())
}
