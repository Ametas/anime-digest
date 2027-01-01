//! Просмотр текстов владельцем: правка, одобрение, отказ. На сайт попадает только одобренное.

use anime_mascots::{Mascot, opinion};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};

use super::{OpinionStatus, mascot, source, voice::OpinionVoice};
use crate::{
    error::ApiError,
    services::{catalog::slug::slug, providers::MediaType},
};

/// Длина текста, знаков; столько же разрешает база.
pub const MAX_CHARS: usize = 1000;
const MAX_PAGE: i64 = 200;

/// Какие тексты показать.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OpinionFilter {
    pub status: OpinionStatus,
    /// Только один язык (`ru` или `en`).
    pub lang: Option<String>,
    /// Только с замечаниями проверки (`true`) или только без них (`false`).
    pub flagged: Option<bool>,
    /// До 200, без значения 20.
    pub limit: Option<i64>,
}

/// Текст и то, что нужно для решения: название и описание, по которому он написан.
#[derive(Debug, Serialize, ToSchema)]
pub struct OpinionItem {
    pub title_id: i64,
    pub lang: String,
    pub name: String,
    pub slug: String,
    pub media_type: MediaType,
    pub year: Option<i32>,
    pub description: Option<String>,
    /// Кто написал этот текст.
    pub mascot: Mascot,
    /// Кто говорит о тайтле сейчас: после смены маскота отличается от автора, пока текст не переписан. Пусто — ещё не выбирали.
    pub voice: Option<OpinionVoice>,
    pub text: String,
    pub status: OpinionStatus,
    /// Замечания проверки; пусто — чисто.
    pub notes: Vec<String>,
    pub updated_at: DateTime<Utc>,
}

/// Тексты, популярные тайтлы сначала.
#[derive(Debug, Serialize, ToSchema)]
pub struct OpinionList {
    pub items: Vec<OpinionItem>,
    pub total: i64,
}

/// Решение владельца. Текст уходит целиком, даже если не менялся.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutOpinion {
    /// До 1000 знаков, одним абзацем.
    pub text: String,
    pub status: OpinionStatus,
}

#[derive(sqlx::FromRow)]
struct Row {
    title_id: i64,
    lang: String,
    name: String,
    name_orig: String,
    media_type: String,
    year: Option<i32>,
    description: Option<String>,
    mascot: String,
    voice: Option<String>,
    reason: Option<String>,
    manual: Option<bool>,
    text: String,
    status: OpinionStatus,
    notes: Vec<String>,
    updated_at: DateTime<Utc>,
}

impl From<Row> for OpinionItem {
    fn from(r: Row) -> Self {
        Self {
            title_id: r.title_id,
            slug: slug(&r.name_orig),
            lang: r.lang,
            name: r.name,
            media_type: MediaType::from_column(&r.media_type),
            year: r.year,
            description: r.description,
            mascot: mascot(&r.mascot),
            voice: r.voice.map(|key| OpinionVoice {
                mascot: mascot(&key),
                reason: r.reason,
                manual: r.manual.unwrap_or_default(),
            }),
            text: r.text,
            status: r.status,
            notes: r.notes,
            updated_at: r.updated_at,
        }
    }
}

macro_rules! item_sql {
    ($filter:literal) => {
        concat!(
            "select o.title_id, o.lang, ",
            title_name!("t", "o.lang"),
            " as name, t.name_orig, t.media_type, extract(year from t.aired_on)::int as year,
                case when o.lang = 'ru' then t.description
                     else (select x.description from catalog.title_texts x where x.title_id = t.id and x.lang = o.lang) end as description,
                o.mascot, v.mascot as voice, v.reason, v.manual, o.text, o.status, o.notes, o.updated_at
             from catalog.mascot_opinions o join catalog.titles t on t.id = o.title_id
             left join catalog.opinion_voices v on v.title_id = o.title_id where ",
            $filter
        )
    };
}

/// Сколько текстов в каждом состоянии: черновики, из них с замечаниями, на сайте, отклонённые.
pub async fn counts(db: &PgPool) -> Result<(i64, i64, i64, i64), ApiError> {
    Ok(sqlx::query_as(
        "select count(*) filter (where status = 'draft'), count(*) filter (where status = 'draft' and notes <> '{}'),
                count(*) filter (where status = 'approved'), count(*) filter (where status = 'rejected') from catalog.mascot_opinions",
    )
    .fetch_one(db)
    .await?)
}

pub async fn list(db: &PgPool, f: &OpinionFilter) -> Result<OpinionList, ApiError> {
    let limit = f.limit.unwrap_or(20).clamp(1, MAX_PAGE);
    let rows: Vec<Row> = sqlx::query_as(item_sql!(
        "o.status = $1 and ($2::text is null or o.lang = $2) and ($3::bool is null or (o.notes <> '{}') = $3)
         order by t.members desc nulls last, o.title_id, o.lang desc limit $4"
    ))
    .bind(f.status)
    .bind(&f.lang)
    .bind(f.flagged)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let total = sqlx::query_scalar(
        "select count(*) from catalog.mascot_opinions o
         where o.status = $1 and ($2::text is null or o.lang = $2) and ($3::bool is null or (o.notes <> '{}') = $3)",
    )
    .bind(f.status)
    .bind(&f.lang)
    .bind(f.flagged)
    .fetch_one(db)
    .await?;
    Ok(OpinionList {
        items: rows.into_iter().map(Into::into).collect(),
        total,
    })
}

/// Сохраняет текст и решение; замечания считаем заново по новому тексту.
pub async fn save(
    db: &PgPool,
    title_id: i64,
    lang: &str,
    body: &PutOpinion,
) -> Result<OpinionItem, ApiError> {
    let text = opinion::clean(&body.text);
    if text.is_empty() || text.chars().count() > MAX_CHARS {
        return Err(ApiError::invalid(format!(
            "text must be 1..{MAX_CHARS} characters"
        )));
    }
    let missing = || ApiError::NotFound("there is no such text".into());
    let who: String = sqlx::query_scalar(
        "select mascot from catalog.mascot_opinions where title_id = $1 and lang = $2",
    )
    .bind(title_id)
    .bind(lang)
    .fetch_optional(db)
    .await?
    .ok_or_else(missing)?;
    let card = source::load(db, title_id, lang)
        .await?
        .map(|s| s.card)
        .unwrap_or_default();
    let notes = opinion::notes(mascot(&who), lang != "ru", &text, &card);
    sqlx::query(
        "update catalog.mascot_opinions set text = $3, status = $4, notes = $5, updated_at = now() where title_id = $1 and lang = $2",
    )
    .bind(title_id)
    .bind(lang)
    .bind(&text)
    .bind(body.status)
    .bind(&notes)
    .execute(db)
    .await?;
    let row: Row = sqlx::query_as(item_sql!("o.title_id = $1 and o.lang = $2"))
        .bind(title_id)
        .bind(lang)
        .fetch_optional(db)
        .await?
        .ok_or_else(missing)?;
    Ok(row.into())
}

/// Одобряет все черновики без замечаний; сколько их было.
pub async fn approve_clean(db: &PgPool) -> Result<u64, ApiError> {
    Ok(sqlx::query(
        "update catalog.mascot_opinions set status = 'approved', updated_at = now() where status = 'draft' and notes = '{}'",
    )
    .execute(db)
    .await?
    .rows_affected())
}
