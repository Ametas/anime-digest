//! Тайтлы утреннего дайджеста для шторки на сайте: что выходит в этот день, что уже вышло и есть ли тайтл в дневнике.
//!
//! Список считается заново тем же запросом, что собирал выпуск: за день появляется озвучка и меняется время эфира, и к вечеру сайт точнее поста.
use super::{
    catalog::{brief::TitleBrief, personal},
    channel_digest, channel_feed,
    diary::Status,
    providers::ProvidersConfig,
};
use crate::error::ApiError;
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgPool;
use std::collections::HashMap;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct DigestTitles {
    pub day: NaiveDate,
    /// В порядке эфира; тайтлы без точного времени — последними.
    pub titles: Vec<DigestTitle>,
}

/// Тайтл дня: несколько серий одного тайтла собраны вместе.
#[derive(Serialize, ToSchema)]
pub struct DigestTitle {
    pub title: TitleBrief,
    /// Серии этого дня по возрастанию (бывают дробными: 12.5).
    pub episodes: Vec<f64>,
    /// Время первого эфира; пусто — известен только день.
    pub at: Option<DateTime<Utc>>,
    /// Эфир уже прошёл.
    pub aired: bool,
    /// Хотя бы одна из этих серий уже есть с русской озвучкой.
    pub dub: bool,
    pub premiere: bool,
    pub finale: bool,
    /// Статус записи дневника; пусто — тайтла в дневнике нет.
    pub status: Option<Status>,
}

pub async fn get(
    db: &PgPool,
    cfg: &ProvidersConfig,
    channel: Option<i64>,
    user_id: i64,
    message_id: i32,
) -> Result<DigestTitles, ApiError> {
    let day: NaiveDate = sqlx::query_scalar(
        "select d.day from hub.channel_posts c join hub.channel_digest d on d.id=c.digest_id
         where c.channel=$1 and c.message_id=$2 and c.deleted_at is null and c.removal is null",
    )
    .bind(channel)
    .bind(message_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("digest is not in the channel".into()))?;
    let rows = channel_digest::schedule(&mut *db.acquire().await?, day).await?;
    let ids: Vec<i64> = rows.iter().map(|r| r.title_id).collect();
    let mut briefs = channel_feed::briefs(db, &ids).await?;
    let entries: Vec<(i64, String)> = sqlx::query_as(
        "select title_id,status from diary.entries where user_id=$1 and title_id=any($2)",
    )
    .bind(user_id)
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let entries: HashMap<i64, String> = entries.into_iter().collect();
    let mut titles: Vec<DigestTitle> = Vec::new();
    for r in rows {
        if let Some(t) = titles.iter_mut().find(|t| t.title.id == r.title_id) {
            t.episodes.push(r.episode);
            t.at = t.at.min(r.at).or(t.at).or(r.at);
            t.aired |= r.aired;
            t.dub |= r.dub;
            t.premiere |= r.episode == 1.0;
            t.finale |= r.finale;
        } else if let Some(title) = briefs.remove(&r.title_id) {
            titles.push(DigestTitle {
                title,
                episodes: vec![r.episode],
                at: r.at,
                aired: r.aired,
                dub: r.dub,
                premiere: r.episode == 1.0,
                finale: r.finale,
                status: entries.get(&r.title_id).and_then(|s| Status::parse(s)),
            });
        }
    }
    for t in &mut titles {
        t.episodes.sort_by(f64::total_cmp);
    }
    let names = titles.iter_mut().map(|t| &mut t.title).collect();
    personal::decorate_briefs(db, cfg, user_id, names).await?;
    Ok(DigestTitles { day, titles })
}
