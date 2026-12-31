//! «Новые главы» канала манги: что официально вышло накануне. Замена утреннему дайджесту: у глав нет времени выхода, поэтому говорим об уже
//! вышедшем, а не о планах. Главы собирает воркер из MangaUpdates (`docs/manga/chapters.md`).
use super::ChannelRules;
use super::{
    card::{DIVIDER, Site},
    preparation::{Edition, Job},
    rubric::Snapshot,
    titles::{self, Facts, Title, day_month, editorial_title_cols, plural},
    *,
};
use crate::services::{
    channel_table::{END, Table},
    channel_voice::{escape, signature},
};

/// Меньше тайтлов — выпуска нет.
const MIN: i64 = 3;
/// Строк в таблице: длиннее список не читают. Остальное — числом.
const SHOWN: usize = 25;
/// За сколько дней назад искать пример для теста без даты.
const EXAMPLE_DAYS: i32 = 14;

pub(super) const TASK: &str = "Ты пишешь одну реплику в телеграм-канал об аниме к ежедневному списку вышедших глав. \
Реплика стоит сразу после заголовка, перед списком. Скажи, с каким настроением ты сегодня читаешь.";

/// `d` — день выхода по Москве.
macro_rules! fresh {
    () => {
        concat!(
            "from catalog.schedule_events e join catalog.titles t on t.id=e.title_id
             where e.kind='chapter_en' and t.media_type='manga' and ",
            visible_any!("t")
        )
    };
}

pub(super) async fn collect(
    conn: &mut PgConnection,
    day: NaiveDate,
    target: Target,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let mut out = day - chrono::Duration::days(1);
    if matches!(target, Target::Preview) {
        let example: Option<NaiveDate> = sqlx::query_scalar(concat!(
            "select (e.at at time zone 'Europe/Moscow')::date as d ",
            fresh!(),
            " and e.at>=$1::date-$2::int and e.at<$1::date group by d having count(distinct t.id)>=$3 order by d desc limit 1"
        ))
        .bind(day)
        .bind(EXAMPLE_DAYS)
        .bind(MIN)
        .fetch_optional(&mut *conn)
        .await?;
        out = example.unwrap_or(out);
    }
    let found: Vec<Title> = sqlx::query_as(concat!(
        "with fresh as (select t.id,min(e.episode) as a,max(e.episode) as b ",
        fresh!(),
        " and (e.at at time zone 'Europe/Moscow')::date=$1 group by t.id)
         select ",
        editorial_title_cols!(),
        ",trim_scale(f.a::numeric)||case when f.a<f.b then '–'||trim_scale(f.b::numeric) else '' end as mark
         from fresh f join catalog.titles t on t.id=f.id order by t.members desc,t.id"
    ))
    .bind(out)
    .fetch_all(conn)
    .await?;
    if (found.len() as i64) < MIN {
        return Ok(None);
    }
    // тайтлы не занимаем: завтра у них может выйти следующая глава
    Ok(titles::snapshot(Some(&out.to_string()), found).map(|s| Snapshot { ids: vec![], ..s }))
}

fn count(n: usize) -> String {
    format!("{n} {}", plural(n as i64, "тайтл", "тайтла", "тайтлов"))
}

pub(super) async fn prepare(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<Site<'_>>,
    job: &Job,
) -> anyhow::Result<Edition> {
    let facts = Facts::read(&job.facts)?;
    anyhow::ensure!(!facts.titles.is_empty(), "empty chapters snapshot");
    let author = job.mascot()?;
    let label = count(facts.titles.len());
    let summary = format!(
        "Новые главы вышли: {label}; жанры: {}.",
        titles::genres(&facts.titles)
    );
    let task = job.rubric.channel().task(TASK);
    let (cover, remark) = tokio::join!(
        titles::cover(bin, job, ["Новые", "главы"], &label, &facts.titles),
        job.remark(db, llm, &task, summary),
    );
    let said = remark.as_deref().unwrap_or_else(|| job.fallback(author));
    let (plain, rich) = render(&facts, said, author, site);
    Ok(Edition {
        cover: Some(cover?),
        plain,
        rich,
        generated: remark.is_some(),
        remark,
        ..Edition::default()
    })
}

fn render(facts: &Facts, remark: &str, author: Mascot, site: Option<Site<'_>>) -> (String, String) {
    let day = facts.theme.as_deref().and_then(|d| d.parse().ok());
    let headline = day.map_or("Новые главы".into(), |d: NaiveDate| {
        format!("Новые главы за {}", day_month(d))
    });
    let mut plain = format!("{headline}\n{remark}\n");
    let mut rich = format!(
        "![](tg://photo?id=cover)\n\n**{headline}**\n\n{}{DIVIDER}{}",
        escape(remark),
        Table::Pair.head(&["Тайтл", "Глава"])
    );
    for t in facts.titles.iter().take(SHOWN) {
        let mark = t.mark.as_deref().unwrap_or("—");
        plain.push_str(&format!("\n{} — {mark}", t.name));
        rich.push_str(&Table::Pair.row(&[&t.link(site), mark]));
    }
    rich.push_str(END);
    let more = facts.titles.len().saturating_sub(SHOWN);
    let mut note = String::new();
    if more > 0 {
        note = format!("И ещё {}. ", count(more));
    }
    // источник в посте не пишем (решение владельца от 27.12.2026): он со ссылкой стоит на странице тайтла, куда ведёт каждое название
    note.push_str("Главы вышли официально на английском.");
    let (sign, table) = signature(author);
    plain.push_str(&format!("\n\n{note}\n\n{sign}"));
    rich.push_str(&format!("\n\n{}\n\n{table}", escape(&note)));
    (plain, rich)
}

#[cfg(test)]
mod tests {
    use super::{super::titles::tests::title, *};

    #[test]
    fn a_long_day_is_cut_and_the_source_stays_on_the_title_page() {
        let titles = (0..SHOWN + 2)
            .map(|i| Title {
                manga: true,
                mark: Some(if i == 0 { "60–62" } else { "5" }.into()),
                ..title(&format!("Т{i}"))
            })
            .collect();
        let facts = Facts {
            theme: Some("2026-12-25".into()),
            titles,
        };
        let (plain, rich) = render(&facts, "Реплика", Mascot::Yuki, None);
        assert!(
            plain.starts_with("Новые главы за 25 декабря\nРеплика\n\nТ0 — 60–62\nТ1 — 5"),
            "{plain}"
        );
        assert_eq!(rich.matches("<tr>").count(), SHOWN + 1);
        assert!(
            rich.contains("И ещё 2 тайтла\\. Главы") || rich.contains("И ещё 2 тайтла. Главы"),
            "{rich}"
        );
        assert!(plain.contains("Главы вышли официально на английском.\n"));
        assert!(!plain.contains("MangaUpdates") && !rich.contains("MangaUpdates"));
    }
}
