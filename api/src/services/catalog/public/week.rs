//! Открытое расписание недели (`/anime/schedule`): что и когда выходит по всему каталогу — для сайта и текстом для поисковиков. Время московское.

use std::fmt::Write;

use anime_core::text::{day_month, plural};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    page::{PAGE_SPLIT, esc, path as title_path},
    schema,
    shelf_page::{self, root_name},
};
use crate::{
    error::ApiError,
    services::{
        providers::{MediaType, ProvidersConfig},
        schedule::{self, Schedule, ScheduleItem},
    },
};

/// Адрес страницы без первой черты, как у полок.
pub const ADDRESS: &str = "anime/schedule";
const TITLE: &str = "Расписание аниме на неделю: когда выйдут новые серии";
/// Сколько недель назад и вперёд открыто гостю: дальше вперёд источник почти ничего не знает, а перебор дат не должен занимать кеш.
const WEEKS_BACK: i64 = 8;
const WEEKS_AHEAD: i64 = 4;

/// Неделя календаря, с понедельника.
#[derive(Debug, Serialize, ToSchema)]
pub struct PublicWeek {
    pub schedule: Schedule,
    /// Понедельники самой ранней и самой поздней открытой недели.
    pub first: NaiveDate,
    pub last: NaiveDate,
}

fn monday(day: NaiveDate) -> NaiveDate {
    day - Duration::days(i64::from(day.weekday().num_days_from_monday()))
}

/// Понедельник недели, которую просят (`None` — текущая); вне открытых недель — ошибка запроса.
pub fn asked(day: Option<NaiveDate>, now: DateTime<Utc>) -> Result<NaiveDate, ApiError> {
    let this = monday((now + Duration::hours(3)).date_naive());
    let asked = day.map_or(this, monday);
    let weeks = (asked - this).num_weeks();
    (-WEEKS_BACK..=WEEKS_AHEAD)
        .contains(&weeks)
        .then_some(asked)
        .ok_or_else(|| ApiError::InvalidPayload("the week is out of the open range".into()))
}

pub async fn week(
    db: &PgPool,
    cfg: &ProvidersConfig,
    from: NaiveDate,
    now: DateTime<Utc>,
) -> Result<PublicWeek, ApiError> {
    let this = asked(None, now)?;
    Ok(PublicWeek {
        schedule: schedule::public_week(db, cfg, from).await?,
        first: this - Duration::weeks(WEEKS_BACK),
        last: this + Duration::weeks(WEEKS_AHEAD),
    })
}

/// Описание для выдачи поисковика; на странице его нет.
fn description(s: &Schedule) -> String {
    let items: Vec<&ScheduleItem> = s.days.iter().flat_map(|d| &d.items).collect();
    let mut titles: Vec<(i64, &str, f64)> = items
        .iter()
        .map(|i| {
            (
                i.title.id,
                i.title.name.as_str(),
                i.title.score.unwrap_or(0.0),
            )
        })
        .collect();
    titles.sort_unstable_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    titles.dedup_by_key(|t| t.0);
    let days = format!("{} — {}", day_month(s.from), day_month(s.to));
    if items.is_empty() {
        return format!("{days}: расписание ещё не собрано, загляните позже.");
    }
    let count = |kind: &str| items.iter().filter(|i| i.kind == kind).count() as i64;
    let word = |n| plural(n, "серия", "серии", "серий");
    let (air, dub) = (count("air_jp"), count("dub_ru"));
    let mut text = format!("{days}: {air} {} в эфире Японии", word(air));
    if dub > 0 {
        let _ = write!(text, " и {dub} {} с русской озвучкой", word(dub));
    }
    let best: Vec<String> = titles
        .iter()
        .take(3)
        .map(|t| format!("«{}»", t.1))
        .collect();
    let _ = write!(
        text,
        ". Среди них {}. Время московское; озвучка обычно выходит через несколько часов или дней после эфира.",
        best.join(", ")
    );
    text
}

/// «Понедельник, 28 декабря».
fn day_name(day: NaiveDate) -> String {
    const NAMES: [&str; 7] = [
        "Понедельник",
        "Вторник",
        "Среда",
        "Четверг",
        "Пятница",
        "Суббота",
        "Воскресенье",
    ];
    format!(
        "{}, {}",
        NAMES[day.weekday().num_days_from_monday() as usize],
        day_month(day)
    )
}

pub fn render(week: &PublicWeek, origin: &str) -> String {
    let mut body = format!(
        r#"<article data-prerender><p><a href="/anime">{}</a></p><h1>Расписание аниме</h1><p>Время московское</p>"#,
        root_name(MediaType::Anime)
    );
    for day in week.schedule.days.iter().filter(|d| !d.items.is_empty()) {
        let _ = write!(body, "<h2>{}</h2><ul>", day_name(day.date));
        for i in &day.items {
            let time = if i.precision == "exact" {
                (i.at + Duration::hours(3)).format("%H:%M").to_string()
            } else {
                "в течение дня".into()
            };
            let _ = write!(
                body,
                r#"<li>{time} — <a href="{}">{}</a>, серия {}{}</li>"#,
                esc(&title_path(MediaType::Anime, i.title.id, &i.title.slug)),
                esc(&i.title.name),
                i.episode,
                if i.kind == "dub_ru" {
                    ", русская озвучка"
                } else {
                    ""
                }
            );
        }
        body.push_str("</ul>");
    }
    body.push_str("<p>Данные расписания: Shikimori и AniLiberty</p></article>");
    let crumbs = [
        (root_name(MediaType::Anime).to_owned(), "/anime".to_owned()),
        ("Расписание".to_owned(), format!("/{ADDRESS}")),
    ];
    format!(
        "{}{PAGE_SPLIT}{body}{PAGE_SPLIT}{}",
        shelf_page::head(
            TITLE,
            &description(&week.schedule),
            &format!("/{ADDRESS}"),
            origin
        ),
        schema::breadcrumbs(origin, &crumbs)
    )
}
