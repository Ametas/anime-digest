//! Сводка посещений для админки. Считается по подробным визитам, поэтому период не длиннее срока их хранения; дни московские.
//! Свои люди (администраторы) в сводку не входят, пока их не попросят показать: на небольшом сайте они перевесили бы всех остальных.
use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};

use super::KEEP_DAYS;
use crate::error::ApiError;

/// Строк в каждом разрезе.
const TOP: i64 = 12;
/// Недель в таблице возвращаемости.
const WEEKS: i32 = 8;
/// Был на сайте за последние минуты — считается, что он там и сейчас.
const ONLINE_MINUTES: i32 = 5;

/// Кого показывать; без отбора — всех.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Guest,
    User,
}

impl Audience {
    pub(super) fn code(who: Option<Self>) -> &'static str {
        match who {
            None => "all",
            Some(Audience::Guest) => "guest",
            Some(Audience::User) => "user",
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct VisitReportQuery {
    /// Сколько последних дней, считая сегодняшний: 1..=90.
    pub days: Option<i32>,
    #[param(inline)]
    pub who: Option<Audience>,
    /// Показать и администраторов.
    pub staff: Option<bool>,
}

/// Главные числа периода.
#[derive(Debug, Default, Serialize, FromRow, ToSchema)]
pub struct VisitTotals {
    pub people: i64,
    pub visits: i64,
    pub views: i64,
    /// Действия: поиск, добавление, вопрос маскоту и так далее.
    pub actions: i64,
    /// Секунд активного времени на все визиты.
    pub seconds: i64,
    /// Визиты из одной страницы без действий.
    pub bounces: i64,
    /// Кто пришёл впервые за срок хранения.
    pub newcomers: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct VisitDay {
    pub day: NaiveDate,
    pub guests: i64,
    pub users: i64,
    pub visits: i64,
    pub views: i64,
}

/// Визиты по часам недели.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct VisitHour {
    /// 1 — понедельник, 7 — воскресенье.
    pub weekday: i32,
    pub hour: i32,
    pub visits: i64,
}

/// Строка разреза: источник, страна, устройство и так далее.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct VisitShare {
    pub key: String,
    pub count: i64,
    pub people: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct VisitPage {
    pub page: String,
    pub views: i64,
    pub people: i64,
    /// Среднее активное время на просмотр, секунды.
    pub seconds: i64,
    /// Сколько визитов начались и закончились на этой странице.
    pub entries: i64,
    pub exits: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct VisitTitle {
    pub id: i64,
    pub name: String,
    pub views: i64,
    pub people: i64,
}

/// Путь от гостя до постоянного пользователя. Гостей и вошедших мы не связываем, поэтому первые два шага это просто числа одного периода.
#[derive(Debug, Default, Serialize, FromRow, ToSchema)]
pub struct VisitFunnel {
    pub guests: i64,
    /// Вошли через Telegram за период.
    pub entered: i64,
    /// Из вошедших добавили аниме.
    pub added: i64,
    /// Из вошедших вернулись в другой день.
    pub returned: i64,
}

/// Кто впервые пришёл на этой неделе и сколько из них было на сайте в следующие.
#[derive(Debug, Serialize, ToSchema)]
pub struct VisitCohort {
    /// Понедельник недели.
    pub week: NaiveDate,
    pub people: i64,
    /// По неделям после первой; недели, которые ещё не наступили, в список не входят.
    pub returned: Vec<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VisitReport {
    pub totals: VisitTotals,
    /// Такой же отрезок перед этим.
    pub previous: VisitTotals,
    pub online: i64,
    pub days: Vec<VisitDay>,
    pub hours: Vec<VisitHour>,
    pub sources: Vec<VisitShare>,
    pub referrers: Vec<VisitShare>,
    pub tags: Vec<VisitShare>,
    pub countries: Vec<VisitShare>,
    pub devices: Vec<VisitShare>,
    pub browsers: Vec<VisitShare>,
    pub systems: Vec<VisitShare>,
    pub pages: Vec<VisitPage>,
    pub titles: Vec<VisitTitle>,
    pub actions: Vec<VisitShare>,
    pub funnel: VisitFunnel,
    /// Не зависит от выбранного периода: всегда последние недели.
    pub cohorts: Vec<VisitCohort>,
}

/// Кого и за какое время считаем.
struct Slice {
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    who: &'static str,
    /// Кого не считать.
    skip: Vec<i64>,
}

// Визиты среза: `$1`..`$2` — время, `$3` — гости, пользователи или все, `$4` — кого пропустить. `person` — ключ посетителя.
macro_rules! chosen {
    ($rest:expr) => {
        concat!(
            "with v as (select *, coalesce('u'||user_id,'g'||guest) as person, started_at at time zone 'Europe/Moscow' as local
             from hub.site_visits where started_at>=$1 and started_at<$2 and ($3='all' or ($3='user')=(user_id is not null))
             and (user_id is null or user_id<>all($4))) ",
            $rest
        )
    };
}

macro_rules! slice {
    ($db:expr, $s:expr, $rest:expr) => {
        sqlx::query_as(chosen!($rest))
            .bind($s.from)
            .bind($s.to)
            .bind($s.who)
            .bind(&$s.skip)
    };
}

/// Администраторы, которых мы знаем: завели passkey или что-то меняли в админке по своей сессии.
pub(super) async fn staff(db: &PgPool) -> Result<Vec<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "select i.user_id from hub.identities i where i.provider='telegram' and (
             exists(select from hub.admin_passkeys p where p.telegram_id::text=i.external_id)
             or exists(select from hub.audit_log a where a.actor_type='admin' and a.actor_id='admin:tg'||i.external_id))",
    )
    .fetch_all(db)
    .await
}

pub(super) async fn skipped(db: &PgPool, staff_too: Option<bool>) -> Result<Vec<i64>, sqlx::Error> {
    match staff_too {
        Some(true) => Ok(vec![]),
        _ => staff(db).await,
    }
}

pub(super) fn period(days: Option<i32>) -> Result<i32, ApiError> {
    let days = days.unwrap_or(30);
    if !(1..=KEEP_DAYS).contains(&days) {
        return Err(ApiError::invalid(format!(
            "days must be between 1 and {KEEP_DAYS}"
        )));
    }
    Ok(days)
}

/// Начало первых суток периода.
pub(super) async fn start(db: &PgPool, days: i32) -> Result<DateTime<Utc>, sqlx::Error> {
    sqlx::query_scalar(
        "select ((now() at time zone 'Europe/Moscow')::date-($1::int-1))::timestamp at time zone 'Europe/Moscow'",
    )
    .bind(days)
    .fetch_one(db)
    .await
}

pub async fn report(db: &PgPool, q: &VisitReportQuery) -> Result<VisitReport, ApiError> {
    let days = period(q.days)?;
    let (from, to) = (start(db, days).await?, Utc::now());
    let shift = Days::new(days as u64);
    let now = Slice {
        from,
        to,
        who: Audience::code(q.who),
        skip: skipped(db, q.staff).await?,
    };
    // прошлый отрезок обрываем на том же часе, иначе неполный сегодняшний день сравнивался бы с полным
    let before = Slice {
        from: from - shift,
        to: to - shift,
        skip: now.skip.clone(),
        ..now
    };
    let mut shares = shares(db, &now).await?;
    let mut take = |name: &str| shares.remove(name).unwrap_or_default();
    Ok(VisitReport {
        sources: take("source"),
        referrers: take("referrer"),
        tags: take("tag"),
        countries: take("country"),
        devices: take("device"),
        browsers: take("browser"),
        systems: take("os"),
        actions: take("action"),
        totals: totals(db, &now).await?,
        previous: totals(db, &before).await?,
        online: online(db, &now).await?,
        days: by_day(db, &now, days).await?,
        hours: by_hour(db, &now).await?,
        pages: pages(db, &now).await?,
        titles: titles(db, &now).await?,
        funnel: funnel(db, &now).await?,
        cohorts: cohorts(db, &now).await?,
    })
}

async fn totals(db: &PgPool, s: &Slice) -> Result<VisitTotals, sqlx::Error> {
    slice!(
        db,
        s,
        "select count(distinct person) as people, count(*) as visits, coalesce(sum(views),0) as views, coalesce(sum(actions),0) as actions,
         coalesce(sum(seconds),0) as seconds, count(*) filter(where views<=1 and actions=0) as bounces,
         count(distinct person) filter(where not repeated) as newcomers from v"
    )
    .fetch_one(db)
    .await
}

async fn online(db: &PgPool, s: &Slice) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "select count(distinct coalesce('u'||user_id,'g'||guest)) from hub.site_visits
         where last_at>now()-make_interval(mins=>$1) and ($2='all' or ($2='user')=(user_id is not null)) and (user_id is null or user_id<>all($3))",
    )
    .bind(ONLINE_MINUTES)
    .bind(s.who)
    .bind(&s.skip)
    .fetch_one(db)
    .await
}

/// День без визитов остаётся в ряду нулём: иначе график сжимал бы тишину.
async fn by_day(db: &PgPool, s: &Slice, days: i32) -> Result<Vec<VisitDay>, sqlx::Error> {
    slice!(
        db,
        s,
        "select d::date as day, count(distinct person) filter(where guest is not null) as guests, count(distinct person) filter(where user_id is not null) as users,
         count(id) as visits, coalesce(sum(views),0) as views
         from generate_series(($1 at time zone 'Europe/Moscow')::date::timestamp,($1 at time zone 'Europe/Moscow')::date+($5::int-1)*interval '1 day','1 day') d
         left join v on v.local::date=d::date group by d order by d"
    )
    .bind(days)
    .fetch_all(db)
    .await
}

async fn by_hour(db: &PgPool, s: &Slice) -> Result<Vec<VisitHour>, sqlx::Error> {
    slice!(
        db,
        s,
        "select extract(isodow from local)::int as weekday, extract(hour from local)::int as hour, count(*) as visits from v group by 1,2 order by 1,2"
    )
    .fetch_all(db)
    .await
}

/// Все разрезы одним запросом: визиты по признакам и действия.
async fn shares(db: &PgPool, s: &Slice) -> Result<HashMap<String, Vec<VisitShare>>, sqlx::Error> {
    #[derive(FromRow)]
    struct Row {
        dim: String,
        #[sqlx(flatten)]
        share: VisitShare,
    }
    let rows: Vec<Row> = slice!(
        db,
        s,
        "select dim,key,count,people from (
             select dim,key,count(*) as count,count(distinct person) as people,row_number() over(partition by dim order by count(*) desc,key) as place from (
                 select d.dim,d.key,person from v cross join lateral (values ('source',source),('referrer',referrer),('tag',tag),('country',coalesce(country,'?')),
                     ('device',device),('browser',browser),('os',os)) d(dim,key) where d.key<>''
                 union all select 'action',h.name,person from hub.site_hits h join v on v.id=h.visit_id where h.kind='action'
             ) marks group by dim,key
         ) ranked where place<=$5 order by dim,place"
    )
    .bind(TOP)
    .fetch_all(db)
    .await?;
    let mut found: HashMap<String, Vec<VisitShare>> = HashMap::new();
    for row in rows {
        found.entry(row.dim).or_default().push(row.share);
    }
    Ok(found)
}

async fn pages(db: &PgPool, s: &Slice) -> Result<Vec<VisitPage>, sqlx::Error> {
    slice!(
        db,
        s,
        "select h.name as page, count(*) as views, count(distinct person) as people, avg(h.seconds)::bigint as seconds,
         (select count(*) from v where entry_page=h.name) as entries, (select count(*) from v where exit_page=h.name) as exits
         from hub.site_hits h join v on v.id=h.visit_id where h.kind='view' group by h.name order by views desc,page"
    )
    .fetch_all(db)
    .await
}

async fn titles(db: &PgPool, s: &Slice) -> Result<Vec<VisitTitle>, sqlx::Error> {
    slice!(
        db,
        s,
        concat!(
            "select t.id, coalesce(t.name_ru,t.name_orig) as name, count(*) as views, count(distinct person) as people
             from hub.site_hits h join v on v.id=h.visit_id join catalog.titles t on t.id=h.title_id where ",
            visible!("t"),
            " group by t.id order by views desc,t.id limit $5"
        )
    )
    .bind(TOP)
    .fetch_all(db)
    .await
}

async fn funnel(db: &PgPool, s: &Slice) -> Result<VisitFunnel, sqlx::Error> {
    slice!(
        db,
        s,
        "select (select count(distinct guest) from v) as guests, count(*) as entered, count(*) filter(where added) as added, count(*) filter(where back) as returned
         from (select e.user_id,
                 exists(select from hub.site_hits h join v on v.id=h.visit_id where v.user_id=e.user_id and h.kind='action' and h.name='add') as added,
                 exists(select from v where v.user_id=e.user_id and v.local::date>e.day) as back
               from (select user_id,min(local::date) as day from v where source='login' group by user_id) e) steps"
    )
    .fetch_one(db)
    .await
}

async fn cohorts(db: &PgPool, s: &Slice) -> Result<Vec<VisitCohort>, sqlx::Error> {
    let since = start(db, WEEKS * 7).await?;
    let rows: Vec<(NaiveDate, i32, i64)> = sqlx::query_as(
        "with v as (select coalesce('u'||user_id,'g'||guest) as person, date_trunc('week',started_at at time zone 'Europe/Moscow')::date as week
             from hub.site_visits where ($2='all' or ($2='user')=(user_id is not null)) and (user_id is null or user_id<>all($3))),
         first as (select person,min(week) as week from v group by person)
         select f.week,((v.week-f.week)/7)::int as later,count(distinct f.person) from first f join v using(person)
         where f.week>=date_trunc('week',$1 at time zone 'Europe/Moscow')::date group by 1,2 order by 1,2",
    )
    .bind(since)
    .bind(s.who)
    .bind(&s.skip)
    .fetch_all(db)
    .await?;
    let this_week: NaiveDate =
        sqlx::query_scalar("select date_trunc('week',now() at time zone 'Europe/Moscow')::date")
            .fetch_one(db)
            .await?;
    let mut found: Vec<VisitCohort> = vec![];
    for (week, later, people) in rows {
        if later == 0 {
            let passed = (this_week - week).num_days() / 7;
            found.push(VisitCohort {
                week,
                people,
                returned: vec![0; passed.max(0) as usize],
            });
        } else if let Some(cohort) = found.last_mut()
            && let Some(cell) = cohort.returned.get_mut(later as usize - 1)
        {
            *cell = people;
        }
    }
    Ok(found)
}
