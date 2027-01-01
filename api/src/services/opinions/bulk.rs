//! Одно действие над несколькими выбранными текстами. Всё или ничего: сбой посередине не оставит половину списка в новом состоянии.

use anime_mascots::Mascot;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::voice;
use crate::error::ApiError;

/// Столько текстов отдаёт и страница списка.
const MAX_ITEMS: usize = 200;

/// Какой текст.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OpinionKey {
    pub title_id: i64,
    pub lang: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OpinionAction {
    /// На сайт.
    Publish,
    /// С сайта обратно в черновики; остальные не меняются.
    Hide,
    /// Следующий запуск напишет заново.
    Rewrite,
    /// Удалить текст. Тайтл снова считается тайтлом без текста.
    Delete,
    /// Отдать тайтл маскоту `mascot`: чужие тексты о нём на всех языках уходят на переписывание.
    Voice,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OpinionBulk {
    /// От 1 до 200 текстов.
    pub items: Vec<OpinionKey>,
    pub action: OpinionAction,
    /// Только для `voice`.
    pub mascot: Option<Mascot>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OpinionsChanged {
    pub changed: u64,
}

pub async fn apply(db: &PgPool, req: &OpinionBulk) -> Result<u64, ApiError> {
    if !(1..=MAX_ITEMS).contains(&req.items.len()) {
        return Err(ApiError::invalid(format!("items must be 1..{MAX_ITEMS}")));
    }
    if (req.action == OpinionAction::Voice) != req.mascot.is_some() {
        return Err(ApiError::invalid("mascot goes with the voice action only"));
    }
    let titles: Vec<i64> = req.items.iter().map(|i| i.title_id).collect();
    let langs: Vec<&str> = req.items.iter().map(|i| i.lang.as_str()).collect();
    let mut tx = db.begin().await?;
    if let Some(m) = req.mascot {
        voice::set(&mut tx, &titles, m).await?;
    }
    let sql = match req.action {
        OpinionAction::Publish => {
            "update catalog.mascot_opinions o set status = 'approved', updated_at = now()
             from unnest($1::bigint[], $2::text[]) k (title_id, lang) where o.title_id = k.title_id and o.lang = k.lang and o.status <> 'approved'"
        }
        OpinionAction::Hide => {
            "update catalog.mascot_opinions o set status = 'draft', updated_at = now()
             from unnest($1::bigint[], $2::text[]) k (title_id, lang) where o.title_id = k.title_id and o.lang = k.lang and o.status = 'approved'"
        }
        OpinionAction::Rewrite => {
            "update catalog.mascot_opinions o set status = 'rejected', updated_at = now()
             from unnest($1::bigint[], $2::text[]) k (title_id, lang) where o.title_id = k.title_id and o.lang = k.lang and o.status <> 'rejected'"
        }
        OpinionAction::Delete => {
            "delete from catalog.mascot_opinions o
             using unnest($1::bigint[], $2::text[]) k (title_id, lang) where o.title_id = k.title_id and o.lang = k.lang"
        }
        // маскот один на все языки: второй язык тайтла не выбран, но голос у него теперь тоже чужой
        OpinionAction::Voice => {
            "update catalog.mascot_opinions o set status = 'rejected', updated_at = now() from catalog.opinion_voices v
             where v.title_id = o.title_id and o.title_id = any($1) and $2::text[] is not null
               and o.mascot <> v.mascot and o.status <> 'rejected'"
        }
    };
    let changed = sqlx::query(sql)
        .bind(&titles)
        .bind(&langs)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    Ok(changed)
}
