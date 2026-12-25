//! Вышедшие главы манги: связь тайтла с серией MangaUpdates, события выхода и последняя глава для карточки (`docs/manga/chapters.md`).
//! Главы лежат в `catalog.schedule_events` (`chapter_en`) рядом с сериями аниме; серия источника — в `catalog.title_external_ids`.

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

use crate::{
    error::ApiError,
    services::providers::{
        ProvidersConfig,
        mangaupdates::{ChapterRelease, series_url},
    },
};

pub const PROVIDER: &str = "mangaupdates";

/// Следим ли за вышедшими главами: включены манга и источник.
pub fn is_enabled(cfg: &ProvidersConfig) -> bool {
    cfg.manga.get() && cfg.settings(PROVIDER).is_some_and(|s| s.enabled.get())
}

/// Последняя официально вышедшая глава на английском.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct LatestChapter {
    /// Номер; дробный у дополнительных глав (57.5).
    pub number: f64,
    /// Когда источник её записал.
    pub at: DateTime<Utc>,
    /// Страница серии на MangaUpdates: источник данных обязательно показываем со ссылкой.
    pub url: Option<String>,
}

/// Связывает мангу с серией источника. `by_link` — номер назвал Shikimori: он заменяет прежний, найденный по названию. Серия уже занята другим
/// тайтлом (цветное издание, переиздание) — остаётся у него: одна глава не должна приходить дважды.
pub async fn link(
    tx: &mut PgConnection,
    title_id: i64,
    series_id: &str,
    by_link: bool,
) -> Result<bool> {
    if by_link {
        sqlx::query(
            "delete from catalog.title_external_ids
             where title_id = $1 and provider = 'mangaupdates' and external_id <> $2 and origin <> 'manual'",
        )
        .bind(title_id)
        .bind(series_id)
        .execute(&mut *tx)
        .await?;
    }
    let added = sqlx::query(
        "insert into catalog.title_external_ids (title_id, provider, media_type, external_id, url, origin)
         select $1, 'mangaupdates', 'manga', $2, $3, 'crossref'
         where not exists (select 1 from catalog.title_external_ids where title_id = $1 and provider = 'mangaupdates')
         on conflict do nothing",
    )
    .bind(title_id)
    .bind(series_id)
    .bind(series_url(series_id))
    .execute(&mut *tx)
    .await?;
    Ok(added.rows_affected() > 0)
}

/// Записывает релизы серий, которые есть в каталоге; остальные пропускаются. Повтор и вторая половина главы («57b» после «57a») ничего не меняют.
pub async fn store(db: &PgPool, releases: &[ChapterRelease]) -> Result<usize> {
    let series: Vec<&str> = releases.iter().map(|r| r.series_id.as_str()).collect();
    let chapters: Vec<f64> = releases.iter().map(|r| r.chapter).collect();
    let at: Vec<DateTime<Utc>> = releases.iter().map(|r| r.at).collect();
    let done = sqlx::query(
        "insert into catalog.schedule_events (title_id, provider, kind, episode, at)
         select x.title_id, 'mangaupdates', 'chapter_en', r.chapter, min(r.at)
         from unnest($1::text[], $2::float8[], $3::timestamptz[]) as r(series, chapter, at)
         join catalog.title_external_ids x on x.provider = 'mangaupdates' and x.media_type = 'manga' and x.external_id = r.series
         group by x.title_id, r.chapter
         on conflict (title_id, provider, kind, episode) do nothing",
    )
    .bind(series)
    .bind(chapters)
    .bind(at)
    .execute(db)
    .await?;
    Ok(done.rows_affected() as usize)
}

/// Последняя глава тайтла; официальных релизов не было — `None`.
pub async fn latest(db: &PgPool, title_id: i64) -> Result<Option<LatestChapter>, ApiError> {
    let row: Option<(f64, DateTime<Utc>, Option<String>)> = sqlx::query_as(
        "select e.episode::float8, e.at, (select x.url from catalog.title_external_ids x where x.title_id = $1 and x.provider = 'mangaupdates' limit 1)
         from catalog.schedule_events e where e.title_id = $1 and e.kind = 'chapter_en'
         order by e.episode desc limit 1",
    )
    .bind(title_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(number, at, url)| LatestChapter { number, at, url }))
}
