//! Список дневника, сгруппированный по франшизам, и экран франшизы.
//!
//! Франшиза показывается одной строкой, если у пользователя в ней **две и больше** записи; одиночная запись остаётся обычной строкой.
//! Группа попадает во вкладку статуса, если в ней есть запись этого статуса; открыв группу, пользователь видит все свои записи франшизы.
//! Группировка считается при чтении по франшизам каталога, поэтому новый тайтл франшизы и старые записи объединяются сами.

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    Status,
    cursor::Cursor,
    entries::{self, Entry, ListFilter, MAX_PAGE, Sort},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{brief::TitleBrief, language, personal, slug::slug},
        providers::ProvidersConfig,
    },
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
    /// Средняя оценка пользователя по оценённым записям франшизы (все статусы, не только подходящие под фильтр), одна цифра после запятой;
    /// пусто, если ни одна запись не оценена.
    pub avg_rating: Option<f64>,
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

/// Тайтл франшизы каталога с отметкой дневника пользователя.
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseTitle {
    pub id: i64,
    pub name: String,
    /// Часть адреса страницы тайтла после id.
    pub slug: String,
    pub kind: Option<String>,
    pub year: Option<i32>,
    pub episodes_total: Option<i32>,
    pub poster_url: Option<String>,
    /// Статус записи пользователя; `null`, если тайтла нет в дневнике.
    pub status: Option<Status>,
    pub progress: Option<i32>,
    /// Побочная история по данным источника (`null` — не известно); наружу не отдаётся.
    #[serde(skip)]
    pub side: Option<bool>,
}

/// Экран франшизы: тайтлы каталога в порядке выхода с отметками дневника и записи пользователя.
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseView {
    pub id: i64,
    /// Название первого по выходу сезона.
    pub name: String,
    /// Все видимые тайтлы франшизы в каталоге в порядке выхода; `status` задан у тех, что в дневнике.
    pub titles: Vec<FranchiseTitle>,
    /// Записи пользователя в этой франшизе (те же тайтлы, что в `titles` со статусом) в порядке выхода.
    pub entries: Vec<Entry>,
    /// Сколько тайтлов показано (при `main_only` — основной истории и записей пользователя).
    pub titles_total: i64,
    /// Применён фильтр «только основная история»: из `titles` убраны побочные тайтлы, которых нет в дневнике.
    /// Фильтр не зависит от того, отвечает ли источник: признак хранится в каталоге.
    pub main_only: bool,
    /// Для части тайтлов признака от источника нет (источник со связями ещё не отвечал), они отнесены по виду: ТВ-сериал и фильм — основные.
    pub approximate: bool,
    /// Сколько побочных тайтлов каталога скрыто фильтром.
    pub hidden: i64,
    /// Слово адреса открытой страницы с порядком просмотра (`/anime/franchise/{page}`); поля нет — страницы у франшизы нет.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// Со скольких тайтлов (без клипов) у франшизы есть открытая страница: порядок двух частей понятен и так.
pub const PAGE_TITLES: usize = 3;

/// Клип или трейлер: частью истории не считается.
pub fn is_clip(kind: Option<&str>) -> bool {
    matches!(kind, Some("music" | "pv" | "cm"))
}

/// Слово адреса страницы с номером: франшизы (`name_orig` — оригинальное название основного тайтла) или похожих на тайтл. Находит страницу номер, слово — для читаемости.
pub fn page_slug(id: i64, name_orig: &str) -> String {
    match slug(name_orig).as_str() {
        "" => id.to_string(),
        word => format!("{id}-{word}"),
    }
}

#[derive(FromRow)]
struct GroupRow {
    gid: i64,
    fid: Option<i64>,
    total: i64,
    completed: i64,
    avg_rating: Option<f64>,
    #[allow(dead_code)]
    matched: i64,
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
    // условия видимости записи и первого тайтла франшизы: раздел аниме или манги; номер параметра с языком названий
    ($visible:expr, $first:expr, $lang:literal) => {
        concat!(
            "with base as (
        select e.title_id, e.updated_at, e.status, e.rating, ft.franchise_id,
               coalesce(ft.franchise_id, -e.title_id) as gid,
               ((($2::text is null) or e.status = $2)
               and ($6::bigint is null or exists (select 1 from catalog.title_genres tg where tg.title_id = e.title_id and tg.genre_id = $6))
               and ($7::smallint is null or e.rating = $7)
               and ", tracked_cond!("e.user_id", "e.title_id", "$8"), ") as matches,
               t.poster_url, ", title_name!("t", $lang), " as title_name
        from diary.entries e
        join catalog.titles t on t.id = e.title_id
        left join catalog.franchise_titles ft on ft.title_id = e.title_id
        where e.user_id = $1 and ",
            $visible,
            "
    ), grp as (
        select gid, max(franchise_id) as fid, count(*) as total,
               count(*) filter (where status = 'completed') as completed,
               round(avg(rating) filter (where rating is not null)::numeric, 1)::float8 as avg_rating,
               count(*) filter (where matches) as matched,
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
            select t2.id as first_title, ",
            title_name!("t2", $lang),
            " as first_name
            from catalog.franchise_titles f2 join catalog.titles t2 on t2.id = f2.title_id
            where g.fid is not null and g.total >= 2 and f2.franchise_id = g.fid
              and ",
            $first,
            "
            order by (case when t2.kind = 'tv' then 0 when t2.kind in ('movie', 'ova', 'ona') then 1 else 2 end),
                     t2.aired_on nulls last, t2.id limit 1
        ) f on true
    )"
        )
    };
}

pub(super) use groups_cte;

/// Название и постер строки-франшизы по предпочитаемому источнику пользователя: через ту же подмену, что у записей (по первому сезону).
pub(super) async fn personalize_groups(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    items: &mut [GroupedItem],
) -> Result<(), ApiError> {
    let mut briefs: Vec<TitleBrief> = Vec::new();
    for g in items.iter().filter_map(|i| i.franchise.as_ref()) {
        if let Some(first) = g.first_title {
            briefs.push(TitleBrief {
                poster_url: g.poster_url.clone(),
                ..TitleBrief::bare(first, g.name.clone())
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
    filter: ListFilter,
    sort: Sort,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<GroupedPage, ApiError> {
    filter.validate()?;
    let (status, genre, rating, tracked) =
        (filter.status, filter.genre, filter.rating, filter.tracked);
    let limit = limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_PAGE}")));
    }
    let cur = cursor.map(Cursor::decode).transpose()?;
    let lang = language::of_user(db, user_id).await?;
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
                groups_cte!(visible_media!("t", "$9"), visible_media!("t2", "$9"), "$10"),
                "
                 select gid, fid, total, completed, avg_rating, matched, last_at, rep_title, rep_poster, first_title, name,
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
            .bind(genre)
            .bind(rating)
            .bind(tracked)
            .bind(filter.media.as_str())
            .bind(&lang)
            .fetch_all(db)
            .await?
        }
        Sort::Name => {
            sqlx::query_as(concat!(
                groups_cte!(visible_media!("t", "$9"), visible_media!("t2", "$9"), "$10"),
                "
                 select gid, fid, total, completed, avg_rating, matched, last_at, rep_title, rep_poster, first_title, name, lower(name) as sort_key
                 from named
                 where ($3::text is null or (lower(name), gid) > ($3, $4))
                 order by lower(name), gid limit $5"
            ))
            .bind(user_id)
            .bind(status)
            .bind(cur.as_ref().map(|c| c.k.clone()))
            .bind(cur.as_ref().map(|c| c.id))
            .bind(limit + 1)
            .bind(genre)
            .bind(rating)
            .bind(tracked)
            .bind(filter.media.as_str())
            .bind(&lang)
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
            Cursor { k, id: r.gid }.encode()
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
                        avg_rating: r.avg_rating,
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

/// Место вида тайтла при выборе основного тайтла франшизы (по нему называется франшиза): ТВ-сериал, затем фильм/OVA/ONA, затем остальное
/// (спешлы, клипы, саундтреки не должны давать имя франшизе, даже если вышли раньше).
pub fn primary_rank(kind: Option<&str>) -> u8 {
    match kind {
        Some("tv") => 0,
        Some("movie" | "ova" | "ona") => 1,
        _ => 2,
    }
}

#[derive(FromRow)]
struct TitleRow {
    id: i64,
    name: String,
    name_orig: String,
    kind: Option<String>,
    year: Option<i32>,
    episodes_total: Option<i32>,
    poster_url: Option<String>,
    status: Option<Status>,
    progress: Option<i32>,
}

impl FranchiseView {
    /// Подтянуть из каталога признак «побочная история» у тайтлов франшизы.
    pub async fn load_side_flags(&mut self, db: &PgPool) -> Result<(), ApiError> {
        let rows: Vec<(i64, Option<bool>)> = sqlx::query_as(
            "select title_id, side_story from catalog.franchise_titles where franchise_id = $1",
        )
        .bind(self.id)
        .fetch_all(db)
        .await?;
        for t in &mut self.titles {
            t.side = rows
                .iter()
                .find(|(id, _)| *id == t.id)
                .and_then(|(_, s)| *s);
        }
        Ok(())
    }

    /// У каких-то тайтлов признака ещё нет.
    pub fn has_unknown_side(&self) -> bool {
        self.titles.iter().any(|t| t.side.is_none())
    }

    /// Оставить основную историю: побочные скрываются, кроме тех, что уже в дневнике (свои записи не прячем). Без признака от источника тайтл
    /// считается основным, если он ТВ-сериал или фильм; тогда `approximate`.
    pub fn keep_main(&mut self) {
        let before = self.titles.len();
        self.approximate = self.titles.iter().any(|t| t.side.is_none());
        self.titles.retain(|t| {
            t.status.is_some()
                || !crate::services::providers::story::is_side(t.side, t.kind.as_deref())
        });
        self.hidden = (before - self.titles.len()) as i64;
        self.titles_total = self.titles.len() as i64;
        self.main_only = true;
    }
}

/// Экран франшизы пользователя: все видимые тайтлы франшизы в каталоге в порядке выхода с отметками дневника и записи пользователя.
/// `404`, если франшизы нет или в ней нет видимых тайтлов. У пользователя записей в ней может не быть (экран открывают и из карточки тайтла).
pub async fn view(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    franchise_id: i64,
) -> Result<FranchiseView, ApiError> {
    let rows: Vec<TitleRow> = sqlx::query_as(concat!(
        "select t.id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind, extract(year from t.aired_on)::int as year,
                t.episodes_total, t.poster_url, e.status, e.progress
         from catalog.franchise_titles ft
         join catalog.titles t on t.id = ft.title_id
         left join diary.entries e on e.user_id = $2 and e.title_id = t.id
         where ft.franchise_id = $1 and ",
        visible!("t"),
        "
         order by t.aired_on nulls last, t.id"
    ))
    .bind(franchise_id)
    .bind(user_id)
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Err(ApiError::NotFound("franchise not found".into()));
    }
    let mut entries = entries::franchise_entries(db, user_id, franchise_id).await?;
    // названия тайтлов и записей — по предпочитаемому источнику пользователя (одной подменой на оба списка)
    let mut briefs: Vec<TitleBrief> = rows
        .iter()
        .map(|r| TitleBrief::bare(r.id, r.name.clone()))
        .collect();
    personal::decorate_briefs(db, cfg, user_id, briefs.iter_mut().collect()).await?;
    personal::decorate_briefs(
        db,
        cfg,
        user_id,
        entries.iter_mut().map(|e| &mut e.title).collect(),
    )
    .await?;
    // основной тайтл: первый ТВ-сериал, иначе первый фильм/OVA/ONA, иначе самый ранний (тайтлы идут в порядке выхода)
    let primary = (0..rows.len())
        .min_by_key(|i| (primary_rank(rows[*i].kind.as_deref()), *i))
        .unwrap_or(0);
    let parts = rows.iter().filter(|r| !is_clip(r.kind.as_deref())).count();
    let page = (parts >= PAGE_TITLES).then(|| page_slug(franchise_id, &rows[primary].name_orig));
    let titles: Vec<FranchiseTitle> = rows
        .into_iter()
        .zip(briefs)
        .map(|(r, b)| FranchiseTitle {
            id: r.id,
            name: b.name,
            slug: slug(&r.name_orig),
            kind: r.kind,
            year: r.year,
            episodes_total: r.episodes_total,
            poster_url: r.poster_url,
            status: r.status,
            progress: r.progress,
            side: None,
        })
        .collect();
    Ok(FranchiseView {
        id: franchise_id,
        // название франшизы — у основного тайтла (первый ТВ-сериал; не клип или саундтрек, вышедший раньше)
        name: titles[primary].name.clone(),
        titles_total: titles.len() as i64,
        titles,
        entries,
        main_only: false,
        approximate: false,
        hidden: 0,
        page,
    })
}
