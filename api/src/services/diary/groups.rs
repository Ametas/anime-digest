//! Список дневника, сгруппированный по франшизам, и экран франшизы.
//!
//! Франшиза показывается одной строкой, если у пользователя в ней **две и больше** записи; одиночная запись остаётся обычной строкой.
//! Группа попадает во вкладку статуса, если в ней есть запись этого статуса; открыв группу, пользователь видит все свои записи франшизы.
//! Группировка считается при чтении по франшизам каталога, поэтому новый тайтл франшизы и старые записи объединяются сами.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    Status,
    entries::{self, Entry, MAX_PAGE, Sort},
};
use crate::{
    error::ApiError,
    services::{catalog::personal, diary::entries::TitleBrief, providers::ProvidersConfig},
};

const DEFAULT_PAGE: i64 = 8;

/// Франшиза в списке: несколько записей пользователя одной франшизы каталога.
#[derive(Debug, Serialize, ToSchema)]
pub struct DiaryFranchise {
    /// Идентификатор франшизы каталога.
    pub id: i64,
    /// Название — у первого по выходу сезона франшизы в каталоге.
    pub name: String,
    /// Сколько записей пользователя в этой франшизе (все статусы).
    pub entries_count: i64,
    /// Из них завершено.
    pub completed_count: i64,
    /// Когда менялась последняя из записей, подходящих под фильтр списка.
    pub updated_at: DateTime<Utc>,
    pub poster_url: Option<String>,
    /// Первый по выходу сезон франшизы в каталоге (по нему подбирается название); служебное поле.
    #[serde(skip)]
    pub first_title: Option<i64>,
}

/// Строка сгруппированного списка: либо запись, либо франшиза (ровно одно из полей).
#[derive(Debug, Serialize, ToSchema)]
pub struct GroupedItem {
    pub entry: Option<Entry>,
    pub franchise: Option<DiaryFranchise>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GroupedPage {
    pub items: Vec<GroupedItem>,
    /// Курсор следующей страницы; пусто на последней. Непрозрачная строка: передавайте как есть.
    pub next_cursor: Option<String>,
}

/// Экран франшизы: все записи пользователя в ней в порядке выхода.
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseView {
    pub id: i64,
    pub name: String,
    pub entries: Vec<Entry>,
    /// Сколько видимых тайтлов во франшизе каталога (записей пользователя может быть меньше).
    pub titles_total: i64,
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    k: String,
    id: i64,
}

fn encode_cursor(c: &Cursor) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(c).unwrap_or_default())
}

fn decode_cursor(s: &str) -> Result<Cursor, ApiError> {
    URL_SAFE_NO_PAD
        .decode(s)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or_else(|| ApiError::invalid("invalid cursor"))
}

#[derive(FromRow)]
struct GroupRow {
    gid: i64,
    fid: Option<i64>,
    total: i64,
    completed: i64,
    last_at: DateTime<Utc>,
    rep_title: i64,
    rep_poster: Option<String>,
    first_title: Option<i64>,
    name: String,
    sort_key: String,
}

/// Группы пользователя: одна строка на франшизу (если в ней 2+ записей) или на одиночную запись. Идентификатор группы: id франшизы
/// у франшиз, `-id тайтла` у одиночных записей (не пересекаются).
macro_rules! groups_cte {
    () => {
        "with base as (
        select e.title_id, e.updated_at, e.status, ft.franchise_id,
               coalesce(ft.franchise_id, -e.title_id) as gid,
               (($2::text is null) or e.status = $2) as matches,
               t.poster_url, coalesce(t.name_ru, t.name_orig) as title_name
        from diary.entries e
        join catalog.titles t on t.id = e.title_id
        left join catalog.franchise_titles ft on ft.title_id = e.title_id
        where e.user_id = $1 and (not t.is_adult and not t.is_hidden and t.synced_at is not null)
    ), grp as (
        select gid, max(franchise_id) as fid, count(*) as total,
               count(*) filter (where status = 'completed') as completed,
               max(updated_at) filter (where matches) as last_at,
               (array_agg(title_id order by updated_at desc, title_id desc) filter (where matches))[1] as rep_title,
               (array_agg(poster_url order by updated_at desc, title_id desc) filter (where matches))[1] as rep_poster,
               (array_agg(title_name order by updated_at desc, title_id desc) filter (where matches))[1] as rep_name
        from base group by gid having bool_or(matches)
    ), named as (
        select g.*, f.first_title,
               case when f.first_title is not null then f.first_name else g.rep_name end as name
        from grp g
        left join lateral (
            select t2.id as first_title, coalesce(t2.name_ru, t2.name_orig) as first_name
            from catalog.franchise_titles f2 join catalog.titles t2 on t2.id = f2.title_id
            where g.fid is not null and g.total >= 2 and f2.franchise_id = g.fid
              and (not t2.is_adult and not t2.is_hidden and t2.synced_at is not null)
            order by t2.aired_on nulls last, t2.id limit 1
        ) f on true
    )"
    };
}

/// Название и постер строки-франшизы по предпочитаемому источнику пользователя: через ту же подмену, что у записей (по первому сезону).
async fn personalize_groups(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    items: &mut [GroupedItem],
) -> Result<(), ApiError> {
    let mut briefs: Vec<TitleBrief> = Vec::new();
    for g in items.iter().filter_map(|i| i.franchise.as_ref()) {
        if let Some(first) = g.first_title {
            briefs.push(TitleBrief {
                id: first,
                name: g.name.clone(),
                name_orig: String::new(),
                kind: None,
                year: None,
                release_status: String::new(),
                episodes_total: None,
                episodes_aired: 0,
                score: None,
                poster_url: g.poster_url.clone(),
                sources: Vec::new(),
            });
        }
    }
    personal::decorate_briefs(db, cfg, user_id, briefs.iter_mut().collect()).await?;
    for g in items.iter_mut().filter_map(|i| i.franchise.as_mut()) {
        if let Some(b) = g
            .first_title
            .and_then(|f| briefs.iter().find(|b| b.id == f))
        {
            g.name = b.name.clone();
            g.poster_url = b.poster_url.clone();
        }
    }
    Ok(())
}

pub async fn list(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    status: Option<Status>,
    sort: Sort,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<GroupedPage, ApiError> {
    let limit = limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_PAGE}")));
    }
    let cur = cursor.map(decode_cursor).transpose()?;
    let rows: Vec<GroupRow> = match sort {
        Sort::Recent => {
            let ts: Option<DateTime<Utc>> = match &cur {
                Some(c) => Some(
                    DateTime::parse_from_rfc3339(&c.k)
                        .map_err(|_| ApiError::invalid("invalid cursor"))?
                        .with_timezone(&Utc),
                ),
                None => None,
            };
            sqlx::query_as(concat!(
                groups_cte!(),
                "
                 select gid, fid, total, completed, last_at, rep_title, rep_poster, first_title, name,
                        to_char(last_at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') as sort_key
                 from named
                 where ($3::timestamptz is null or (last_at, gid) < ($3, $4))
                 order by last_at desc, gid desc limit $5"
            ))
            .bind(user_id)
            .bind(status)
            .bind(ts)
            .bind(cur.as_ref().map(|c| c.id))
            .bind(limit + 1)
            .fetch_all(db)
            .await?
        }
        Sort::Name => {
            sqlx::query_as(concat!(
                groups_cte!(),
                "
                 select gid, fid, total, completed, last_at, rep_title, rep_poster, first_title, name, lower(name) as sort_key
                 from named
                 where ($3::text is null or (lower(name), gid) > ($3, $4))
                 order by lower(name), gid limit $5"
            ))
            .bind(user_id)
            .bind(status)
            .bind(cur.as_ref().map(|c| c.k.clone()))
            .bind(cur.as_ref().map(|c| c.id))
            .bind(limit + 1)
            .fetch_all(db)
            .await?
        }
    };
    let more = rows.len() as i64 > limit;
    let page: Vec<GroupRow> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if more {
        page.last().map(|r| {
            let k = match sort {
                Sort::Recent => r.last_at.to_rfc3339_opts(SecondsFormat::Micros, true),
                Sort::Name => r.sort_key.clone(),
            };
            encode_cursor(&Cursor { k, id: r.gid })
        })
    } else {
        None
    };
    // одиночные записи и группы из одной записи — обычные строки: их записи читаются одним запросом
    let singles: Vec<i64> = page
        .iter()
        .filter(|r| !(r.fid.is_some() && r.total >= 2))
        .map(|r| r.rep_title)
        .collect();
    let mut entries = entries::entries_by_titles(db, user_id, &singles).await?;
    let items = page
        .into_iter()
        .filter_map(|r| {
            if r.fid.is_some() && r.total >= 2 {
                Some(GroupedItem {
                    entry: None,
                    franchise: Some(DiaryFranchise {
                        id: r.fid.unwrap_or_default(),
                        name: r.name,
                        entries_count: r.total,
                        completed_count: r.completed,
                        updated_at: r.last_at,
                        poster_url: r.rep_poster,
                        first_title: r.first_title,
                    }),
                })
            } else {
                let pos = entries.iter().position(|e| e.title.id == r.rep_title)?;
                Some(GroupedItem {
                    entry: Some(entries.remove(pos)),
                    franchise: None,
                })
            }
        })
        .collect();
    let mut items: Vec<GroupedItem> = items;
    {
        let mut briefs: Vec<&mut TitleBrief> = items
            .iter_mut()
            .filter_map(|i| i.entry.as_mut().map(|e| &mut e.title))
            .collect();
        personal::decorate_briefs(db, cfg, user_id, std::mem::take(&mut briefs)).await?;
    }
    personalize_groups(db, cfg, user_id, &mut items).await?;
    Ok(GroupedPage { items, next_cursor })
}

/// Экран франшизы пользователя. `404`, если франшизы нет или у пользователя в ней нет видимых записей.
pub async fn view(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    franchise_id: i64,
) -> Result<FranchiseView, ApiError> {
    let mut entries = entries::franchise_entries(db, user_id, franchise_id).await?;
    if entries.is_empty() {
        return Err(ApiError::NotFound("franchise not found".into()));
    }
    let (first, name, titles_total): (Option<i64>, Option<String>, i64) = sqlx::query_as(
        "select (select t2.id
                 from catalog.franchise_titles f2 join catalog.titles t2 on t2.id = f2.title_id
                 where f2.franchise_id = $1 and (not t2.is_adult and not t2.is_hidden and t2.synced_at is not null)
                 order by t2.aired_on nulls last, t2.id limit 1),
                (select coalesce(t2.name_ru, t2.name_orig)
                 from catalog.franchise_titles f2 join catalog.titles t2 on t2.id = f2.title_id
                 where f2.franchise_id = $1 and (not t2.is_adult and not t2.is_hidden and t2.synced_at is not null)
                 order by t2.aired_on nulls last, t2.id limit 1),
                (select count(*) from catalog.franchise_titles f3 join catalog.titles t3 on t3.id = f3.title_id
                 where f3.franchise_id = $1 and (not t3.is_adult and not t3.is_hidden and t3.synced_at is not null))",
    )
    .bind(franchise_id)
    .fetch_one(db)
    .await?;
    let mut name = name.unwrap_or_else(|| entries[0].title.name.clone());
    personal::decorate_briefs(
        db,
        cfg,
        user_id,
        entries.iter_mut().map(|e| &mut e.title).collect(),
    )
    .await?;
    // название франшизы — у первого сезона: если он среди записей, берём уже подставленное предпочитаемым источником
    if let Some(e) = first.and_then(|f| entries.iter().find(|e| e.title.id == f)) {
        name = e.title.name.clone();
    }
    Ok(FranchiseView {
        id: franchise_id,
        name,
        entries,
        titles_total,
    })
}
