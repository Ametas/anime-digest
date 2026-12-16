//! Проверка разметки владельцем: карточка тайтла с тегами модели, владелец отмечает неверные и пишет, чего не хватает. Неотмеченные теги при
//! сохранении считаются верными: так проверка идёт быстро (глазами по тегам), а точность считается по явным «неверно» и неявным «верно».

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::vocab::{self, Kind};
use anime_core::error::ApiError;

const DESCRIPTION_CHARS: usize = 600;
const MISSING_CHARS: usize = 500;
pub const MAX_PAGE: i64 = 50;

#[derive(Debug, Serialize, ToSchema)]
pub struct TagReviewTag {
    pub tag: String,
    pub ru: String,
    /// `flag` или `level`.
    pub kind: String,
    pub level: Option<i16>,
    pub confidence: Option<f32>,
    /// `text` — из описания и жанров, `memory` — по памяти модели.
    pub source: Option<String>,
    /// `ok`, `wrong` или `null` — ещё не проверено.
    pub verdict: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagReviewItem {
    pub title_id: i64,
    pub name: String,
    pub name_orig: String,
    pub year: Option<i32>,
    pub kind: Option<String>,
    pub genres: Vec<String>,
    pub description: Option<String>,
    /// Тайтл из дневника владельца.
    pub in_diary: bool,
    pub vibe: Option<String>,
    pub extra: Vec<String>,
    /// Модели не хватило данных: тегов нет.
    pub unknown: bool,
    pub error: Option<String>,
    pub tags: Vec<TagReviewTag>,
    pub reviewed: bool,
    pub missing: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagReviewPage {
    pub items: Vec<TagReviewItem>,
    pub total: i64,
    pub reviewed: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutTagReview {
    /// Теги, отмеченные неверными; остальные теги тайтла считаются верными.
    pub wrong: Vec<String>,
    /// Чего не хватает (до 500 знаков).
    pub missing: Option<String>,
}

#[derive(FromRow)]
struct Row {
    title_id: i64,
    name: String,
    name_orig: String,
    year: Option<i32>,
    kind: Option<String>,
    description: Option<String>,
    in_diary: bool,
    vibe: Option<String>,
    extra: Vec<String>,
    unknown: bool,
    error: Option<String>,
    reviewed: bool,
    missing: Option<String>,
    genres: Vec<String>,
}

#[derive(FromRow)]
struct TagRow {
    title_id: i64,
    tag: String,
    level: Option<i16>,
    confidence: Option<f32>,
    source: Option<String>,
    verdict: Option<String>,
}

async fn load(
    db: &PgPool,
    run_id: i64,
    only_unreviewed: bool,
    offset: i64,
    limit: i64,
    one: Option<i64>,
) -> Result<Vec<TagReviewItem>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(
        "select rt.title_id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, extract(year from t.aired_on)::int as year, t.kind, t.description,
                rt.in_diary, rt.vibe, rt.extra, rt.unknown, rt.error, (n.run_id is not null) as reviewed, n.missing,
                coalesce((select array_agg(g.name_ru order by g.id) from catalog.title_genres tg
                          join catalog.genres g on g.id = tg.genre_id and not g.is_adult where tg.title_id = t.id), '{}') as genres
         from catalog.tag_run_titles rt
         join catalog.titles t on t.id = rt.title_id
         left join catalog.tag_review_notes n on n.run_id = rt.run_id and n.title_id = rt.title_id
         where rt.run_id = $1 and (not $2 or n.run_id is null) and ($5::bigint is null or rt.title_id = $5)
         order by rt.in_diary desc, rt.title_id offset $3 limit $4",
    )
    .bind(run_id)
    .bind(only_unreviewed)
    .bind(offset)
    .bind(limit)
    .bind(one)
    .fetch_all(db)
    .await?;
    let ids: Vec<i64> = rows.iter().map(|r| r.title_id).collect();
    let tags: Vec<TagRow> = sqlx::query_as(
        "select t.title_id, t.tag, t.level, t.confidence, t.source, r.verdict
         from catalog.title_tags t
         left join catalog.tag_reviews r on r.run_id = t.run_id and r.title_id = t.title_id and r.tag = t.tag
         where t.run_id = $1 and t.title_id = any($2) order by t.title_id, t.confidence desc nulls last, t.tag",
    )
    .bind(run_id)
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut by_title: HashMap<i64, Vec<TagReviewTag>> = HashMap::new();
    for t in tags {
        let def = vocab::find(&t.tag);
        by_title.entry(t.title_id).or_default().push(TagReviewTag {
            ru: def.map_or_else(|| t.tag.clone(), |d| d.ru.to_string()),
            kind: if def.is_some_and(|d| d.kind == Kind::Level) {
                "level"
            } else {
                "flag"
            }
            .to_string(),
            tag: t.tag,
            level: t.level,
            confidence: t.confidence,
            source: t.source,
            verdict: t.verdict,
        });
    }
    Ok(rows
        .into_iter()
        .map(|r| TagReviewItem {
            tags: by_title.remove(&r.title_id).unwrap_or_default(),
            title_id: r.title_id,
            name: r.name,
            name_orig: r.name_orig,
            year: r.year,
            kind: r.kind,
            genres: r.genres,
            description: r
                .description
                .map(|d| d.chars().take(DESCRIPTION_CHARS).collect()),
            in_diary: r.in_diary,
            vibe: r.vibe,
            extra: r.extra,
            unknown: r.unknown,
            error: r.error,
            reviewed: r.reviewed,
            missing: r.missing,
        })
        .collect())
}

pub async fn page(
    db: &PgPool,
    run_id: i64,
    only_unreviewed: bool,
    offset: i64,
    limit: i64,
) -> Result<TagReviewPage, ApiError> {
    if !(1..=MAX_PAGE).contains(&limit) || offset < 0 {
        return Err(ApiError::invalid(format!(
            "limit must be 1..{MAX_PAGE} and offset not negative"
        )));
    }
    let (total, reviewed): (i64, i64) = sqlx::query_as(
        "select count(*), count(n.run_id) from catalog.tag_run_titles rt
         left join catalog.tag_review_notes n on n.run_id = rt.run_id and n.title_id = rt.title_id where rt.run_id = $1",
    )
    .bind(run_id)
    .fetch_one(db)
    .await?;
    Ok(TagReviewPage {
        items: load(db, run_id, only_unreviewed, offset, limit, None).await?,
        total,
        reviewed,
    })
}

/// Сохраняет проверку тайтла и возвращает его карточку.
pub async fn save(
    db: &PgPool,
    reviewer: i64,
    run_id: i64,
    title_id: i64,
    body: &PutTagReview,
) -> Result<TagReviewItem, ApiError> {
    let tags: Vec<String> = sqlx::query_scalar(
        "select tag from catalog.title_tags where run_id = $1 and title_id = $2",
    )
    .bind(run_id)
    .bind(title_id)
    .fetch_all(db)
    .await?;
    let exists: bool = sqlx::query_scalar(
        "select exists (select 1 from catalog.tag_run_titles where run_id = $1 and title_id = $2)",
    )
    .bind(run_id)
    .bind(title_id)
    .fetch_one(db)
    .await?;
    if !exists {
        return Err(ApiError::NotFound("the title is not in this run".into()));
    }
    let wrong: BTreeSet<&str> = body.wrong.iter().map(String::as_str).collect();
    if let Some(bad) = wrong.iter().find(|w| !tags.iter().any(|t| t == **w)) {
        return Err(ApiError::invalid(format!("the title has no tag {bad}")));
    }
    let missing = body
        .missing
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty());
    if missing.is_some_and(|m| m.chars().count() > MISSING_CHARS) {
        return Err(ApiError::invalid(format!(
            "missing must be at most {MISSING_CHARS} characters"
        )));
    }
    let mut tx = db.begin().await?;
    for tag in &tags {
        sqlx::query(
            "insert into catalog.tag_reviews (run_id, title_id, tag, verdict, reviewer) values ($1, $2, $3, $4, $5)
             on conflict (run_id, title_id, tag) do update set verdict = excluded.verdict, reviewer = excluded.reviewer, created_at = now()",
        )
        .bind(run_id)
        .bind(title_id)
        .bind(tag)
        .bind(if wrong.contains(tag.as_str()) { "wrong" } else { "ok" })
        .bind(reviewer)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "insert into catalog.tag_review_notes (run_id, title_id, missing, reviewer) values ($1, $2, $3, $4)
         on conflict (run_id, title_id) do update set missing = excluded.missing, reviewer = excluded.reviewer, created_at = now()",
    )
    .bind(run_id)
    .bind(title_id)
    .bind(missing)
    .bind(reviewer)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    load(db, run_id, false, 0, 1, Some(title_id))
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::NotFound("title not found".into()))
}
