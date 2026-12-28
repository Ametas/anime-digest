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

/// Расписание недели с заголовком и вступлением страницы.
#[derive(Debug, Serialize, ToSchema)]
pub struct PublicWeek {
    pub title: String,
    pub intro: String,
    pub schedule: Schedule,
}

pub async fn week(
    db: &PgPool,
    cfg: &ProvidersConfig,
    now: DateTime<Utc>,
) -> Result<PublicWeek, ApiError> {
    let schedule = schedule::public_week(db, cfg, now).await?;
    Ok(PublicWeek {
        title: TITLE.into(),
        intro: intro(&schedule),
        schedule,
    })
}

fn intro(s: &Schedule) -> String {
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
        r#"<article data-prerender><p><a href="/anime">{}</a></p><h1>{}</h1><p>{}</p>"#,
        root_name(MediaType::Anime),
        esc(&week.title),
        esc(&week.intro)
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
        shelf_page::head(&week.title, &week.intro, &format!("/{ADDRESS}"), origin),
        schema::breadcrumbs(origin, &crumbs)
    )
}
