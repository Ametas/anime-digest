//! Дневные итоги и срок хранения. Итоги по московским суткам остаются навсегда, подробные визиты живут [`KEEP_DAYS`](super::KEEP_DAYS) дней.
use chrono::NaiveDate;
use sqlx::PgPool;

/// Счётчик, который не вывести из визитов: например, из какого источника пришёл гость, который потом вошёл.
pub(super) async fn count(db: &PgPool, metric: &str, key: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into hub.site_daily(day,metric,key,value) values((now() at time zone 'Europe/Moscow')::date,$1,$2,1)
         on conflict(day,metric,key) do update set value=hub.site_daily.value+1",
    )
    .bind(metric)
    .bind(key)
    .execute(db)
    .await
    .map(drop)
}

/// Подводит итоги завершённых суток и удаляет визиты, которым вышел срок. Час запаса: ночной визит успевает закончиться.
pub async fn roll_up(db: &PgPool) -> Result<usize, sqlx::Error> {
    let days: Vec<NaiveDate> = sqlx::query_scalar(
        "select distinct (started_at at time zone 'Europe/Moscow')::date as day from hub.site_visits
         where (started_at at time zone 'Europe/Moscow')::date < ((now()-interval '1 hour') at time zone 'Europe/Moscow')::date
           and not exists(select from hub.site_daily d where d.metric='visits' and d.key='all' and d.day=(started_at at time zone 'Europe/Moscow')::date)
         order by day",
    )
    .fetch_all(db)
    .await?;
    for day in &days {
        summarize(db, *day).await?;
    }
    // итог этих суток уже подведён: строка `visits` появляется той же командой, что и остальные
    let gone = sqlx::query(
        "delete from hub.site_visits v where v.started_at < now()-make_interval(days => $1)
         and exists(select from hub.site_daily d where d.metric='visits' and d.key='all' and d.day=(v.started_at at time zone 'Europe/Moscow')::date)",
    )
    .bind(super::KEEP_DAYS)
    .execute(db)
    .await?
    .rows_affected();
    Ok(days.len() + gone as usize)
}

async fn summarize(db: &PgPool, day: NaiveDate) -> Result<(), sqlx::Error> {
    sqlx::query(
        "with v as (
             select *, case when user_id is null then 'guest' else 'user' end as who, coalesce(user_id::text,guest::text) as person
             from hub.site_visits
             where started_at >= $1::date::timestamp at time zone 'Europe/Moscow' and started_at < ($1::date+1)::timestamp at time zone 'Europe/Moscow'
         ), h as (select h.* from hub.site_hits h join v on v.id=h.visit_id),
         totals(metric,key,value) as (
             select 'visits','all',count(*) from v
             union all select 'visits',who,count(*) from v group by who
             union all select 'visitors',who,count(distinct person) from v group by who
             union all select 'new',who,count(*) from v where not repeated group by who
             union all select 'views',who,sum(views) from v group by who
             union all select 'actions',who,sum(actions) from v group by who
             union all select 'seconds',who,sum(seconds) from v group by who
             union all select 'source',source,count(*) from v group by source
             union all select 'referrer',referrer,count(*) from v where referrer<>'' group by referrer
             union all select 'tag',tag,count(*) from v where tag<>'' group by tag
             union all select 'country',coalesce(country,'?'),count(*) from v group by country
             union all select 'device',device,count(*) from v group by device
             union all select 'browser',browser,count(*) from v group by browser
             union all select 'os',os,count(*) from v group by os
             union all select 'entry',entry_page,count(*) from v group by entry_page
             union all select 'exit',exit_page,count(*) from v group by exit_page
             union all select 'page',name,count(*) from h where kind='view' group by name
             union all select 'action',name,count(*) from h where kind='action' group by name
             union all select 'title',title_id::text,count(*) from h where title_id is not null group by title_id
         )
         insert into hub.site_daily(day,metric,key,value) select $1,metric,key,value from totals
         on conflict(day,metric,key) do update set value=excluded.value",
    )
    .bind(day)
    .execute(db)
    .await
    .map(drop)
}
