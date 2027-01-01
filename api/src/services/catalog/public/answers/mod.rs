//! Короткие ответы на странице тайтла: сколько серий и сезонов, когда продолжение, с чего начать. Это то, что спрашивают у поисковика и ИИ, законченной
//! фразой. Только данные каталога: даты нет — так и говорим, а чего каталог не знает вовсе, о том вопроса нет.
//!
//! Что сказать, решает этот файл ([`facts`]), словами — `ru` и `en`. Сайт и готовый HTML страницы берут один список.

mod en;
mod like;
mod order;
mod ru;
#[cfg(test)]
mod tests;

pub(super) use like::of_like;
pub(super) use order::of_franchise;

use std::{fmt::Write, sync::Arc};

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use super::{
    super::{
        card::{TitleCard, TitleDetails},
        language::Lang,
    },
    franchise::{self, Parts},
    json as to_json, key, manga_on,
    page::esc,
    public_card,
    shelf::ShelfTitle,
    site::Site,
};
use crate::{
    error::ApiError,
    services::{diary::groups::is_clip, providers::story::is_main_kind},
    state::AppState,
};

/// Сколько частей называем, остальные считаем: ответ должен остаться коротким.
const NAMED: usize = 5;

#[derive(Debug, Serialize, ToSchema)]
pub struct Answer {
    pub question: String,
    pub answer: String,
}

/// Ответы о тайтле на языке страницы; сказать нечего — список пуст.
#[derive(Debug, Serialize, ToSchema)]
pub struct TitleAnswers {
    pub items: Vec<Answer>,
}

/// Сколько серий уже есть.
#[derive(Debug, PartialEq)]
enum Episodes {
    All(i32),
    /// Вышло столько; сколько будет всего, может быть не объявлено.
    Out(i32, Option<i32>),
    Planned(Option<i32>),
}

/// Основная история франшизы без анонсов.
#[derive(Debug, PartialEq)]
struct Whole {
    seasons: i64,
    movies: i64,
    /// Серий во всех сезонах; у какого-то не известно — `None`.
    episodes: Option<i64>,
    /// Кроме неё сериалов во франшизе нет. Веб-сериал источник может считать побочным, и тогда о других сезонах молчим.
    alone: bool,
}

/// Место тайтла в основной истории.
#[derive(Debug, PartialEq)]
enum Place {
    First,
    /// Какой по счёту, с единицы.
    Later(usize),
    Side,
}

/// Часть, которая идёт дальше; дата премьеры — только если она впереди.
#[derive(Clone, Copy)]
struct Next<'a> {
    part: &'a ShelfTitle,
    premiere: Option<NaiveDate>,
}

impl<'a> Next<'a> {
    fn of(part: &'a ShelfTitle, today: NaiveDate) -> Self {
        Self {
            part,
            premiere: part.aired_on.filter(|d| ahead(*d, today)),
        }
    }
}

/// Что можно сказать о тайтле, до слов.
enum Fact<'a> {
    Size {
        episodes: Episodes,
        /// Есть только у тайтла из основной истории.
        whole: Option<Whole>,
    },
    Premiere(Option<NaiveDate>),
    NextEpisode(Option<NaiveDate>),
    /// Ближайшее продолжение; если оно уже вышло — ещё и новая часть, которая выходит или анонсирована.
    Sequel {
        next: Option<Next<'a>>,
        fresh: Option<Next<'a>>,
    },
    Start {
        place: Place,
        first: &'a ShelfTitle,
        rest: Vec<&'a ShelfTitle>,
        approximate: bool,
    },
    Chapters {
        chapters: Option<i32>,
        volumes: Option<i32>,
        latest: Option<f64>,
    },
    Finished(&'a str),
}

/// Дата впереди; у «первого января» известен только год, и он впереди, пока не кончился.
fn ahead(day: NaiveDate, today: NaiveDate) -> bool {
    day >= today || (day.ordinal() == 1 && day.year() == today.year())
}

fn facts<'a>(
    t: &'a TitleDetails,
    parts: Option<&'a Parts>,
    lang: Lang,
    now: DateTime<Utc>,
) -> Vec<Fact<'a>> {
    if let Some(m) = &t.manga {
        let latest = t.latest_chapter.as_ref().map(|c| c.number);
        let chapters = Fact::Chapters {
            chapters: m.chapters_total,
            volumes: m.volumes_total,
            latest,
        };
        let known = m.chapters_total.or(m.volumes_total).is_some() || latest.is_some();
        return known
            .then_some(chapters)
            .into_iter()
            .chain([Fact::Finished(&t.release_status)])
            .collect();
    }
    if is_clip(t.kind.as_deref()) {
        return Vec::new();
    }
    let today = super::site::local_day(lang, now);
    // у франшизы из нескольких историй ни порядок, ни продолжение по каталогу не определить
    let parts = parts.filter(|p| p.items.len() > 1);
    let unclear = parts.is_some_and(|p| p.many_stories.is_some());
    let main: Vec<&ShelfTitle> = match parts {
        Some(p) => p.items.iter().filter(|i| !i.side).collect(),
        None => Vec::new(),
    };
    let place = main.iter().position(|i| i.title.id == t.id);
    // сериал вне основной истории: источник мог отнести туда и сезон, вышедший в сети
    let other_shows = |after: usize| {
        parts.is_some_and(|p| {
            let shows = p.items.iter().skip(after);
            shows
                .filter(|i| i.side)
                .any(|i| matches!(i.title.kind.as_deref(), Some("tv" | "ona")))
        })
    };
    let in_story = !unclear && (parts.is_none() || place.is_some());

    let mut found = Vec::new();
    found.extend(episodes(t).map(|episodes| Fact::Size {
        episodes,
        whole:
            (in_story && t.kind.as_deref() == Some("tv")).then(|| whole(t, &main, !other_shows(0))),
    }));
    match t.release_status.as_str() {
        "anons" => found.push(Fact::Premiere(t.aired_on.filter(|d| ahead(*d, today)))),
        "ongoing" => found.push(Fact::NextEpisode(
            t.next_episode_at
                .filter(|at| *at > now)
                .map(|at| super::site::local_day(lang, at)),
        )),
        _ if in_story && is_main_kind(t.kind.as_deref()) => {
            let later = place.map_or(&[][..], |at| &main[at + 1..]);
            let next = later.first().copied();
            let fresh = later
                .iter()
                .skip(1)
                .copied()
                .find(|i| i.title.release_status != "released")
                .filter(|_| next.is_some_and(|n| n.title.release_status == "released"));
            let here = parts.and_then(|p| p.items.iter().position(|i| i.title.id == t.id));
            if next.is_some() || !other_shows(here.unwrap_or(0)) {
                let of = |part| Next::of(part, today);
                found.push(Fact::Sequel {
                    next: next.map(of),
                    fresh: fresh.map(of),
                });
            }
        }
        _ => {}
    }
    if let Some(p) = parts.filter(|_| !unclear) {
        let (place, enough) = match place {
            Some(0) => (Place::First, main.len() > 1),
            Some(at) => (Place::Later(at + 1), true),
            None => (Place::Side, !main.is_empty()),
        };
        if enough && main[0].title.release_status != "anons" {
            found.push(Fact::Start {
                place,
                first: main[0],
                rest: main[1..].to_vec(),
                approximate: p.approximate,
            });
        }
    }
    found
}

fn episodes(t: &TitleDetails) -> Option<Episodes> {
    let total = t.episodes_total.filter(|n| *n > 0);
    match t.release_status.as_str() {
        _ if t.kind.as_deref() == Some("movie") => None,
        "anons" => Some(Episodes::Planned(total)),
        "ongoing" if t.episodes_aired == 0 => Some(Episodes::Planned(total)),
        "ongoing" => Some(Episodes::Out(
            t.episodes_aired,
            total.filter(|n| *n >= t.episodes_aired),
        )),
        _ => total
            .or(Some(t.episodes_aired).filter(|n| *n > 0))
            .map(Episodes::All),
    }
}

/// Сезоны и фильмы основной истории. У тайтла без франшизы — он один.
fn whole(t: &TitleDetails, main: &[&ShelfTitle], alone: bool) -> Whole {
    if main.is_empty() {
        return Whole {
            seasons: 1,
            movies: 0,
            episodes: t.episodes_total.map(Into::into),
            alone,
        };
    }
    let of = |kind: &'static str| {
        main.iter()
            .map(|i| &i.title)
            .filter(move |i| i.kind.as_deref() == Some(kind) && i.release_status != "anons")
    };
    Whole {
        seasons: of("tv").count() as i64,
        movies: of("movie").count() as i64,
        episodes: of("tv").map(|i| i.episodes_total.map(i64::from)).sum(),
        alone,
    }
}

fn answers(
    t: &TitleDetails,
    parts: Option<&Parts>,
    lang: Lang,
    now: DateTime<Utc>,
) -> TitleAnswers {
    let say = match lang {
        Lang::Ru => ru::say,
        Lang::En => en::say,
    };
    let items = facts(t, parts, lang, now)
        .iter()
        .map(|f| say(&t.name, f))
        .map(|(question, answer)| Answer { question, answer })
        .collect();
    TitleAnswers { items }
}

pub(super) async fn of_card(
    state: &AppState,
    card: &TitleCard,
    lang: Lang,
) -> Result<TitleAnswers, ApiError> {
    let t = &card.title;
    let parts = match t.franchise_id.filter(|_| t.manga.is_none()) {
        Some(id) => Some(franchise::parts(&state.db, state.providers.config(), id, lang).await?),
        None => None,
    };
    Ok(answers(t, parts.as_ref(), lang, Utc::now()))
}

/// JSON [`TitleAnswers`] для сайта.
pub async fn json(state: &AppState, id: i64, lang: Lang) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(
            key(lang, format!("answers:{id}:{}", manga_on(state))),
            async {
                let card = public_card(state, id, lang).await?;
                to_json(&of_card(state, &card, lang).await?)
            },
        )
        .await
}

/// Те же ответы в готовом HTML страницы.
pub(super) fn html(answers: &[Answer], site: Site) -> String {
    let mut out = String::new();
    if answers.is_empty() {
        return out;
    }
    let _ = write!(out, "<section><h2>{}</h2>", site.words().answers);
    for a in answers {
        let _ = write!(
            out,
            "<h3>{}</h3><p>{}</p>",
            esc(&a.question),
            esc(&a.answer)
        );
    }
    out.push_str("</section>");
    out
}
