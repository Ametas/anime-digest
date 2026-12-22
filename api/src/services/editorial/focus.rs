//! «В фокусе недели»: премьеры и финалы ближайших семи дней из локального расписания, самые отслеживаемые — первыми в отборе.
use super::{
    preparation::{Edition, Job},
    rubric::{Check, Snapshot},
    titles::{self, Event, Facts, Post, Title, editorial_title_cols, plural},
    *,
};

const TASK: &str = "Ты пишешь одну реплику в телеграм-канал об аниме к обзору недели: какие премьеры и финалы ждут в ближайшие семь дней. \
Реплика стоит сразу после заголовка, перед списком. Опирайся на сводку из сообщения: чего больше — начал или прощаний.";
const NOTE: &str = "Даты эфира в Японии, время московское. Перевод может выйти позже.";

// Завтра и ещё шесть дней: понедельничное утро уже показал дайджест. Тайтлы не резервируем, премьера и финал одного сезона — разные события.
macro_rules! events {
    () => {
        "catalog.schedule_events e on e.title_id=t.id and e.kind='air_jp'
         and (e.episode=1 or (t.episodes_total>1 and e.episode=t.episodes_total))"
    };
}

pub(super) async fn collect(
    conn: &mut PgConnection,
    day: NaiveDate,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let mut found: Vec<Title> = sqlx::query_as(concat!(
        "select ",
        editorial_title_cols!(),
        ",min(e.at at time zone 'Europe/Moscow')::date as day,
          (array_agg(e.episode=1 order by e.at))[1] as premiere
        from catalog.titles t join ",
        events!(),
        " and e.at>=($1::date+1)::timestamp at time zone 'Europe/Moscow'
          and e.at<($1::date+8)::timestamp at time zone 'Europe/Moscow'
        where t.media_type='anime' and coalesce(t.kind,'') not in ('music','pv','cm') and ",
        visible!("t"),
        " group by t.id order by t.members desc,t.id limit 5"
    ))
    .bind(day)
    .fetch_all(conn)
    .await?;
    found.sort_by_key(|t| t.event.day);
    let snapshot = titles::snapshot(None, found);
    Ok(snapshot.map(|s| Snapshot { ids: vec![], ..s }))
}

fn facts(titles: &[Title]) -> String {
    let premieres = titles.iter().filter(|t| t.event.premiere).count();
    format!(
        "Сводка недели: премьер {premieres}, финалов {}; жанры: {}.",
        titles.len() - premieres,
        titles::genres(titles)
    )
}

pub(super) async fn prepare(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<&str>,
    job: &Job,
) -> anyhow::Result<Edition> {
    let list = Facts::read(&job.facts)?.titles;
    anyhow::ensure!(!list.is_empty(), "empty focus snapshot");
    let author = job.mascot()?;
    let n = list.len() as i64;
    let caption = format!("{n} {}", plural(n, "событие", "события", "событий"));
    let (cover, remark) = tokio::join!(
        titles::cover(bin, author, ["В фокусе", "недели"], &caption, &list),
        job.remark(db, llm, TASK, facts(&list))
    );
    let (plain, rich) = Post {
        headline: "В фокусе недели",
        remark: remark.as_deref().unwrap_or_else(|| job.fallback(author)),
        titles: &list,
        with_year: false,
        note: NOTE,
        author,
        site,
    }
    .render();
    Ok(Edition {
        cover: Some(cover?),
        plain,
        rich,
        generated: remark.is_some(),
        remark,
        essay: None,
        facts: None,
    })
}

/// Событие должно остаться в тот же день: при переносе тайтл выпадает и пост снова идёт на одобрение.
pub(super) async fn recheck(conn: &mut PgConnection, id: i64) -> Result<Check, sqlx::Error> {
    let facts = Facts::load(conn, id).await?;
    let ok: Vec<(i64, NaiveDate, bool)> = sqlx::query_as(concat!(
        "select t.id,(e.at at time zone 'Europe/Moscow')::date,e.episode=1 from catalog.titles t join ",
        events!(),
        " where t.id=any($1) and ",
        visible!("t")
    ))
    .bind(facts.ids())
    .fetch_all(conn)
    .await?;
    Ok(facts.keep(|t| {
        ok.iter().any(|(id, day, premiere)| {
            Event {
                day: Some(*day),
                premiere: *premiere,
            } == t.event
                && *id == t.id
        })
    }))
}
