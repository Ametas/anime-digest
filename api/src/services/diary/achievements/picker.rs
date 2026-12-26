//! Подбор тайтлов и франшиз для правил в админке: поиск по каталогу с внешним id Shikimori (его хранят правила `titles`).
use crate::{
    error::ApiError,
    services::{
        catalog::{self, SearchItem},
        providers::MediaType,
    },
};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct PickerItem {
    pub title_id: i64,
    pub name: String,
    pub name_orig: String,
    pub kind: Option<String>,
    pub year: Option<i32>,
    pub poster_url: Option<String>,
    /// Внешний id Shikimori: его кладут в `ids` правила `titles`. `null` — тайтл Shikimori не знает.
    pub shikimori_id: Option<String>,
    /// Франшиза каталога (для правила `franchise_complete`); `null`, если в ней меньше двух видимых тайтлов.
    pub franchise_id: Option<i64>,
}

pub async fn search(db: &PgPool, media: MediaType, q: &str) -> Result<Vec<PickerItem>, ApiError> {
    let items: Vec<SearchItem> = catalog::admin_search(db, media, q, 12).await?;
    let ids: Vec<i64> = items.iter().map(|i| i.id).collect();
    let ext: Vec<(i64, String)> = sqlx::query_as(
        "select title_id, external_id from catalog.title_external_ids where title_id = any($1) and provider = 'shikimori' and media_type = $2",
    )
    .bind(&ids)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    Ok(items
        .into_iter()
        .map(|i| PickerItem {
            shikimori_id: ext.iter().find(|(t, _)| *t == i.id).map(|(_, e)| e.clone()),
            title_id: i.id,
            name: i.name,
            name_orig: i.name_orig,
            kind: i.kind,
            year: i.year,
            poster_url: i.poster_url,
            franchise_id: i.franchise_id,
        })
        .collect())
}
