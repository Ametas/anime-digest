//! «После финала» канала манги: сезон досмотрен, а манга рассказывает больше. Аниме закончилось недавно, для каждого известно, с какой главы
//! читать дальше (`docs/manga/anime-link.md`).
use super::{
    card::Site,
    listing::Listing,
    preparation::{Edition, Job},
    rubric::Snapshot,
    titles::{self, Facts, Title, editorial_title_cols, plural},
    *,
};
use crate::services::catalog::adaptation;

const MIN: usize = 2;
const LIMIT: usize = 4;
/// Самых известных сезонов смотрим столько: у части глава неизвестна или уже вышло продолжение.
const CANDIDATES: i64 = 40;
/// Начался не раньше: сезон идёт три месяца, и ещё столько же о нём помнят.
const FRESH_DAYS: i32 = 240;

const TASK: &str = "Ты пишешь одну реплику в телеграм-канал об аниме к подборке: недавние сезоны аниме закончились, а в манге история идёт дальше, \
и для каждой указано, с какой главы читать. Реплика стоит сразу после заголовка, перед списком. Позови читать дальше так, как позовёшь только ты.";

pub(super) async fn collect(
    conn: &mut PgConnection,
    day: NaiveDate,
    target: Target,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let seasons: Vec<(i64, String)> = sqlx::query_as(concat!(
        "select t.id,coalesce(nullif(t.name_ru,''),t.name_orig) from catalog.titles t
         where t.media_type='anime' and t.release_status='released' and t.kind in ('tv','ona')
         and t.aired_on between $1::date-$2::int and $1 and ",
        visible!("t"),
        " and exists(select from catalog.v_anime_sources v join catalog.anime_coverage c on c.title_id=v.manga_id where v.anime_id=t.id)
         order by t.members desc,t.id limit $3"
    ))
    .bind(day)
    .bind(FRESH_DAYS)
    .bind(CANDIDATES)
    .fetch_all(&mut *conn)
    .await?;
    let mut picked: Vec<(i64, String)> = Vec::new();
    for (anime, name) in seasons {
        if picked.len() == LIMIT {
            break;
        }
        let Some((manga, mark)) = next_chapter(conn, anime, &name).await? else {
            continue;
        };
        if picked.iter().any(|p| p.0 == manga) || (target.live() && taken(conn, manga).await?) {
            continue;
        }
        picked.push((manga, mark));
    }
    if picked.len() < MIN {
        return Ok(None);
    }
    let ids: Vec<i64> = picked.iter().map(|p| p.0).collect();
    let mut found: Vec<Title> = sqlx::query_as(concat!(
        "select ",
        editorial_title_cols!(),
        " from catalog.titles t where t.id=any($1) order by array_position($1,t.id)"
    ))
    .bind(&ids)
    .fetch_all(conn)
    .await?;
    for t in &mut found {
        t.mark = picked.iter().find(|p| p.0 == t.id).map(|p| p.1.clone());
    }
    Ok(titles::snapshot(None, found))
}

/// Манга сезона и строка о том, откуда читать; `None` — глава неизвестна, история рассказана вся или уже вышел следующий сезон.
async fn next_chapter(
    conn: &mut PgConnection,
    anime: i64,
    name: &str,
) -> Result<Option<(i64, String)>, sqlx::Error> {
    let sources = adaptation::load(conn, None, anime).await?;
    let Some((manga, c)) = sources
        .first()
        .and_then(|s| Some((s.title.id, s.coverage.as_ref()?)))
    else {
        return Ok(None);
    };
    let (Some(to), Some(next)) = (c.to, c.next) else {
        return Ok(None);
    };
    if adaptation::has_later_season(conn, manga, anime).await? {
        return Ok(None);
    }
    let differs = if c.differs {
        ". Аниме местами отличается"
    } else {
        ""
    };
    Ok(Some((
        manga,
        match c.in_season.as_ref().and_then(|s| Some((s.to, s.next?))) {
            Some((to, next)) => format!(
                "Аниме «{name}» остановилось: сезон {}, глава {}. Дальше: {next}{differs}",
                to.season, to.chapter
            ),
            None => {
                format!("Аниме «{name}» дошло до главы {to}, читать с главы {next}{differs}")
            }
        },
    )))
}

/// О манге уже писали в подборках.
async fn taken(conn: &mut PgConnection, manga: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("select exists(select from hub.editorial_items where title_id=$1)")
        .bind(manga)
        .fetch_one(conn)
        .await
}

pub(super) async fn prepare(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<Site<'_>>,
    job: &Job,
) -> anyhow::Result<Edition> {
    let snapshot = Facts::read(&job.facts)?;
    let n = snapshot.titles.len() as i64;
    anyhow::ensure!(n > 0, "empty read-on snapshot");
    Listing {
        headline: "Аниме закончилось, история продолжается",
        cover: ["После", "финала"],
        label: &format!("{n} {}", plural(n, "история", "истории", "историй")),
        task: &job.rubric.channel().task(TASK),
        summary: format!("Историй {n}; жанры: {}.", titles::genres(&snapshot.titles)),
        with_year: true,
        note: "Номера глав по данным MangaUpdates.",
        snapshot,
    }
    .edition(db, llm, bin, site, job)
    .await
}
