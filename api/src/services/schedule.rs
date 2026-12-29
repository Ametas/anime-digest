//! Расписание выхода серий для экрана сайта: события `catalog.schedule_events` по тайтлам, которые человек смотрит или на которые подписан.
//!
//! Набор тайтлов тот же, что собирает воркер ([`tracked_titles!`]: «Смотрю» + активные подписки), только по пользователю: экран читает
//! собранное из своей БД и не зависит от того, отвечает ли источник сейчас. Если собранному нельзя доверять (тайтл ни разу не проверен
//! или данные старше [`STALE_AFTER_HOURS`]), ответ помечается `approximate`, и экран говорит об этом, а не рисует неполную неделю как полную.
//! По просьбе (`ScheduleScope::Catalog`) отдаётся всё расписание каталога: его раз в сутки собирает воркер. Календарь источника знает только следующую серию
//! тайтла, поэтому прошлые недели полные, а будущие, дальше ближайшей, почти пустые.
//! Русскую озвучку видят те, кому она нужна (`services::dubs`).
//! Тайтлы 18+ и скрытые не показываются (`visible!`). «Только основная история» здесь не применяется: это фильтр состава франшизы,
//! а в расписании — записи, которые человек сам добавил.

use chrono::{DateTime, Days, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    catalog::{
        brief::{TitleBrief, TitleBriefRow},
        language::Lang,
        personal,
    },
    diary::Status,
    dubs,
    providers::ProvidersConfig,
};
use crate::error::ApiError;

/// Самое длинное окно запроса, дней. Больше не нужно ни неделе, ни ленте, а запрос остаётся дешёвым.
pub const MAX_DAYS: u64 = 31;
/// Суточный сбор идёт раз в 24 часа; запас до 36, чтобы один пропущенный прогон не пугал пометкой.
pub const STALE_AFTER_HOURS: i32 = 36;

/// Вид события расписания, который можно запросить.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleKind {
    /// Эфир в Японии.
    AirJp,
    /// Выход русской озвучки (время известно только после выхода).
    DubRu,
}

impl ScheduleKind {
    fn as_str(self) -> &'static str {
        match self {
            ScheduleKind::AirJp => "air_jp",
            ScheduleKind::DubRu => "dub_ru",
        }
    }
}

/// Чьи серии показывать.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleScope {
    /// Тайтлы пользователя: «Смотрю» и подписки.
    #[default]
    Mine,
    /// Всё, что воркер собрал по каталогу.
    Catalog,
}

/// Окно запроса: дни по часовому поясу пользователя, вид события и чьи серии.
#[derive(Debug, Default, Clone, Copy)]
pub struct Window {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub kind: Option<ScheduleKind>,
    pub scope: ScheduleScope,
}

/// Событие расписания: серия тайтла и когда она выходит.
#[derive(Debug, Serialize, ToSchema)]
pub struct ScheduleItem {
    pub title: TitleBrief,
    /// `air_jp` или `dub_ru`.
    pub kind: String,
    /// Номер серии (бывает дробным: 12.5).
    pub episode: f64,
    pub at: DateTime<Utc>,
    /// `exact` — точное время; `day` — известен только день, часы показывать нельзя.
    pub precision: String,
    /// Статус записи дневника; пусто, если тайтл в расписании только по подписке.
    pub status: Option<Status>,
    /// Просмотрено серий по записи дневника; пусто без записи.
    pub progress: Option<i32>,
}

/// День окна (в часовом поясе пользователя) с событиями по времени.
#[derive(Debug, Serialize, ToSchema)]
pub struct ScheduleDay {
    pub date: NaiveDate,
    pub items: Vec<ScheduleItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Schedule {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Часовой пояс пользователя, по которому нарезаны дни.
    pub timezone: String,
    /// Расписание может быть неполным или устаревшим: есть идущий тайтл, который не проверялся или проверен давно. Экран обязан это сказать.
    pub approximate: bool,
    /// Все дни окна по порядку, в том числе пустые.
    pub days: Vec<ScheduleDay>,
}

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    kind: String,
    episode: f64,
    at: DateTime<Utc>,
    precision: String,
    local_date: NaiveDate,
    entry_status: Option<String>,
    entry_progress: Option<i32>,
}

/// События окна; `$filter` — чьи тайтлы. Одна серия у двух источников — одна строка, точное время важнее.
macro_rules! window_sql {
    ($filter:literal) => {
        concat!(
            "with ",
            tracked_titles!("$1"),
            "
             select ",
            title_brief_cols!("t"),
            ", ev.kind, ev.episode::float8 as episode, ev.at, ev.precision,
               (ev.at at time zone $4)::date as local_date,
               en.status as entry_status, en.progress as entry_progress
             from (
                select distinct on (e.title_id, e.kind, e.episode) e.title_id, e.kind, e.episode, e.at, e.precision
                from catalog.schedule_events e
                where ",
            $filter,
            " and e.kind in ('air_jp', 'dub_ru') and ($5::text is null or e.kind = $5)
                  and ($6 or e.kind <> 'dub_ru')
                  and e.at >= $2::timestamp at time zone $4
                  and e.at < ($3::date + 1)::timestamp at time zone $4
                order by e.title_id, e.kind, e.episode, (e.precision = 'exact') desc, e.at
             ) ev
             join catalog.titles t on t.id = ev.title_id and ",
            visible!("t"),
            "
             left join diary.entries en on en.user_id = $1 and en.title_id = t.id
             order by ev.at, t.id, ev.episode"
        )
    };
}

/// Окно по умолчанию — неделя с сегодняшнего дня пользователя. `from` > `to` и окно длиннее [`MAX_DAYS`] — `400`.
pub async fn get(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    Window {
        from,
        to,
        kind,
        scope,
    }: Window,
) -> Result<Schedule, ApiError> {
    let (timezone, today): (String, NaiveDate) = sqlx::query_as(
        "select timezone, (now() at time zone timezone)::date from hub.users where id = $1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let from = from.unwrap_or(today);
    let to = match to {
        Some(to) => to,
        None => from
            .checked_add_days(Days::new(6))
            .ok_or_else(|| ApiError::InvalidPayload("date is out of range".into()))?,
    };
    if to < from {
        return Err(ApiError::InvalidPayload("`to` is before `from`".into()));
    }
    if (to - from).num_days() as u64 >= MAX_DAYS {
        return Err(ApiError::InvalidPayload(format!(
            "the window is limited to {MAX_DAYS} days"
        )));
    }

    collect(db, cfg, (user_id, timezone), (from, to), kind, scope).await
}

/// Открытое расписание одно на всех, поэтому и пояс у него один: у русских страниц московский, у английских UTC.
pub fn public_zone(lang: Lang) -> (&'static str, Duration) {
    match lang {
        Lang::Ru => ("Europe/Moscow", Duration::hours(3)),
        Lang::En => ("UTC", Duration::zero()),
    }
}

/// Неделя расписания каталога ни для кого, с дня `from`: страница `/anime/schedule`.
pub async fn public_week(
    db: &PgPool,
    cfg: &ProvidersConfig,
    from: NaiveDate,
    lang: Lang,
) -> Result<Schedule, ApiError> {
    let viewer = (lang.guest(), public_zone(lang).0.to_owned());
    let window = (from, from + Days::new(6));
    collect(db, cfg, viewer, window, None, ScheduleScope::Catalog).await
}

/// События окна, разложенные по дням пояса `timezone`.
async fn collect(
    db: &PgPool,
    cfg: &ProvidersConfig,
    (user_id, timezone): (i64, String),
    (from, to): (NaiveDate, NaiveDate),
    kind: Option<ScheduleKind>,
    scope: ScheduleScope,
) -> Result<Schedule, ApiError> {
    let sql = match scope {
        ScheduleScope::Mine => window_sql!("e.title_id in (select title_id from tracked)"),
        ScheduleScope::Catalog => window_sql!("true"),
    };
    let rows: Vec<Row> = sqlx::query_as(sql)
        .bind(user_id)
        .bind(from)
        .bind(to)
        .bind(&timezone)
        .bind(kind.map(ScheduleKind::as_str))
        .bind(dubs::wanted(db, user_id).await?)
        .fetch_all(db)
        .await?;

    let approximate = match scope {
        ScheduleScope::Mine => is_approximate(db, user_id).await?,
        ScheduleScope::Catalog => calendar_is_stale(db).await?,
    };
    let mut items: Vec<(NaiveDate, ScheduleItem)> = rows
        .into_iter()
        .map(|r| {
            let item = ScheduleItem {
                title: r.title.into(),
                kind: r.kind,
                episode: r.episode,
                at: r.at,
                precision: r.precision,
                status: r.entry_status.as_deref().and_then(Status::parse),
                progress: r.entry_progress,
            };
            (r.local_date, item)
        })
        .collect();
    personal::decorate_briefs(
        db,
        cfg,
        user_id,
        items.iter_mut().map(|(_, i)| &mut i.title).collect(),
    )
    .await?;

    let mut days: Vec<ScheduleDay> = Vec::new();
    let mut date = from;
    while date <= to {
        days.push(ScheduleDay {
            date,
            items: Vec::new(),
        });
        date = date.succ_opt().expect("date is in the supported range");
    }
    for (date, item) in items {
        let index = (date - from).num_days();
        if let Some(day) = usize::try_from(index).ok().and_then(|i| days.get_mut(i)) {
            day.items.push(item);
        }
    }
    Ok(Schedule {
        from,
        to,
        timezone,
        approximate,
        days,
    })
}

/// Есть ли у пользователя идущий тайтл, расписанию которого нельзя доверять: его ни разу не проверяли или проверяли давно.
async fn is_approximate(db: &PgPool, user_id: i64) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar(concat!(
        "with ",
        tracked_titles!("$1"),
        "
         select exists (
            select 1 from tracked m
            join catalog.titles t on t.id = m.title_id and t.release_status in ('anons', 'ongoing') and ",
        visible!("t"),
        "
            left join notify.title_checks c on c.title_id = t.id
            where c.title_id is null or c.checked_at < now() - make_interval(hours => $2))"
    ))
    .bind(user_id)
    .bind(STALE_AFTER_HOURS)
    .fetch_one(db)
    .await?)
}

/// Общий календарь не обновлялся дольше [`STALE_AFTER_HOURS`] или последний сбор не удался.
async fn calendar_is_stale(db: &PgPool) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar(
        "select not exists (select 1 from catalog.sync_state
            where key = 'shikimori:calendar' and value ? 'done' and updated_at > now() - make_interval(hours => $1))",
    )
    .bind(STALE_AFTER_HOURS)
    .fetch_one(db)
    .await?)
}
