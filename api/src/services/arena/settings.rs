//! Настройки арены, которые правятся из админки: усилие Claude по моделям. Усилие — главный рычаг скорости и цены у новых моделей
//! (меньше размышлений: быстрее и дешевле), поэтому его сравнивают так же, как сами модели: диалог запоминает усилие обеих сторон.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::{
    error::ApiError,
    services::llm::{EFFORTS, Llm},
};

#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaModelSetting {
    pub model: String,
    pub provider: String,
    /// У поставщика есть настройка усилия (у Gemini нет).
    pub supports_effort: bool,
    /// `low`, `medium`, `high`, `xhigh`, `max`; `null` — умолчание модели.
    pub effort: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaSettings {
    pub models: Vec<ArenaModelSetting>,
    /// Модель ИИ-подбора на сайте (одна на всех пользователей): выбранная в админке или, пока не выбрана, первая подключённая; `null` — моделей нет.
    pub site_model: Option<String>,
    /// Модель, которая проверяет вопросы в чате сайта до основной: выбранная в админке, иначе самая дешёвая DeepSeek; `null` — проверки нет.
    pub site_guard: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutArenaSetting {
    pub model: String,
    /// `null` возвращает умолчание модели.
    pub effort: Option<String>,
}

async fn efforts(db: &PgPool) -> Result<Vec<(String, Option<String>)>, ApiError> {
    Ok(
        sqlx::query_as("select model, effort from arena.model_settings")
            .fetch_all(db)
            .await?,
    )
}

/// Усилие модели из настроек (`None` — умолчание).
pub async fn effort_of(db: &PgPool, model: &str) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar::<_, Option<String>>(
        "select effort from arena.model_settings where model = $1",
    )
    .bind(model)
    .fetch_optional(db)
    .await?
    .flatten())
}

pub async fn get(db: &PgPool, llm: &Llm) -> Result<ArenaSettings, ApiError> {
    let saved = efforts(db).await?;
    Ok(ArenaSettings {
        models: llm
            .config()
            .models
            .iter()
            .map(|m| ArenaModelSetting {
                model: m.id.clone(),
                provider: if llm.config().gateways.contains_key(&m.id) {
                    m.id.split_once(':')
                        .map_or(m.provider.code(), |(id, _)| id)
                        .to_owned()
                } else {
                    m.provider.code().to_owned()
                },
                supports_effort: m.provider.supports_effort(),
                effort: m
                    .provider
                    .supports_effort()
                    .then(|| {
                        saved
                            .iter()
                            .find(|(id, _)| *id == m.id)
                            .and_then(|(_, e)| e.clone())
                    })
                    .flatten(),
            })
            .collect(),
        site_model: crate::services::recommend::ai_chat::site_model(db, llm)
            .await?
            .map(|m| m.id.clone()),
        site_guard: crate::services::recommend::ai_guard::model(db, llm)
            .await?
            .map(|m| m.id.clone()),
    })
}

pub async fn put(
    db: &PgPool,
    llm: &Llm,
    admin_user: i64,
    body: &PutArenaSetting,
) -> Result<ArenaSettings, ApiError> {
    let Some(model) = llm.config().model(&body.model) else {
        return Err(ApiError::NotFound("model is not configured".into()));
    };
    if !model.provider.supports_effort() {
        return Err(ApiError::invalid("this model has no effort setting"));
    }
    if let Some(e) = &body.effort
        && !EFFORTS.contains(&e.as_str())
    {
        return Err(ApiError::invalid(format!(
            "effort must be one of {}",
            EFFORTS.join(", ")
        )));
    }
    sqlx::query(
        "insert into arena.model_settings (model, effort, updated_by) values ($1, $2, $3)
         on conflict (model) do update set effort = excluded.effort, updated_at = now(), updated_by = excluded.updated_by",
    )
    .bind(&body.model)
    .bind(&body.effort)
    .bind(admin_user)
    .execute(db)
    .await?;
    get(db, llm).await
}
