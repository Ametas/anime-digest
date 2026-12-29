//! Открытое расписание недели (`/anime/schedule`): что и когда выходит по всему каталогу — для сайта и текстом для поисковиков. Время московское.

use std::fmt::Write;

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    english,
    page::{PAGE_SPLIT, esc, path as title_path},
    schema, shelf_page,
    site::{Noun, Site, count, day as day_month},
};
use crate::{
    error::ApiError,
    services::{
        catalog::language::Lang,
        providers::{MediaType, ProvidersConfig},
        schedule::{self, Schedule, ScheduleItem, public_zone},
    },
};

/// Адрес страницы без первой черты, как у полок.
pub const ADDRESS: &str = "anime/schedule";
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
pub fn asked(
    day: Option<NaiveDate>,
    now: DateTime<Utc>,
    lang: Lang,
) -> Result<NaiveDate, ApiError> {
    let this = monday((now + public_zone(lang).1).date_naive());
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
    lang: Lang,
) -> Result<PublicWeek, ApiError> {
    let this = asked(None, now, lang)?;
    Ok(PublicWeek {
        schedule: schedule::public_week(db, cfg, from, lang).await?,
        first: this - Duration::weeks(WEEKS_BACK),
        last: this + Duration::weeks(WEEKS_AHEAD),
    })
}

/// Описание для выдачи поисковика; на странице его нет.
fn description(s: &Schedule, lang: Lang) -> String {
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
    let count_of = |kind: &str| items.iter().filter(|i| i.kind == kind).count() as i64;
    let (air, dub) = (count_of("air_jp"), count_of("dub_ru"));
    if lang == Lang::En {
        let best = english::names(titles.iter().map(|t| t.1), true);
        return english::week(s, air, &best);
    }
    let days = format!("{} — {}", day_month(lang, s.from), day_month(lang, s.to));
    if items.is_empty() {
        return format!("{days}: расписание ещё не собрано, загляните позже.");
    }
    let mut text = format!("{days}: {} в эфире Японии", count(lang, air, Noun::Episode));
    if dub > 0 {
        let _ = write!(
            text,
            " и {} с русской озвучкой",
            count(lang, dub, Noun::Episode)
        );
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
fn day_name(day: NaiveDate, lang: Lang) -> String {
    if lang == Lang::En {
        return format!("{}, {}", day.format("%A"), day_month(lang, day));
    }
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
        day_month(lang, day)
    )
}

/// Слова страницы: заголовок для выдачи, заголовок, пояс, «в течение дня», серия, источники, хлебная крошка.
struct Words {
    page_title: &'static str,
    title: &'static str,
    zone: &'static str,
    all_day: &'static str,
    episode: &'static str,
    source: &'static str,
    crumb: &'static str,
}

fn words(lang: Lang) -> Words {
    match lang {
        Lang::Ru => Words {
            page_title: "Расписание аниме на неделю: когда выйдут новые серии",
            title: "Расписание аниме",
            zone: "Время московское",
            all_day: "в течение дня",
            episode: "серия",
            source: "Данные расписания: Shikimori и AniLiberty",
            crumb: "Расписание",
        },
        Lang::En => Words {
            page_title: "Weekly anime schedule: when new episodes air",
            title: "Anime schedule",
            zone: "Times are in UTC",
            all_day: "during the day",
            episode: "episode",
            source: "Schedule data: Shikimori",
            crumb: "Schedule",
        },
    }
}

pub fn render(week: &PublicWeek, site: Site) -> String {
    let w = words(site.lang);
    let section = site.words().section(MediaType::Anime);
    let mut body = format!(
        r#"<article data-prerender><p><a href="{}">{section}</a></p><h1>{}</h1><p>{}</p>"#,
        site.href("/anime"),
        w.title,
        w.zone
    );
    for day in week.schedule.days.iter().filter(|d| !d.items.is_empty()) {
        let _ = write!(body, "<h2>{}</h2><ul>", day_name(day.date, site.lang));
        for i in &day.items {
            let time = if i.precision == "exact" {
                (i.at + public_zone(site.lang).1)
                    .format("%H:%M")
                    .to_string()
            } else {
                w.all_day.into()
            };
            let _ = write!(
                body,
                r#"<li>{time} — <a href="{}">{}</a>, {} {}{}</li>"#,
                esc(&site.href(&title_path(MediaType::Anime, i.title.id, &i.title.slug))),
                esc(&i.title.name),
                w.episode,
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
    let _ = write!(body, "<p>{}</p></article>", w.source);
    let crumbs = [
        (section.to_owned(), "/anime".to_owned()),
        (w.crumb.to_owned(), format!("/{ADDRESS}")),
    ];
    format!(
        "{}{PAGE_SPLIT}{body}{PAGE_SPLIT}{}",
        shelf_page::head(
            site,
            w.page_title,
            &description(&week.schedule, site.lang),
            &format!("/{ADDRESS}")
        ),
        schema::breadcrumbs(site, &crumbs)
    )
}
