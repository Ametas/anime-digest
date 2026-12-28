//! Связь аниме с мангой (`docs/manga/anime-link.md`): по чему оно снято, до какой главы дошло и с какой читать дальше.
//! Связи даёт Shikimori (`catalog.anime_sources`), главы — заметки MangaUpdates (`catalog.anime_coverage`), сезоны по тайтлам раскладывает [`coverage`].

pub mod arcs;
pub mod coverage;

use anyhow::Result;
use chrono::NaiveDate;
use serde::Serialize;
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;

use super::{
    brief::{TitleBrief, TitleBriefRow},
    language,
};
use crate::{
    error::ApiError,
    services::providers::{ProvidersConfig, mangaupdates::AnimeNotes},
};
use arcs::Arcs;
use coverage::{Covered, Season};

/// Сколько первоисточников показываем: у популярных ранобэ бывает по пять адаптаций.
const SHOWN: usize = 3;
/// Аниме не по книге: манга здесь сделана по нему же, и «читать дальше» не о чем.
const NOT_FROM_A_BOOK: [&str; 6] = [
    "original",
    "game",
    "visual_novel",
    "card_game",
    "music",
    "radio",
];

/// Манга (манхва, ранобэ), по которой снято аниме.
#[derive(Debug, Serialize, ToSchema)]
pub struct AnimeSource {
    pub title: TitleBrief,
    /// Уже есть в дневнике пользователя.
    pub in_diary: bool,
    /// Какие главы рассказало именно это аниме; `null` — не знаем.
    pub coverage: Option<AnimeCoverage>,
}

/// Какие главы рассказало аниме. Данные MangaUpdates: показываем со ссылкой `url`.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct AnimeCoverage {
    pub from: Option<f64>,
    /// Глава, на которой аниме остановилось; `null` — известен только том.
    pub to: Option<f64>,
    pub volume: Option<i32>,
    /// С какой главы читать дальше; `null` — аниме дошло до конца или глава неизвестна.
    pub next: Option<f64>,
    /// Сколько глав всего: у завершённой — итог, у выходящей — последняя известная.
    pub total: Option<i32>,
    /// Аниме местами расходится с мангой: сокращает, переставляет или придумывает своё.
    pub differs: bool,
    /// Есть, если главы манхвы считают внутри сезонов: показывать нужно эти номера, а общие годятся для полосы и прогресса.
    pub in_season: Option<InSeason>,
    pub url: Option<String>,
}

/// Глава внутри сезона манхвы; пролог — нулевая.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ToSchema)]
pub struct SeasonPlace {
    pub season: u32,
    pub chapter: f64,
}

impl std::fmt::Display for SeasonPlace {
    /// «сезон 2, глава 111», «сезон 2 с начала».
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.chapter <= 1.0 {
            write!(f, "сезон {} с начала", self.season)
        } else {
            write!(f, "сезон {}, глава {}", self.season, self.chapter)
        }
    }
}

/// То же место, но со счётом глав внутри сезонов: так их нумеруют у части манхвы и сам источник, и читалки.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct InSeason {
    pub from: Option<SeasonPlace>,
    pub to: SeasonPlace,
    /// Откуда читать дальше.
    pub next: Option<SeasonPlace>,
}

/// Записывает первоисточники аниме: набор источника заменяет прежний, отметка о запросе у оставшихся сохраняется.
pub async fn store(
    tx: &mut PgConnection,
    title_id: i64,
    sources: &[String],
    origin: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "update catalog.titles set origin = $2 where id = $1 and origin is distinct from $2",
    )
    .bind(title_id)
    .bind(origin)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "delete from catalog.anime_sources where title_id = $1 and source_external_id <> all($2)",
    )
    .bind(title_id)
    .bind(sources)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into catalog.anime_sources (title_id, source_external_id) select $1, unnest($2::text[]) on conflict do nothing",
    )
    .bind(title_id)
    .bind(sources)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub async fn store_notes(db: &PgPool, title_id: i64, notes: &AnimeNotes) -> Result<()> {
    sqlx::query(
        "insert into catalog.anime_coverage (title_id, starts, ends, latest_chapter, status) values ($1, $2, $3, $4, $5)
         on conflict (title_id) do update
         set starts = excluded.starts, ends = excluded.ends, latest_chapter = excluded.latest_chapter,
             status = excluded.status, checked_at = now()",
    )
    .bind(title_id)
    .bind(&notes.start)
    .bind(&notes.end)
    .bind(notes.latest_chapter)
    .bind(&notes.status)
    .execute(db)
    .await?;
    Ok(())
}

#[derive(FromRow)]
struct SourceRow {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    in_diary: bool,
    from_a_book: bool,
    starts: Option<String>,
    ends: Option<String>,
    status: Option<String>,
    latest: Option<i32>,
    url: Option<String>,
}

#[derive(FromRow)]
struct SeasonRow {
    manga_id: i64,
    id: i64,
    name_orig: String,
    aired_on: Option<NaiveDate>,
}

/// Первоисточники аниме: сначала те, о чьих главах мы знаем, потом комиксы раньше книг, потом самые известные.
pub async fn sources(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    anime_id: i64,
) -> Result<Vec<AnimeSource>, ApiError> {
    if !cfg.manga.get() {
        return Ok(Vec::new());
    }
    let mut list = load(&mut *db.acquire().await?, Some(user_id), anime_id).await?;
    language::briefs_for(db, user_id, list.iter_mut().map(|s| &mut s.title).collect()).await?;
    Ok(list)
}

/// То же без проверки, включён ли раздел: так берёт первоисточники редакция. `user_id` нужен только отметке «в дневнике».
pub async fn load(
    conn: &mut PgConnection,
    user_id: Option<i64>,
    anime_id: i64,
) -> Result<Vec<AnimeSource>, sqlx::Error> {
    let rows: Vec<SourceRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", exists (select 1 from diary.entries e where e.user_id = $2 and e.title_id = t.id) as in_diary,
           coalesce(a.origin <> all($3), true) as from_a_book, c.starts, c.ends, c.status,
           greatest(c.latest_chapter, (select floor(max(s.episode))::int from catalog.schedule_events s
                                       where s.title_id = t.id and s.kind = 'chapter_en')) as latest,
           (select x.url from catalog.title_external_ids x where x.title_id = t.id and x.provider = 'mangaupdates' limit 1) as url
         from catalog.v_anime_sources v
         join catalog.titles a on a.id = v.anime_id
         join catalog.titles t on t.id = v.manga_id
         left join catalog.anime_coverage c on c.title_id = t.id
         where v.anime_id = $1 and ",
        visible_any!("t"),
        " order by coalesce(t.kind, '') in ('light_novel', 'novel'), t.members desc, t.id"
    ))
    .bind(anime_id)
    .bind(user_id)
    .bind(NOT_FROM_A_BOOK.as_slice())
    .fetch_all(&mut *conn)
    .await?;
    let manga: Vec<i64> = rows.iter().map(|r| r.title.t_id).collect();
    let seasons = seasons_of(conn, &manga).await?;
    let mut list: Vec<AnimeSource> = rows
        .into_iter()
        .map(|r| {
            let ours: Vec<Season> = seasons
                .iter()
                .filter(|s| s.manga_id == r.title.t_id)
                .map(|s| Season {
                    id: s.id,
                    name: s.name_orig.clone(),
                    aired_on: s.aired_on,
                })
                .collect();
            let arcs = Arcs::read(r.status.as_deref().unwrap_or_default());
            let notes = (r.starts.as_deref(), r.ends.as_deref());
            let covered = match notes {
                (Some(starts), Some(ends)) if r.from_a_book => {
                    coverage::covered(&ours, starts, ends, &arcs).remove(&anime_id)
                }
                _ => None,
            };
            let finished = matches!(
                r.title.t_release_status.as_str(),
                "released" | "discontinued"
            );
            let total = r.title.t_chapters_total.filter(|_| finished).or(r.latest);
            AnimeSource {
                in_diary: r.in_diary,
                coverage: covered.map(|c| describe(&c, &arcs, total, finished, r.url)),
                title: r.title.into(),
            }
        })
        .collect();
    list.sort_by_key(|s| s.coverage.is_none()); // порядок внутри групп сохраняется
    list.truncate(SHOWN);
    Ok(list)
}

/// Вышел ли у этой манги сериал позже данного: тогда логичнее сначала досмотреть.
pub async fn has_later_season(
    conn: &mut PgConnection,
    manga_id: i64,
    anime_id: i64,
) -> Result<bool, sqlx::Error> {
    let seasons = seasons_of(conn, &[manga_id]).await?;
    Ok(
        seasons.last().is_some_and(|s| s.id != anime_id)
            && seasons.iter().any(|s| s.id == anime_id),
    )
}

/// Начавшиеся сериалы по этой манге в порядке выхода. Фильмы, спешлы и короткие ролики сезонов не считают.
async fn seasons_of(conn: &mut PgConnection, manga: &[i64]) -> Result<Vec<SeasonRow>, sqlx::Error> {
    sqlx::query_as(
        "select v.manga_id, a.id, a.name_orig, a.aired_on
         from catalog.v_anime_sources v join catalog.titles a on a.id = v.anime_id
         where v.manga_id = any($1) and a.kind in ('tv', 'ona') and coalesce(a.duration_min, 24) >= 15 and a.release_status <> 'anons'
         order by a.aired_on nulls last, a.id",
    )
    .bind(manga)
    .fetch_all(conn)
    .await
}

fn describe(
    c: &Covered,
    arcs: &Arcs,
    total: Option<i32>,
    finished: bool,
    url: Option<String>,
) -> AnimeCoverage {
    let to = c.to.chapter;
    let place = |(season, chapter)| SeasonPlace { season, chapter };
    let in_season = c.to.own.map(|own| InSeason {
        from: c.from.as_ref().and_then(|f| f.own).map(place),
        to: place(own),
        next: if c.to.inside {
            Some(own)
        } else {
            arcs.after(own)
        }
        .map(place),
    });
    // последняя глава, о которой пишет источник, у такой манхвы — номер внутри сезона
    let total = if in_season.is_some() {
        Some(arcs.total())
    } else {
        total
    };
    // источник мог отстать: всего глав не меньше, чем рассказало аниме
    let total = total.filter(|n| to.is_none_or(|to| f64::from(*n) >= to.floor()));
    let next = to
        .map(|to| if c.to.inside { to } else { to.floor() + 1.0 })
        .filter(|next| !finished || total.is_none_or(|n| *next <= f64::from(n)));
    AnimeCoverage {
        from: c.from.as_ref().and_then(|f| f.chapter),
        to,
        volume: c.to.volume,
        next,
        total,
        differs: c.to.differs,
        in_season,
        url,
    }
}

#[cfg(test)]
mod tests {
    use super::{coverage::Place, *};

    fn stop(chapter: f64, inside: bool) -> Covered {
        let to = Place {
            chapter: Some(chapter),
            inside,
            ..Default::default()
        };
        Covered { from: None, to }
    }

    #[test]
    fn reading_goes_on_from_the_next_chapter_unless_the_story_is_over() {
        let next = |c, total, finished| describe(&c, &Arcs::default(), total, finished, None).next;
        assert_eq!(next(stop(80.0, false), Some(147), false), Some(81.0));
        assert_eq!(next(stop(81.3, false), Some(212), true), Some(82.0));
        assert_eq!(
            next(stop(56.0, true), None, false),
            Some(56.0),
            "остановились посреди главы"
        );
        assert_eq!(
            next(stop(26.0, false), Some(26), true),
            None,
            "аниме рассказало всё"
        );
        assert_eq!(
            next(stop(1150.0, false), Some(1150), false),
            Some(1151.0),
            "манга ещё выходит"
        );
    }

    #[test]
    fn a_total_smaller_than_the_anime_is_not_shown() {
        assert_eq!(
            describe(&stop(55.0, false), &Arcs::default(), Some(9), false, None).total,
            None
        );
    }
}
