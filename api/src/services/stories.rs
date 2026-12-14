//! Истории сайта. Новость ссылается на тот же набор слайдов, отдельной копии текста нет.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::{IntoParams, ToSchema};

use super::events;
use crate::error::ApiError;

#[derive(Debug, Deserialize, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum StoryStatus {
    Draft,
    Published,
    Archived,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SlideLayout {
    Cover,
    Text,
    Highlight,
    Achievements,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StorySlide {
    pub layout: SlideLayout,
    /// Обычный текст без разметки, до 120 символов.
    pub title: String,
    /// До 800 символов.
    pub text: Option<String>,
    /// Путь к изображению сайта в /stories/ (png, jpg, webp или avif).
    pub image: Option<String>,
    /// Крупное значение для highlight, например «624».
    pub value: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutStory {
    /// 0 при создании, иначе текущая версия из админки.
    pub revision: i64,
    pub status: StoryStatus,
    pub in_news: bool,
    /// До 120 символов.
    pub title: String,
    /// Анонс до 320 символов.
    pub summary: String,
    /// От 1 до 30 слайдов в порядке показа.
    pub slides: Vec<StorySlide>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct StoryCard {
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub in_news: bool,
    pub status: StoryStatus,
    pub revision: i64,
    pub published_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Story {
    #[sqlx(flatten)]
    pub card: StoryCard,
    #[sqlx(json)]
    pub slides: Vec<StorySlide>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StoryQuery {
    /// 1..=50, по умолчанию 20.
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StoryPage {
    pub items: Vec<StoryCard>,
    pub next_offset: Option<i64>,
}

pub enum Feed {
    Admin,
    Stories,
    News,
}

pub async fn list(db: &PgPool, feed: Feed, q: StoryQuery) -> Result<StoryPage, ApiError> {
    let limit = q.limit.unwrap_or(20);
    let offset = q.offset.unwrap_or_default();
    if !(1..=50).contains(&limit) || !(0..=i64::MAX - limit).contains(&offset) {
        return Err(ApiError::invalid("invalid limit or offset"));
    }
    let mut items = sqlx::query_as(
        "select slug, title, summary, in_news, status, revision, published_at, updated_at
         from hub.site_stories
         where ($1 or status = 'published') and (not $2 or in_news)
         order by case when $1 then updated_at else published_at end desc, slug
         limit $3 offset $4",
    )
    .bind(matches!(feed, Feed::Admin))
    .bind(matches!(feed, Feed::News))
    .bind(limit + 1)
    .bind(offset)
    .fetch_all(db)
    .await?;
    let next_offset = (items.len() > limit as usize).then_some(offset + limit);
    items.truncate(limit as usize);
    Ok(StoryPage { items, next_offset })
}

pub async fn get(db: &PgPool, slug: &str, admin: bool) -> Result<Story, ApiError> {
    sqlx::query_as(
        "select * from hub.site_stories where slug = $1 and ($2 or status = 'published')",
    )
    .bind(slug)
    .bind(admin)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("story not found".into()))
}

fn valid_image(path: &str) -> bool {
    path.len() <= 240
        && path.starts_with("/stories/")
        && !path.contains("..")
        && !path.contains("//")
        && path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/_-.".contains(&c))
        && [".jpg", ".png", ".webp", ".avif"]
            .iter()
            .any(|ext| path.ends_with(ext))
}

fn validate(slug: &str, body: &PutStory) -> Result<(), ApiError> {
    if !(1..=64).contains(&slug.len())
        || !slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || body.revision < 0
    {
        return Err(ApiError::invalid("invalid slug or revision"));
    }
    let valid = |s: &str, max| {
        !s.trim().is_empty() && s.chars().count() <= max && !s.contains(['<', '>', '\0'])
    };
    if !valid(&body.title, 120)
        || !valid(&body.summary, 320)
        || !(1..=30).contains(&body.slides.len())
    {
        return Err(ApiError::invalid("invalid title, summary or slide count"));
    }
    for slide in &body.slides {
        if !valid(&slide.title, 120)
            || slide.text.as_ref().is_some_and(|s| !valid(s, 800))
            || slide.image.as_ref().is_some_and(|s| !valid_image(s))
            || slide.value.as_ref().is_some_and(|s| !valid(s, 32))
            || matches!(slide.layout, SlideLayout::Highlight) != slide.value.is_some()
        {
            return Err(ApiError::invalid(
                "invalid slide content, image or highlight value",
            ));
        }
    }
    Ok(())
}

pub async fn put(db: &PgPool, actor: &str, slug: &str, body: PutStory) -> Result<Story, ApiError> {
    validate(slug, &body)?;
    let mut tx = db.begin().await?;
    let before: Option<StoryCard> =
        sqlx::query_as("select * from hub.site_stories where slug=$1 for update")
            .bind(slug)
            .fetch_optional(&mut *tx)
            .await?;
    if before.as_ref().map_or(0, |c| c.revision) != body.revision {
        return Err(ApiError::Conflict("story revision mismatch".into()));
    }
    let story: Story = sqlx::query_as(
        "insert into hub.site_stories (slug,title,summary,in_news,status,slides,published_at)
         values ($1,$2,$3,$4,$5,$6,case when $5='published' then now() end)
         on conflict (slug) do update set
           title=$2,summary=$3,in_news=$4,status=$5,slides=$6,updated_at=now(),
           revision=site_stories.revision+1,
           published_at=case when $5='published' then coalesce(site_stories.published_at,now()) end
         where site_stories.revision=$7 returning *",
    )
    .bind(slug)
    .bind(&body.title)
    .bind(&body.summary)
    .bind(body.in_news)
    .bind(&body.status)
    .bind(sqlx::types::Json(body.slides))
    .bind(body.revision)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::Conflict("story revision mismatch".into()))?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "site.story.put",
        "site_story",
        slug,
        before.map(|c| serde_json::json!(c)),
        Some(serde_json::json!(story.card)),
    )
    .await?;
    tx.commit().await?;
    Ok(story)
}
