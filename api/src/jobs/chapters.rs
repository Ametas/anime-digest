//! Вышедшие главы манги (`docs/manga/chapters.md`), пока манга и источник включены:
//!
//! * [`sync_feed`] — лента релизов источника: одна страница (сегодня и вчера) раз в полчаса, после простоя — столько страниц, сколько пропущено;
//! * [`link_series`] — серии для выходящей манги, на которую Shikimori сослался по-старому: по одной, поиском по названию;
//! * [`load_history`] — последние главы для манги из дневников: лента отдаёт только новое;
//! * [`load_coverage`] — до какой главы дошло аниме, снятое по этой манге (`docs/manga/anime-link.md`).

use anyhow::Result;
use sqlx::PgPool;

use crate::services::{
    catalog::{
        adaptation,
        chapters::{self, PROVIDER},
    },
    providers::{
        Call, Provider, ProviderError, Registry,
        mangaupdates::{AnimeNotes, pick_series},
    },
};

const FEED_KEY: &str = "mangaupdates:feed";
/// Дальше двух недель назад за пропущенным не ходим.
const MAX_PAGES: u32 = 7;
/// Сколько серий ищем и сколько историй загружаем за прогон: это поисковые запросы, у источника они самые дорогие.
const PER_RUN: i64 = 4;

/// Манга `t`, по которой снято аниме из чьего-то дневника или из самых известных: ради остальных источник не беспокоим.
macro_rules! has_known_anime {
    () => {
        "exists (select 1 from catalog.v_anime_sources v join catalog.titles a on a.id = v.anime_id
                 where v.manga_id = t.id
                   and (a.members >= (select min(top.members) from (select members from catalog.titles
                                      where media_type = 'anime' order by members desc limit 1000) top)
                        or exists (select 1 from diary.entries e where e.title_id = a.id)))"
    };
}

fn stop(job: &str, err: &ProviderError) {
    tracing::warn!(provider = PROVIDER, job, error = %err, "provider is not available now, run stopped");
}

/// Источник, если он и манга включены.
fn source(reg: &Registry) -> Option<std::sync::Arc<dyn Provider>> {
    reg.get(PROVIDER)
        .filter(|_| chapters::is_enabled(reg.config()))
}

/// Страниц ленты (по два дня), чтобы закрыть `hours` часов простоя; `None` — читаем впервые.
fn pages(hours: Option<f64>) -> u32 {
    let Some(hours) = hours else { return MAX_PAGES };
    // первая страница — сегодня и вчера; граница суток у источника по Тихому океану, поэтому запас в день
    let missed = (hours / 24.0 - 1.0).max(0.0) / 2.0;
    (1 + missed.ceil() as u32).min(MAX_PAGES)
}

pub async fn sync_feed(db: &PgPool, reg: &Registry) -> Result<usize> {
    let Some(p) = source(reg) else { return Ok(0) };
    let Some(feed) = p.chapters() else {
        return Ok(0);
    };
    let age: Option<f64> = sqlx::query_scalar(
        "select extract(epoch from now() - updated_at)::float8 / 3600 from catalog.sync_state where key = $1",
    )
    .bind(FEED_KEY)
    .fetch_optional(db)
    .await?;
    let mut saved = 0;
    // от старых к новым: оборвалось посередине — отметки нет, и следующий прогон начнёт с того же места
    for page in (1..=pages(age)).rev() {
        match feed.releases(Call::worker(), page).await {
            Ok(list) => saved += chapters::store(db, &list).await?,
            Err(err) => {
                stop("chapter_feed", &err);
                return Ok(saved);
            }
        }
    }
    sqlx::query(
        "insert into catalog.sync_state (key, value) values ($1, '{}'::jsonb)
         on conflict (key) do update set updated_at = now()",
    )
    .bind(FEED_KEY)
    .execute(db)
    .await?;
    Ok(saved)
}

#[derive(sqlx::FromRow)]
struct Unlinked {
    id: i64,
    name_orig: String,
    names: Vec<String>,
    year: Option<i32>,
}

/// Поиск серий по названию: выходящая манга и та, по которой снято известное аниме. Сначала манга из дневников, потом самая известная; ненайденную ищем снова через три месяца. Новеллы не ищем: главы у них свои.
pub async fn link_series(db: &PgPool, reg: &Registry) -> Result<usize> {
    let Some(p) = source(reg) else { return Ok(0) };
    let Some(feed) = p.chapters() else {
        return Ok(0);
    };
    let due: Vec<Unlinked> = sqlx::query_as(concat!(
        "select t.id, t.name_orig, extract(year from t.aired_on)::int as year,
                array(select n.name from catalog.title_names n where n.title_id = t.id) || t.name_orig as names
         from catalog.titles t
         left join catalog.chapter_lookups l on l.title_id = t.id
         where t.media_type = 'manga' and (t.release_status = 'ongoing' or ",
        has_known_anime!(),
        ") and ",
        visible_any!("t"),
        " and coalesce(t.kind, '') not in ('light_novel', 'novel', 'doujin')
           and (l.searched_at is null or l.searched_at < now() - interval '90 days')
           and exists (select 1 from catalog.source_records r where r.title_id = t.id and r.media_type = 'manga' and r.payload ->> 'chapters_id' = '')
           and not exists (select 1 from catalog.title_external_ids x where x.title_id = t.id and x.provider = 'mangaupdates')
         order by exists (select 1 from diary.entries e where e.title_id = t.id) desc, t.members desc, t.id
         limit $1"
    ))
    .bind(PER_RUN)
    .fetch_all(db)
    .await?;
    let mut linked = 0;
    for t in due {
        let hits = match feed.find_series(Call::worker(), &t.name_orig).await {
            Ok(hits) => hits,
            Err(ProviderError::NotFound) => Vec::new(),
            Err(err) => {
                stop("chapter_series", &err);
                break;
            }
        };
        let mut tx = db.begin().await?;
        if let Some(series) = pick_series(&t.names, t.year, &hits) {
            linked += usize::from(chapters::link(&mut tx, t.id, &series, false).await?);
        }
        sqlx::query(
            "insert into catalog.chapter_lookups (title_id, searched_at) values ($1, now())
             on conflict (title_id) do update set searched_at = now()",
        )
        .bind(t.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }
    Ok(linked)
}

/// Последние главы выходящей манги из дневников, один раз на тайтл: без них карточка молчала бы до следующей главы.
pub async fn load_history(db: &PgPool, reg: &Registry) -> Result<usize> {
    let Some(p) = source(reg) else { return Ok(0) };
    let Some(feed) = p.chapters() else {
        return Ok(0);
    };
    let due: Vec<(i64, String)> = sqlx::query_as(concat!(
        "select t.id, x.external_id from catalog.titles t
         join catalog.title_external_ids x on x.title_id = t.id and x.provider = 'mangaupdates'
         left join catalog.chapter_lookups l on l.title_id = t.id
         where t.media_type = 'manga' and t.release_status = 'ongoing' and l.history_at is null and ",
        visible_any!("t"),
        " and exists (select 1 from diary.entries e where e.title_id = t.id)
         order by t.members desc, t.id limit $1"
    ))
    .bind(PER_RUN)
    .fetch_all(db)
    .await?;
    let mut saved = 0;
    for (title_id, series) in due {
        match feed.series_releases(Call::worker(), &series).await {
            Ok(list) => saved += chapters::store(db, &list).await?,
            Err(ProviderError::NotFound) => {}
            Err(err) => {
                stop("chapter_history", &err);
                break;
            }
        }
        sqlx::query(
            "insert into catalog.chapter_lookups (title_id, history_at) values ($1, now())
             on conflict (title_id) do update set history_at = now()",
        )
        .bind(title_id)
        .execute(db)
        .await?;
    }
    Ok(saved)
}

/// До каких глав дошло аниме: раз в месяц на мангу. Источник просит не копировать его целиком, поэтому спрашиваем только о том, что у нас смотрят.
pub async fn load_coverage(db: &PgPool, reg: &Registry) -> Result<usize> {
    let Some(p) = source(reg) else { return Ok(0) };
    let Some(feed) = p.chapters() else {
        return Ok(0);
    };
    let due: Vec<(i64, String)> = sqlx::query_as(concat!(
        "select t.id, x.external_id from catalog.titles t
         join catalog.title_external_ids x on x.title_id = t.id and x.provider = 'mangaupdates'
         left join catalog.anime_coverage c on c.title_id = t.id
         where t.media_type = 'manga' and (c.checked_at is null or c.checked_at < now() - interval '30 days') and ",
        visible_any!("t"),
        " and ",
        has_known_anime!(),
        " order by c.checked_at nulls first, t.members desc, t.id limit $1"
    ))
    .bind(PER_RUN)
    .fetch_all(db)
    .await?;
    let mut saved = 0;
    for (title_id, series) in due {
        let notes = match feed.anime_notes(Call::worker(), &series).await {
            Ok(notes) => notes,
            Err(ProviderError::NotFound) => AnimeNotes::default(),
            Err(err) => {
                stop("anime_coverage", &err);
                break;
            }
        };
        saved += usize::from(!notes.end.is_empty());
        adaptation::store_notes(db, title_id, &notes).await?;
    }
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::pages;

    #[test]
    fn missed_days_are_read_and_a_fresh_start_looks_two_weeks_back() {
        assert_eq!(pages(None), 7);
        for (hours, want) in [
            (0.5, 1),
            (23.0, 1),
            (30.0, 2),
            (72.0, 2),
            (80.0, 3),
            (5000.0, 7),
        ] {
            assert_eq!(pages(Some(hours)), want, "{hours}");
        }
    }
}
