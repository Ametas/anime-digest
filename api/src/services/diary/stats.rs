//! Статистика дневника: один агрегирующий запрос по записям и один по жанрам (плюс один по журналу за год).
//! Считается в БД, а не перебором записей в коде. Время просмотра — оценка: серии × длительность серии из каталога
//! (там, где длительность неизвестна, не учитывается).
//!
//! Периоды: `all` — все записи; `year` — записи, по которым за последние 365 дней было действие в журнале `diary.events`
//! (импортированный список сам по себе не считается действием), а серии и минуты берутся из журнала за этот период.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::entries::StatusCounts;
use crate::{
    error::ApiError,
    services::{catalog::language, providers::MediaType},
};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    /// За всё время.
    All,
    /// За последние 365 дней (по журналу).
    Year,
    /// За последние 30 дней (по журналу).
    Month,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GenreCount {
    /// Идентификатор жанра каталога: по нему открывается список дневника с фильтром `genre_id`.
    pub id: i64,
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Stats {
    pub period: Period,
    /// Тайтлов в выборке периода.
    pub total: i64,
    pub by_status: StatusCounts,
    /// Просмотрено серий; у манги — прочитано глав.
    pub episodes: i64,
    /// Прочитано томов; только у манги, у аниме поля нет.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volumes: Option<i64>,
    /// Примерное время просмотра, минут. Всегда оценка: длительность серии берётся из каталога. У манги всегда ноль: сколько читают главу, источники не знают.
    pub minutes: i64,
    /// Всегда `true`: время считается приблизительно.
    pub minutes_is_estimate: bool,
    /// Средняя оценка; пусто, если оценок нет.
    pub avg_rating: Option<f64>,
    /// Сколько оценок 1..10: десять чисел, индекс 0 — оценка 1.
    pub rating_distribution: Vec<i64>,
    /// Любимые жанры: чаще всего среди начатых тайтлов (без `planned`), не больше пяти.
    pub top_genres: Vec<GenreCount>,
    /// Динамика по месяцам (от старого к новому, месяцы без событий — нули): с месяца создания аккаунта, не больше последних 12; не зависит от выбранного периода.
    pub by_month: Vec<MonthPoint>,
}

/// Точка динамики: сколько серий отмечено и сколько тайтлов завершено за календарный месяц (UTC) по журналу дневника.
#[derive(Debug, Serialize, ToSchema)]
pub struct MonthPoint {
    /// `YYYY-MM`.
    pub month: String,
    pub episodes: i64,
    pub completed: i64,
}

/// Сколько серий (у манги — глав) отметило событие журнала `ev` (аргумент — псевдоним `diary.events`): при добавлении — стартовый прогресс, при
/// изменении — разница. Второй аргумент — чем отмечено: `progress` (по умолчанию) или `volumes` (тома манги).
/// Единственное место этого правила: динамика по месяцам, серии за период и активность по дням считаются одним выражением.
macro_rules! episode_delta {
    ($ev:literal) => {
        episode_delta!($ev, "progress")
    };
    ($ev:literal, $counter:literal) => {
        concat!(
            "case ",
            $ev,
            ".kind
                when 'added' then coalesce((",
            $ev,
            ".payload->>'",
            $counter,
            "')::int, 0)
                when '",
            $counter,
            "' then greatest(0, (",
            $ev,
            ".payload->>'to')::int - (",
            $ev,
            ".payload->>'from')::int)
                else 0 end"
        )
    };
}

/// Условие «событие — действие пользователя»: добавление записи при импорте списка действием не считается.
macro_rules! not_imported {
    ($ev:literal) => {
        concat!(
            "not (",
            $ev,
            ".kind = 'added' and coalesce((",
            $ev,
            ".payload->>'imported')::boolean, false))"
        )
    };
}

pub(super) use {episode_delta, not_imported};

/// Выборка записей периода (`$1` — пользователь, `$2` — начало периода или NULL, `$3` — раздел). Видимость тайтла — общий предикат.
macro_rules! base_cte {
    () => {
        concat!(
            "with base as (
                select e.title_id, e.status, ", read_progress!("e"), " as progress, e.progress_volumes, e.rating, t.duration_min
                from diary.entries e join catalog.titles t on t.id = e.title_id
                where e.user_id = $1 and ",
            visible_media!("t", "$3"),
            " and ($2::timestamptz is null or exists (
                    select 1 from diary.events ev
                    where ev.user_id = e.user_id and ev.title_id = e.title_id and ev.created_at >= $2
                      and ", not_imported!("ev"), "))
            )"
        )
    };
}

#[derive(FromRow)]
pub(super) struct Agg {
    total: i64,
    planned: i64,
    watching: i64,
    pub(super) completed: i64,
    on_hold: i64,
    dropped: i64,
    episodes: i64,
    volumes: i64,
    minutes: i64,
    avg_rating: Option<f64>,
    r1: i64,
    r2: i64,
    r3: i64,
    r4: i64,
    r5: i64,
    r6: i64,
    r7: i64,
    r8: i64,
    r9: i64,
    pub(super) r10: i64,
}

impl Agg {
    pub(super) fn ratings(&self) -> [i64; 10] {
        [
            self.r1, self.r2, self.r3, self.r4, self.r5, self.r6, self.r7, self.r8, self.r9,
            self.r10,
        ]
    }
}

pub(super) async fn aggregate(
    db: &PgPool,
    user_id: i64,
    since: Option<DateTime<Utc>>,
    media: MediaType,
) -> Result<Agg, ApiError> {
    let a: Agg = sqlx::query_as(concat!(
        base_cte!(),
        " select count(*) as total,
                 count(*) filter (where status = 'planned') as planned,
                 count(*) filter (where status = 'watching') as watching,
                 count(*) filter (where status = 'completed') as completed,
                 count(*) filter (where status = 'on_hold') as on_hold,
                 count(*) filter (where status = 'dropped') as dropped,
                 coalesce(sum(progress), 0)::bigint as episodes,
                 coalesce(sum(progress_volumes), 0)::bigint as volumes,
                 coalesce(sum(progress::bigint * duration_min), 0)::bigint as minutes,
                 avg(rating)::float8 as avg_rating,
                 count(*) filter (where rating = 1) as r1, count(*) filter (where rating = 2) as r2,
                 count(*) filter (where rating = 3) as r3, count(*) filter (where rating = 4) as r4,
                 count(*) filter (where rating = 5) as r5, count(*) filter (where rating = 6) as r6,
                 count(*) filter (where rating = 7) as r7, count(*) filter (where rating = 8) as r8,
                 count(*) filter (where rating = 9) as r9, count(*) filter (where rating = 10) as r10
          from base"
    ))
    .bind(user_id)
    .bind(since)
    .bind(media.as_str())
    .fetch_one(db)
    .await?;

    Ok(a)
}

pub async fn stats(
    db: &PgPool,
    user_id: i64,
    period: Period,
    media: MediaType,
) -> Result<Stats, ApiError> {
    let since: Option<DateTime<Utc>> = match period {
        Period::All => None,
        Period::Year => Some(Utc::now() - Duration::days(365)),
        Period::Month => Some(Utc::now() - Duration::days(30)),
    };
    let a = aggregate(db, user_id, since, media).await?;
    let mut genres: Vec<(i64, String, i64)> = sqlx::query_as(concat!(
        base_cte!(),
        " select g.id, g.name_ru, count(*) as n
          from base
          join catalog.title_genres tg on tg.title_id = base.title_id
          join catalog.genres g on g.id = tg.genre_id
          where base.status <> 'planned' and not g.is_adult
          group by g.id, g.name_ru
          order by n desc, g.name_ru
          limit 5"
    ))
    .bind(user_id)
    .bind(since)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let lang = language::of_user(db, user_id).await?;
    language::genres(db, &lang, genres.iter_mut().map(|g| &mut g.1).collect()).await?;

    // За год серии и минуты считаются по журналу: сколько реально отмечено за период, а не накоплено за всё время.
    let (episodes, volumes, minutes) = match since {
        None => (a.episodes, a.volumes, a.minutes),
        Some(since) => {
            let row: (i64, i64, i64) = sqlx::query_as(concat!(
                "select coalesce(sum(d.delta), 0)::bigint, coalesce(sum(d.volumes), 0)::bigint, coalesce(sum(d.delta::bigint * t.duration_min), 0)::bigint
                 from (
                    select ev.title_id, ",
                episode_delta!("ev"),
                " as delta, ",
                episode_delta!("ev", "volumes"),
                " as volumes
                    from diary.events ev
                    where ev.user_id = $1 and ev.created_at >= $2 and ev.kind in ('added', 'progress', 'volumes')
                      and ",
                not_imported!("ev"),
                "
                 ) d
                 join catalog.titles t on t.id = d.title_id and ",
                visible_media!("t", "$3")
            ))
            .bind(user_id)
            .bind(since)
            .bind(media.as_str())
            .fetch_one(db)
            .await?;
            row
        }
    };

    Ok(Stats {
        period,
        total: a.total,
        by_status: StatusCounts {
            planned: a.planned,
            watching: a.watching,
            completed: a.completed,
            on_hold: a.on_hold,
            dropped: a.dropped,
        },
        episodes,
        volumes: (!media.is_anime()).then_some(volumes),
        minutes,
        minutes_is_estimate: true,
        avg_rating: a.avg_rating,
        rating_distribution: a.ratings().to_vec(),
        top_genres: genres
            .into_iter()
            .map(|(id, name, count)| GenreCount { id, name, count })
            .collect(),
        by_month: by_month(db, user_id, media).await?,
    })
}

/// Динамика по календарным месяцам (UTC) по журналу: серии (как в подсчёте за период) и завершённые тайтлы. Отсчёт идёт с месяца создания
/// аккаунта (не с произвольной даты), но не больше последних 12 месяцев; пропущенные месяцы — нули.
async fn by_month(
    db: &PgPool,
    user_id: i64,
    media: MediaType,
) -> Result<Vec<MonthPoint>, ApiError> {
    let months_old: i32 = sqlx::query_scalar(
        "select least(11, (extract(year from age(date_trunc('month', now() at time zone 'utc'), date_trunc('month', created_at at time zone 'utc'))) * 12
                + extract(month from age(date_trunc('month', now() at time zone 'utc'), date_trunc('month', created_at at time zone 'utc'))))::int)
         from hub.users where id = $1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let count = months_old.clamp(0, 11) + 1;
    let rows: Vec<(String, i64, i64)> = sqlx::query_as(concat!(
        "select to_char(date_trunc('month', ev.created_at at time zone 'utc'), 'YYYY-MM') as month,
                coalesce(sum(", episode_delta!("ev"), "), 0)::bigint as episodes,
                count(*) filter (where ev.kind = 'status' and ev.payload->>'to' = 'completed') as completed
         from diary.events ev
         join catalog.titles t on t.id = ev.title_id and ",
        visible_media!("t", "$3"),
        " where ev.user_id = $1
           and ev.created_at >= date_trunc('month', (now() at time zone 'utc') - make_interval(months => $2)) at time zone 'utc'
           and ev.kind in ('added', 'progress', 'status')
           and ",
        not_imported!("ev"),
        "
         group by 1"
    ))
    .bind(user_id)
    .bind(count - 1)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let today = Utc::now().date_naive();
    let (mut year, mut month) = (
        chrono::Datelike::year(&today),
        chrono::Datelike::month(&today) as i32,
    );
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let key = format!("{year:04}-{month:02}");
        let (episodes, completed) = rows
            .iter()
            .find(|r| r.0 == key)
            .map(|r| (r.1, r.2))
            .unwrap_or((0, 0));
        out.push(MonthPoint {
            month: key,
            episodes,
            completed,
        });
        month -= 1;
        if month == 0 {
            month = 12;
            year -= 1;
        }
    }
    out.reverse();
    Ok(out)
}
