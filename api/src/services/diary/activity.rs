//! Активность по дням для тепловой карты и серия дней подряд.
//!
//! Источник — журнал `diary.events` (как у динамики по месяцам): день считается активным, если в нём отмечена хотя бы одна серия.
//! Импорт списка действием не считается, невидимые тайтлы (18+, скрытые) не учитываются. Дни режутся по часовому поясу пользователя
//! (`hub.users.timezone`), как в расписании. Неделя — с понедельника: сетка карты выровнена по дням недели.

use std::collections::BTreeMap;

use chrono::{Datelike, Days, NaiveDate};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::stats::{episode_delta, not_imported};
use crate::{error::ApiError, services::providers::MediaType};

/// Сколько недель показывать по умолчанию и не больше скольких можно запросить.
pub const DEFAULT_WEEKS: i64 = 18;
pub const MAX_WEEKS: i64 = 53;

/// День карты: сколько серий отмечено (ноль — дня без действий; будущих дней нет).
#[derive(Debug, Serialize, PartialEq, Eq, ToSchema)]
pub struct ActivityDay {
    /// День в часовом поясе пользователя.
    pub date: NaiveDate,
    pub episodes: i64,
}

/// Дни подряд с отмеченными сериями.
#[derive(Debug, Serialize, PartialEq, Eq, ToSchema)]
pub struct Streak {
    /// Сколько дней подряд до сегодня включительно; если сегодня серий ещё нет, серия не прерывается и считается до вчера.
    pub current: i64,
    /// Самая длинная серия за всё время.
    pub best: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Activity {
    /// Часовой пояс пользователя, по которому нарезаны дни.
    pub timezone: String,
    /// Понедельник первой недели окна.
    pub from: NaiveDate,
    /// Сегодня в часовом поясе пользователя.
    pub to: NaiveDate,
    /// Все дни окна по порядку, в том числе пустые: сетка недель (по 7, с понедельника) строится без пропусков.
    pub days: Vec<ActivityDay>,
    /// Сколько серий отмечено в окне.
    pub episodes: i64,
    /// В скольких днях окна были действия.
    pub active_days: i64,
    pub streak: Streak,
}

/// Серия до `today` и самая длинная: `days` — дни с действиями (любой порядок). Чистая функция, без БД.
pub fn streaks(days: &[NaiveDate], today: NaiveDate) -> Streak {
    let mut sorted: Vec<NaiveDate> = days.iter().copied().filter(|d| *d <= today).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let mut best = 0i64;
    let mut run = 0i64;
    let mut prev: Option<NaiveDate> = None;
    for d in &sorted {
        run = match prev {
            Some(p) if p.checked_add_days(Days::new(1)) == Some(*d) => run + 1,
            _ => 1,
        };
        best = best.max(run);
        prev = Some(*d);
    }
    // текущая: последняя серия, если она кончается сегодня или вчера
    let current = match prev {
        Some(last) if last == today || today.checked_sub_days(Days::new(1)) == Some(last) => run,
        _ => 0,
    };
    Streak { current, best }
}

/// Понедельник недели, в которую входит день.
fn monday(d: NaiveDate) -> NaiveDate {
    d.checked_sub_days(Days::new(d.weekday().num_days_from_monday() as u64))
        .unwrap_or(d)
}

/// История по локальным дням: одного раздела (карта) или всего дневника (`None`, достижения за привычку).
pub(super) async fn daily(
    db: &PgPool,
    user_id: i64,
    media: Option<MediaType>,
) -> Result<(String, NaiveDate, Vec<(NaiveDate, i64)>), ApiError> {
    let (timezone, today): (String, NaiveDate) = sqlx::query_as(
        "select timezone, (now() at time zone timezone)::date from hub.users where id = $1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let rows: Vec<(NaiveDate, i64)> = sqlx::query_as(concat!(
        "select (ev.created_at at time zone u.timezone)::date as day, sum(",
        episode_delta!("ev"),
        ")::bigint as episodes
         from diary.events ev
         join hub.users u on u.id = ev.user_id
         join catalog.titles t on t.id = ev.title_id and ",
        visible_any!("t"),
        " where ($2::text is null or t.media_type = $2) and ev.user_id = $1 and ev.kind in ('added', 'progress') and ",
        not_imported!("ev"),
        "
         group by 1
         having sum(",
        episode_delta!("ev"),
        ") > 0
         order by 1"
    ))
    .bind(user_id)
    .bind(media.map(MediaType::as_str))
    .fetch_all(db)
    .await?;
    Ok((timezone, today, rows))
}

pub async fn activity(
    db: &PgPool,
    user_id: i64,
    weeks: Option<i64>,
    media: MediaType,
) -> Result<Activity, ApiError> {
    let weeks = weeks.unwrap_or(DEFAULT_WEEKS);
    if !(1..=MAX_WEEKS).contains(&weeks) {
        return Err(ApiError::invalid(format!("weeks must be 1..{MAX_WEEKS}")));
    }
    let (timezone, today, rows) = daily(db, user_id, Some(media)).await?;
    let by_day: BTreeMap<NaiveDate, i64> = rows.iter().copied().collect();
    let from = monday(today)
        .checked_sub_days(Days::new(((weeks - 1) * 7) as u64))
        .unwrap_or(today);
    let mut days = Vec::new();
    let mut d = from;
    while d <= today {
        days.push(ActivityDay {
            date: d,
            episodes: by_day.get(&d).copied().unwrap_or(0),
        });
        d = match d.checked_add_days(Days::new(1)) {
            Some(n) => n,
            None => break,
        };
    }
    let active: Vec<NaiveDate> = by_day.keys().copied().collect();
    Ok(Activity {
        timezone,
        from,
        to: today,
        episodes: days.iter().map(|x| x.episodes).sum(),
        active_days: days.iter().filter(|x| x.episodes > 0).count() as i64,
        days,
        streak: streaks(&active, today),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn streak_counts_days_in_a_row_up_to_today() {
        let days = [d("2026-12-02"), d("2026-12-03"), d("2026-12-04")];
        assert_eq!(
            streaks(&days, d("2026-12-04")),
            Streak {
                current: 3,
                best: 3
            }
        );
    }

    #[test]
    fn streak_survives_an_empty_today_but_not_an_empty_yesterday() {
        let days = [d("2026-12-02"), d("2026-12-03")];
        assert_eq!(
            streaks(&days, d("2026-12-04")).current,
            2,
            "сегодня серий ещё нет: серия не прервана"
        );
        assert_eq!(
            streaks(&days, d("2026-12-05")).current,
            0,
            "вчера не было серий: серия прервана"
        );
    }

    #[test]
    fn best_streak_is_the_longest_run_of_all_time_and_ignores_duplicates_and_future() {
        let days = [
            d("2026-01-01"),
            d("2026-01-02"),
            d("2026-01-03"),
            d("2026-01-03"),
            d("2026-02-10"),
            d("2026-12-30"),
        ];
        let s = streaks(&days, d("2026-12-04"));
        assert_eq!(
            s,
            Streak {
                current: 0,
                best: 3
            }
        );
    }

    #[test]
    fn no_activity_gives_zero_streaks() {
        assert_eq!(
            streaks(&[], d("2026-12-04")),
            Streak {
                current: 0,
                best: 0
            }
        );
    }

    #[test]
    fn the_week_starts_on_monday() {
        assert_eq!(monday(d("2026-12-04")), d("2026-11-30")); // пятница
        assert_eq!(monday(d("2026-11-30")), d("2026-11-30"));
        assert_eq!(monday(d("2026-12-06")), d("2026-11-30")); // воскресенье
    }
}
