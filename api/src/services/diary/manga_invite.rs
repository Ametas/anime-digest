//! Приглашение маскота почитать мангу после последней серии (`docs/manga/anime-link.md`). Кто и когда зовёт, решается здесь, а слова берутся из
//! характера маскота (`anime_mascots::character::Reading`): модель не нужна, и о сюжете маскот ничего не придумает.

use anime_core::text::plural;
use anime_mascots::{Mascot, character::Reading};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    EntryData, Status,
    entries::{self, CreateEntry, Entry},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            adaptation::{self, AnimeCoverage, AnimeSource},
            language::{self, RUSSIAN},
        },
        mascot_picks,
        providers::ProvidersConfig,
    },
};

/// Зовём, пока концовка свежа в памяти. Старые записи и импорт приглашений не рассыпают.
const FRESH_DAYS: i64 = 14;
/// С какого числа непрочитанных глав маскот говорит, что их много.
const MANY_LEFT: i32 = 20;

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct MangaInvite {
    pub mascot: Mascot,
    pub line: String,
    /// К какой манге зовёт: первая в `adapted_from`.
    pub manga_id: i64,
    /// С какой главы предлагает читать; `null` — известен только том, остаётся добавить мангу и читать с начала.
    pub next: Option<f64>,
    /// Аниме разошлось с первоисточником: главным стоит предложить чтение с начала.
    pub from_start: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InviteAnswer {
    /// Читать с главы, на которой остановилось аниме: прежние отмечаются знакомыми.
    Continue,
    /// Читать с начала.
    Start,
    /// Не сейчас: к этой манге больше не зовём.
    Later,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AnswerInvite {
    pub answer: InviteAnswer,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InviteAnswered {
    /// Ответ маскота и запись о манге; пусто после «не сейчас».
    pub line: Option<String>,
    pub mascot: Option<Mascot>,
    pub entry: Option<Entry>,
}

/// Есть ли что читать после аниме: известна следующая глава или хотя бы том, и он не последний.
fn goes_on(source: &AnimeSource, c: &AnimeCoverage) -> bool {
    let last = source.title.manga.as_ref().and_then(|m| m.volumes_total);
    c.next.is_some() || c.to.is_none() && c.volume.is_some_and(|v| last.is_none_or(|n| v < n))
}

/// Зовёт тот, кто посоветовал это аниме, а если никто — маскот дня.
fn host(advised: Option<Mascot>) -> Mascot {
    advised.unwrap_or_else(|| Mascot::today(Utc::now()))
}

/// Реплики маскота на языке человека.
fn words(m: Mascot, lang: &str) -> &'static Reading {
    let c = m.character();
    if lang == RUSSIAN {
        &c.reading
    } else {
        &c.english.reading
    }
}

fn say(line: &str, c: &AnimeCoverage, lang: &str) -> String {
    let number = |n: Option<f64>| n.map_or(0, |n| n.floor() as i32);
    let left = c.total.unwrap_or(0) - number(c.to);
    line.replace("{to}", &number(c.to).to_string())
        .replace("{next}", &number(c.next).to_string())
        .replace("{volume}", &c.volume.unwrap_or(0).to_string())
        .replace("{left}", &chapters(left, lang))
}

fn chapters(n: i32, lang: &str) -> String {
    if lang != RUSSIAN {
        return format!("{n} chapter{}", if n == 1 { "" } else { "s" });
    }
    format!("{n} {}", plural(n.into(), "глава", "главы", "глав"))
}

/// Приглашение для карточки аниме `anime_id`. `sources` — его первоисточники в порядке карточки.
pub async fn offer(
    db: &PgPool,
    user_id: i64,
    anime_id: i64,
    entry: &EntryData,
    sources: &[AnimeSource],
) -> Result<Option<MangaInvite>, ApiError> {
    let fresh = entry
        .finished_at
        .is_some_and(|at| at > Utc::now() - Duration::days(FRESH_DAYS));
    let Some((source, c)) = sources
        .first()
        .and_then(|s| Some((s, s.coverage.as_ref()?)))
        .filter(|(s, c)| !s.in_diary && goes_on(s, c))
        .filter(|_| fresh && entry.status == Status::Completed)
    else {
        return Ok(None);
    };
    let manga_id = source.title.id;
    if adaptation::has_later_season(&mut *db.acquire().await?, manga_id, anime_id).await? {
        return Ok(None);
    }
    let declined: bool = sqlx::query_scalar(
        "select exists (select 1 from diary.manga_invites_declined where user_id = $1 and title_id = $2)",
    )
    .bind(user_id)
    .bind(manga_id)
    .fetch_one(db)
    .await?;
    if declined {
        return Ok(None);
    }
    let mascot = host(entry.advised_by);
    let lang = language::of_user(db, user_id).await?;
    let words = words(mascot, &lang);
    let many = c.total.unwrap_or(0) - c.to.map_or(0, |n| n.floor() as i32) >= MANY_LEFT;
    let line = match c.next {
        None => words.volume,
        Some(_) if c.differs => words.differs,
        // общие номера глав читателю такой манхвы ничего не скажут, а место стоит на кнопке
        Some(_) if c.in_season.is_some() => words.seasons[0],
        Some(_) => words.ask[usize::from(many && anime_id % 2 == 1)],
    };
    Ok(Some(MangaInvite {
        mascot,
        line: say(line, c, &lang),
        manga_id,
        next: c.next,
        from_start: c.differs || c.next.is_none(),
    }))
}

/// Ответ на приглашение. Согласие добавляет мангу в «Читаю» и засчитывается маскоту как совет.
pub async fn answer(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    anime_id: i64,
    answer: InviteAnswer,
) -> Result<InviteAnswered, ApiError> {
    let sources = adaptation::sources(db, cfg, user_id, anime_id).await?;
    let (source, c) = sources
        .first()
        .and_then(|s| Some((s, s.coverage.as_ref()?)))
        .ok_or_else(|| ApiError::NotFound("there is nothing to read after this title".into()))?;
    let manga_id = source.title.id;
    if answer == InviteAnswer::Later {
        sqlx::query(
            "insert into diary.manga_invites_declined (user_id, title_id) values ($1, $2) on conflict do nothing",
        )
        .bind(user_id)
        .bind(manga_id)
        .execute(db)
        .await?;
        return Ok(InviteAnswered {
            line: None,
            mascot: None,
            entry: None,
        });
    }
    let advised = mascot_picks::advisers(&mut *db.acquire().await?, user_id, &[anime_id])
        .await?
        .remove(&anime_id);
    let mascot = host(advised);
    // отметка главы: та, что перед следующей (остановились посреди главы — её дочитывают)
    let known = match (answer, c.next) {
        (InviteAnswer::Continue, Some(next)) => (next.ceil() as i32 - 1).max(0),
        _ => 0,
    };
    mascot_picks::remember(db, user_id, mascot, &[manga_id]).await?;
    let request = CreateEntry {
        title_id: manga_id,
        status: Some(Status::Watching),
        progress: Some(known),
        progress_volumes: None,
        rating: None,
        note: None,
    };
    let made = entries::create_with(db, user_id, request, None, known).await?;
    let lang = language::of_user(db, user_id).await?;
    let words = words(mascot, &lang);
    let line = match (known > 0, c.in_season.is_some()) {
        (true, true) => words.seasons[1],
        (true, false) => words.accepted,
        (false, _) => words.started,
    };
    Ok(InviteAnswered {
        line: Some(say(line, c, &lang)),
        mascot: Some(mascot),
        entry: Some(made.entry),
    })
}
