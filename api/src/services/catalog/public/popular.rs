//! Популярные тайтлы для гостевой главной: самые отслеживаемые видимые тайтлы каталога (`members`), только из базы.

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::super::{
    brief::{TitleBrief, TitleBriefRow},
    language::Lang,
    personal,
};
use crate::{error::ApiError, services::providers::ProvidersConfig};

/// Сколько тайтлов на главной.
const LIMIT: i64 = 12;

#[derive(Debug, Serialize, ToSchema)]
pub struct PopularTitles {
    pub items: Vec<TitleBrief>,
}

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
}

pub async fn list(
    db: &PgPool,
    cfg: &ProvidersConfig,
    lang: Lang,
) -> Result<PopularTitles, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        " from catalog.titles t where ",
        visible!("t"),
        " order by t.members desc nulls last, t.id limit $1"
    ))
    .bind(LIMIT)
    .fetch_all(db)
    .await?;
    let mut items: Vec<TitleBrief> = rows
        .into_iter()
        .map(|r| TitleBrief::from(r.title))
        .collect();
    personal::decorate_briefs(db, cfg, lang.guest(), items.iter_mut().collect()).await?;
    Ok(PopularTitles { items })
}
