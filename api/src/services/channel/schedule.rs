//! Расписание дня для утреннего выпуска: им же пользуются сайт (тайтлы дайджеста) и загрузка каталога, которая будит сервис публикаций.
use crate::error::ApiError;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};

#[derive(FromRow, Serialize, Deserialize)]
pub struct Episode {
    /// Нет у строк, отложенных до появления поля.
    #[serde(default)]
    pub title_id: i64,
    /// Оригинальное название: из него часть адреса страницы.
    #[serde(default)]
    pub orig: String,
    pub name: String,
    pub episode: f64,
    pub dub: bool,
    pub aired: bool,
    #[serde(default)]
    pub at: Option<DateTime<Utc>>,
    /// Время эфира по Москве, `ЧЧ:ММ`.
    pub air: Option<String>,
    pub finale: bool,
}
/// Что выходит в этот день по Москве: из этого собирается выпуск и список тайтлов на сайте.
pub async fn schedule(db: &mut PgConnection, day: NaiveDate) -> Result<Vec<Episode>, ApiError> {
    Ok(sqlx::query_as(concat!("with daily as (
 select e.title_id,e.episode,bool_or(e.kind='dub_ru') dub,
 min(e.at) filter(where e.kind='air_jp' and e.precision='exact') air_at
 from catalog.schedule_events e
 where (e.kind='air_jp' or (e.kind='dub_ru' and e.at<=now()))
 and e.at >= $1::date::timestamp at time zone 'Europe/Moscow'
 and e.at < ($1::date+1)::timestamp at time zone 'Europe/Moscow'
 group by e.title_id,e.episode)
 select t.id as title_id,d.air_at as at,coalesce(nullif(t.name_ru,''),t.name_orig) as name,t.name_orig as orig,d.episode::float8 episode,
 (d.dub or exists(select 1 from catalog.schedule_events s where s.title_id=d.title_id and s.episode=d.episode and s.kind='dub_ru' and s.at<=now() and s.at<($1::date+1)::timestamp at time zone 'Europe/Moscow')) dub,
 coalesce(d.air_at<=now(),false) aired,
 to_char(d.air_at at time zone 'Europe/Moscow','HH24:MI') air,
 coalesce(t.episodes_total=d.episode,false) finale
 from daily d join catalog.titles t on t.id=d.title_id where ",visible!("t"),
 " order by d.air_at nulls last,t.id,d.episode"))
 .bind(day).fetch_all(db).await?)
}

/// Пересчитать выпуск и время следующей проверки сейчас.
pub async fn wake(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("select pg_notify('channel_digest','')")
        .execute(conn)
        .await?;
    Ok(())
}

/// Расписание изменилось: `times` — прежние и новые времена затронутых серий. Будим, только если дело касается сегодняшнего выпуска.
pub async fn schedule_changed(
    conn: &mut PgConnection,
    times: &[DateTime<Utc>],
) -> Result<(), sqlx::Error> {
    let today = msk(Utc::now());
    if times.iter().any(|at| msk(*at) == today) {
        wake(conn).await?;
    }
    Ok(())
}

/// День по Москве (без переводов стрелок).
fn msk(at: DateTime<Utc>) -> NaiveDate {
    (at + Duration::hours(3)).date_naive()
}
