//! «С этим смотрят» на странице тайтла: списки похожих Shikimori (`catalog.title_similar`, R14), только видимые тайтлы каталога того же раздела (манга — пока она включена),
//! в исходном порядке списка. Списки собирает воркер (сначала тайтлы дневников, затем весь каталог); пока список тайтла не загружен, ответ пустой.

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    brief::{TitleBrief, TitleBriefRow},
    personal,
    public::like,
};
use crate::{
    error::ApiError,
    services::providers::{MediaType, ProvidersConfig},
};

/// Сколько похожих показываем на странице.
pub const LIMIT: i64 = 12;

#[derive(Debug, Serialize, ToSchema)]
pub struct SimilarTitles {
    pub items: Vec<TitleBrief>,
    /// Слово адреса страницы «похожие на …» (`/anime/like/{page}`); поля нет — страницы у тайтла нет.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
}

/// Похожие тайтлы в порядке списка Shikimori; названия — по предпочитаемому источнику пользователя.
pub async fn of_title(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
) -> Result<SimilarTitles, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        " from catalog.title_similar s join catalog.titles t on t.id = s.similar_id
         where s.title_id = $1 and ",
        visible_any!("t"),
        " and (t.media_type = 'anime' or $3) order by s.rank limit $2"
    ))
    .bind(title_id)
    .bind(LIMIT)
    .bind(cfg.manga.get())
    .fetch_all(db)
    .await?;
    let mut items: Vec<TitleBrief> = rows
        .into_iter()
        .map(|r| TitleBrief::from(r.title))
        .collect();
    personal::decorate_briefs(db, cfg, user_id, items.iter_mut().collect()).await?;
    let media = items.first().map(|i| match i.manga {
        Some(_) => MediaType::Manga,
        None => MediaType::Anime,
    });
    let page = match media {
        Some(media) => like::list(db, media, Some(title_id)).await?.pop(),
        None => None,
    };
    Ok(SimilarTitles { items, page })
}
