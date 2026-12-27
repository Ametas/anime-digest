//! Кто выбирает кадры для постов канала: главная модель и вторая. Пока владелец не выбрал сам, берём лучших по последней проверке.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::FrameModelResult;
use crate::{
    error::ApiError,
    services::llm::{Llm, ModelSpec},
};

#[derive(Debug, Default, Serialize, ToSchema)]
pub struct FramePickers {
    /// Решает, какой кадр пойдёт на слайд; `null` — выбирать некому, на слайдах будут постеры.
    pub main: Option<String>,
    /// Подтверждает выбор, заменяет главную, если та не ответила, и может снять неподходящий кадр.
    pub second: Option<String>,
    /// Выбраны владельцем; иначе это лучшие по последней проверке.
    pub chosen: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutFramePickers {
    /// `null` возвращает выбор по проверке.
    pub main: Option<String>,
    pub second: Option<String>,
}

/// Модели, которым можно доверить выбор, лучшие первыми: ответили на всё и угадывают чаще случайного.
fn ranked(models: Vec<FrameModelResult>, chance: f64) -> Vec<String> {
    let mut rated: Vec<(f64, String)> = models
        .into_iter()
        .filter(|m| m.done == m.total && m.errors.is_empty() && m.picks > 0)
        .map(|m| (m.good as f64 / m.picks as f64, m.model))
        .filter(|(good, _)| *good > chance)
        .collect();
    rated.sort_by(|a, b| b.0.total_cmp(&a.0));
    rated.into_iter().map(|(_, id)| id).collect()
}

/// Лучшие по последней проверке, в которой спрашивали модели.
async fn best(db: &PgPool, llm: &Llm) -> Result<FramePickers, ApiError> {
    let Some(id) = sqlx::query_scalar(
        "select id from arena.frame_tests where asked_at is not null order by id desc limit 1",
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(FramePickers::default());
    };
    let test = super::get(db, id).await?;
    let mut ids = ranked(test.models, test.chance)
        .into_iter()
        .filter(|id| llm.config().model(id).is_some());
    Ok(FramePickers {
        main: ids.next(),
        second: ids.next(),
        chosen: false,
    })
}

pub async fn pickers(db: &PgPool, llm: &Llm) -> Result<FramePickers, ApiError> {
    let saved: Option<(String, Option<String>)> =
        sqlx::query_as("select main, second from arena.frame_pickers where id = 1")
            .fetch_optional(db)
            .await?;
    let Some((main, second)) = saved else {
        return best(db, llm).await;
    };
    // отключённая модель выбирать не может, но настройку не теряем: подключение могут вернуть
    let live = |id: String| llm.config().model(&id).is_some().then_some(id);
    Ok(FramePickers {
        main: live(main),
        second: second.and_then(live),
        chosen: true,
    })
}

pub async fn put_pickers(
    db: &PgPool,
    llm: &Llm,
    admin: i64,
    body: PutFramePickers,
) -> Result<(), ApiError> {
    let Some(main) = body.main else {
        sqlx::query("delete from arena.frame_pickers")
            .execute(db)
            .await?;
        return Ok(());
    };
    if body.second.as_ref() == Some(&main) {
        return Err(ApiError::invalid("the second model must differ"));
    }
    if [Some(&main), body.second.as_ref()]
        .into_iter()
        .flatten()
        .any(|id| llm.config().model(id).is_none())
    {
        return Err(ApiError::NotFound("model is not configured".into()));
    }
    sqlx::query(
        "insert into arena.frame_pickers (id, main, second, updated_by) values (1, $1, $2, $3)
         on conflict (id) do update set main = excluded.main, second = excluded.second, updated_at = now(), updated_by = excluded.updated_by",
    )
    .bind(main)
    .bind(body.second)
    .bind(admin)
    .execute(db)
    .await?;
    Ok(())
}

/// Подключённые модели для слайдов: главная и вторая.
pub(crate) async fn picker_models(
    db: &PgPool,
    llm: &Llm,
) -> Result<[Option<ModelSpec>; 2], ApiError> {
    let p = pickers(db, llm).await?;
    let spec = |id: Option<String>| llm.config().model(&id?).cloned();
    Ok([spec(p.main), spec(p.second)])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Числа из первой проверки владельца (27.12.2026) и две модели, которым доверять нельзя.
    #[test]
    fn the_best_model_leads_and_a_lucky_guess_does_not_count() {
        let result = |model: &str, good: i64, done: i64| FrameModelResult {
            model: model.into(),
            done,
            total: 20,
            picks: 60,
            good,
            ..Default::default()
        };
        let models = vec![
            result("deepseek", 54, 20),
            result("guess", 43, 20),
            result("kimi", 57, 20),
            result("half", 60, 10),
        ];
        assert_eq!(ranked(models, 0.72), ["kimi", "deepseek"]);
    }
}
