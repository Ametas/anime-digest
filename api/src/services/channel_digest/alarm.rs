//! Когда заняться утренним выпуском в следующий раз. Опроса нет: время превью, публикации и каждого эфира известно заранее, а об остальном
//! (новая озвучка, перенос серии, ответ бота, действие администратора) сообщает `NOTIFY`.
use super::Window;
use crate::services::channel_runtime::FALLBACK;
use chrono::{DateTime, Duration, Utc};
use sqlx::PgConnection;

/// Пока выпуск ждёт бота или модель, проверяем чаще: так подхватываются потерянный сигнал и операция без ответа.
const PENDING: Duration = Duration::minutes(5);

/// Московское время идёт без переводов стрелок.
fn msk(at: DateTime<Utc>) -> chrono::NaiveDateTime {
    (at + Duration::hours(3)).naive_utc()
}

/// Ближайшая граница окна: сегодняшние превью, публикация и закрытие, иначе завтрашнее превью.
fn border(window: &Window, now: DateTime<Utc>) -> DateTime<Utc> {
    let today = msk(now).date().and_time(chrono::NaiveTime::MIN).and_utc() - Duration::hours(3);
    [
        window.preview,
        window.publish,
        window.close,
        window.preview + 24 * 60,
    ]
    .into_iter()
    .map(|minute| today + Duration::minutes(minute.into()))
    .find(|at| *at > now)
    .unwrap_or(now + FALLBACK)
}

/// Момент следующей проверки, не позже страховочной.
pub(super) async fn next(
    conn: &mut PgConnection,
    channel: Option<i64>,
    now: DateTime<Utc>,
    window: Option<&Window>,
) -> Result<DateTime<Utc>, sqlx::Error> {
    let local = msk(now);
    let day = local.date();
    let minute = local.signed_duration_since(day.and_time(chrono::NaiveTime::MIN));
    let publishing =
        window.is_some_and(|w| w.publishing(i32::try_from(minute.num_minutes()).unwrap_or(0)));
    // Часы базы могут чуть отставать от наших: эфир, который для неё ещё не наступил, пропускать нельзя.
    let (pending, air): (Option<DateTime<Utc>>, Option<DateTime<Utc>>) = sqlx::query_as(
        "select (select min(case when retry_at>$1 then least(retry_at,$4) else $4 end) from hub.channel_digest
                 where (channel is null or (channel=$2 and day=$3))
                   and (state in ('queued','preparing','ready','testing','reviewing','publishing','pin','pinning','unpin','unpinning','edit_ready','editing')
                        or (state='approved' and ($5 or forced)))),
                (select min(e.at) from catalog.schedule_events e
                 where e.kind='air_jp' and e.precision='exact' and e.at>least($1,now())
                   and e.at<($3::date+1)::timestamp at time zone 'Europe/Moscow'
                   and exists(select from hub.channel_digest d where d.channel=$2 and d.day=$3 and d.message_id is not null and d.state<>'rejected'))",
    )
    .bind(now)
    .bind(channel)
    .bind(day)
    .bind(now + PENDING)
    .bind(publishing)
    .fetch_one(conn)
    .await?;
    let border = window.filter(|_| channel.is_some()).map(|w| border(w, now));
    Ok([pending, air, border]
        .into_iter()
        .flatten()
        .fold(now + FALLBACK, DateTime::min))
}

/// Пересчитать выпуск и время следующей проверки сейчас.
pub(in crate::services) async fn wake(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("select pg_notify('channel_digest','')")
        .execute(conn)
        .await?;
    Ok(())
}

/// Расписание изменилось: `times` — прежние и новые времена затронутых серий. Будим, только если дело касается сегодняшнего выпуска.
pub(in crate::services) async fn schedule_changed(
    conn: &mut PgConnection,
    times: &[DateTime<Utc>],
) -> Result<(), sqlx::Error> {
    let today = msk(Utc::now()).date();
    if times.iter().any(|at| msk(*at).date() == today) {
        wake(conn).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_border_of_the_window_is_found_across_midnight() {
        let at = |time: &str| {
            format!("2026-12-{time}:00+03:00")
                .parse::<DateTime<Utc>>()
                .unwrap()
        };
        let window = Window::at(9 * 60);
        for (now, next) in [
            ("23T00:00", "23T08:40"),
            ("23T08:39", "23T08:40"),
            ("23T08:40", "23T09:00"),
            ("23T09:00", "23T10:00"),
            ("23T10:00", "24T08:40"),
            ("23T23:59", "24T08:40"),
        ] {
            assert_eq!(border(&window, at(now)), at(next), "{now}");
        }
    }
}
