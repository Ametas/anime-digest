//! Поиск по разделу каталога без входа (гостевая главная и страницы каталога): только по базе, без обращений к источникам — гость не может нагрузить Shikimori и
//! другие источники. Тот же триграммный поиск, что у вошедших (`local_search`), видимость — `visible_media!`. Ответ — краткие карточки с адресом
//! страницы тайтла (`slug`).

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::super::{
    MAX_QUERY_CHARS, MIN_QUERY_CHARS,
    brief::{TitleBrief, TitleBriefRow},
    language::Lang,
    local_search, personal,
};
use crate::{
    error::ApiError,
    services::providers::{MediaType, ProvidersConfig, text::normalize},
};

/// Сколько тайтлов в ответе: одна страница карточек, без пагинации.
const LIMIT: i64 = 48;

#[derive(Debug, Serialize, ToSchema)]
pub struct FoundTitles {
    pub items: Vec<TitleBrief>,
}

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
}

/// Нормализованная строка запроса для поиска и ключа кеша; слишком короткая или длинная — ошибка `400`.
pub fn normalized(query: &str) -> Result<String, ApiError> {
    let norm = normalize(query);
    if !(MIN_QUERY_CHARS..=MAX_QUERY_CHARS).contains(&norm.chars().count()) {
        return Err(ApiError::invalid(format!(
            "query must be {MIN_QUERY_CHARS}..{MAX_QUERY_CHARS} characters"
        )));
    }
    Ok(norm)
}

/// Поиск по уже нормализованной строке: порядок — как у основного поиска (похожесть и популярность).
pub async fn search(
    db: &PgPool,
    cfg: &ProvidersConfig,
    media: MediaType,
    norm: &str,
    lang: Lang,
) -> Result<FoundTitles, ApiError> {
    let ids: Vec<i64> = local_search(db, lang.guest(), media, norm, LIMIT, 0)
        .await?
        .into_iter()
        .map(|i| i.id)
        .collect();
    if ids.is_empty() {
        return Ok(FoundTitles { items: Vec::new() });
    }
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        " from catalog.titles t where t.id = any($1) and ",
        visible_media!("t", "$2"),
        " order by array_position($1, t.id)"
    ))
    .bind(&ids)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let mut items: Vec<TitleBrief> = rows
        .into_iter()
        .map(|r| TitleBrief::from(r.title))
        .collect();
    personal::decorate_briefs(db, cfg, lang.guest(), items.iter_mut().collect()).await?;
    Ok(FoundTitles { items })
}
