//! «Теперь можно смотреть залпом»: завершённые сезоны, у которых озвучены все серии. Факты берём из локального каталога, модель пишет только реплику.
use super::{
    preparation::{Edition, Job},
    rubric::{Check, Snapshot},
    titles::{self, Post, Title, editorial_title_cols, plural},
    *,
};

const TASK: &str = "Ты пишешь одну реплику в телеграм-канал об аниме к подборке завершённых сезонов, у которых уже есть русская озвучка всех серий: \
их можно смотреть залпом, не дожидаясь новой серии. Реплика стоит сразу после заголовка, перед списком. Опирайся на сводку из сообщения: сколько сезонов, \
какие жанры, сколько часов займёт просмотр.";
const HEADLINE: &str = "Теперь можно смотреть залпом";
const NOTE: &str = "Русская озвучка есть у каждой серии.";
const EXAMPLE: &str = "Тестовый пример из каталога. Полнота озвучки и дата финала не проверялись.";

// Озвучены все целые номера 1..N, в том числе разными источниками. Не обещаем, что всё озвучила одна студия.
macro_rules! fully_dubbed {
    () => {
        "t.release_status='released' and t.episodes_total=(select count(distinct d.episode)
         from catalog.schedule_events d where d.title_id=t.id and d.kind='dub_ru' and d.at<=now()
         and d.episode between 1 and t.episodes_total and d.episode=trunc(d.episode))"
    };
}

pub(super) async fn collect(
    conn: &mut PgConnection,
    day: NaiveDate,
    target: Target,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let mut found = candidates(conn, day, !matches!(target, Target::Live(_))).await?;
    if found.is_empty() && matches!(target, Target::Preview) {
        found = sqlx::query_as(concat!(
            "select ",
            editorial_title_cols!(),
            ",true as example from catalog.titles t
             where t.media_type='anime' and t.release_status='released' and t.episodes_total>1 and ",
            visible!("t"),
            " order by (t.poster_url is not null) desc,t.score desc nulls last,t.id limit 1"
        ))
        .fetch_all(conn)
        .await?;
    }
    Ok(titles::snapshot(found))
}

// Финал за последние четырнадцать суток: выпуск раз в неделю, а вторая неделя подбирает то, что не вошло или не вышло в прошлый раз.
// Первыми идут самые отслеживаемые тайтлы, а не самые свежие.
async fn candidates(
    conn: &mut PgConnection,
    day: NaiveDate,
    test: bool,
) -> Result<Vec<Title>, sqlx::Error> {
    sqlx::query_as(concat!(
        "with finales as (
      select t.id,max(e.at) as finished
      from catalog.schedule_events e join catalog.titles t on t.id=e.title_id
      where e.kind in ('air_jp','dub_ru') and e.episode=t.episodes_total and e.at<=now()
      and e.at>=($1::date-13)::timestamp at time zone 'Europe/Moscow'
      and e.at<($1::date+1)::timestamp at time zone 'Europe/Moscow'
      and t.media_type='anime' and t.release_status='released' and t.episodes_total>1
      and coalesce(t.kind,'') not in ('music','pv','cm')
      and ($2 or not exists(select from hub.editorial_items i where i.rubric=$3 and i.title_id=t.id))
      and ",
        visible!("t"),
        " group by t.id)
      select ",
        editorial_title_cols!(),
        " from finales f join catalog.titles t on f.id=t.id where ",
        fully_dubbed!(),
        // для прошлой даты серии, вышедшие позже, не считаются
        " and not exists(select from catalog.schedule_events d where d.title_id=t.id and d.kind='dub_ru'
          and d.episode between 1 and t.episodes_total
          group by d.episode having min(d.at)>=($1::date+1)::timestamp at time zone 'Europe/Moscow')
      order by t.members desc,f.finished desc,t.id limit 5"
    ))
    .bind(day)
    .bind(test)
    .bind(EditorialRubric::Binge)
    .fetch_all(conn)
    .await
}

fn facts(titles: &[Title]) -> String {
    let mut genres: Vec<&str> = titles
        .iter()
        .flat_map(|t| t.genres.iter().map(String::as_str))
        .collect();
    genres.sort_unstable();
    genres.dedup();
    let minutes: i64 = titles.iter().filter_map(Title::minutes).sum();
    let mut text = format!("Сводка подборки: сезонов {}", titles.len());
    if minutes > 0 {
        text.push_str(&format!(
            "; на просмотр уйдёт часов примерно {}",
            (minutes + 30) / 60
        ));
    }
    if !genres.is_empty() {
        text.push_str(&format!("; жанры: {}", genres.join(", ")));
    }
    text.push('.');
    text
}

/// Реплика без модели: у каждого маскота две, чередуются по выпускам и правкам.
fn fallback(author: Mascot, turn: i64) -> &'static str {
    let pair = match author {
        Mascot::Aya => [
            "Только одну серию перед сном? Конечно, я тебе верю.",
            "Ждать следующую серию больше не придётся. Какое оправдание придумаешь теперь?",
        ],
        Mascot::Rei => [
            "План на вечер составлен. Осталось освободить вечер.",
            "Проверила хронометраж. Перерывы на чай в расчёт не вошли.",
        ],
        Mascot::Yuki => [
            "Приятно иногда дождаться финала и начать с самого начала.",
            "Помню, как ждали премьеру. Теперь можно забыть, какой сегодня день недели.",
        ],
        Mascot::Kai => [
            "Кто последний доберётся до титров, тот идёт за снеками!",
            "Финишная прямая начинается с кнопки «Следующая серия».",
        ],
    };
    pair[turn.rem_euclid(2) as usize]
}

pub(super) async fn prepare(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<&str>,
    job: &Job,
) -> anyhow::Result<Edition> {
    let titles = Vec::<Title>::deserialize(&job.facts)?;
    let first = titles
        .first()
        .ok_or_else(|| anyhow::anyhow!("empty binge snapshot"))?;
    let author = job.mascot()?;
    let n = titles.len();
    let label = if n > 1 {
        format!("{n} {}", plural(n as i64, "сезон", "сезона", "сезонов"))
    } else {
        first.name.clone()
    };
    let (cover, remark) = tokio::join!(
        titles::cover(
            bin,
            author,
            ["Теперь можно", "смотреть залпом"],
            &label,
            &titles
        ),
        job.remark(db, llm, TASK, facts(&titles))
    );
    let (plain, rich) = Post {
        headline: HEADLINE,
        remark: remark
            .as_deref()
            .unwrap_or_else(|| fallback(author, job.turn())),
        titles: &titles,
        with_year: false,
        note: if titles.iter().any(|t| t.example) {
            EXAMPLE
        } else {
            NOTE
        },
        author,
        site,
    }
    .render();
    Ok(Edition {
        cover: Some(cover?),
        plain,
        rich,
        remark,
    })
}

// Сверяем только захваченный выпуск, пока он заблокирован для других отправителей.
pub(super) async fn recheck(conn: &mut PgConnection, id: i64) -> Result<Check, sqlx::Error> {
    let ok: Vec<i64> = sqlx::query_scalar(concat!(
        "select t.id from hub.editorial_posts p cross join lateral jsonb_array_elements(p.facts) f
         join catalog.titles t on t.id=(f->>'id')::bigint
         where p.id=$1 and t.release_status='released'
         and t.episodes_total is not distinct from (f->>'episodes')::int and ",
        visible!("t"),
        " and case when f->>'example'='true' then p.channel is null else (",
        fully_dubbed!(),
        ") end"
    ))
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    titles::recheck(conn, id, &ok).await
}

#[cfg(test)]
mod tests {
    use super::{super::titles::tests::title, *};

    #[test]
    fn the_model_gets_a_summary_without_names() {
        let mut other = title("Секрет");
        other.genres = vec!["Комедия".into(), "Драма".into()];
        let text = facts(&[title("Тайна"), other]);
        assert_eq!(
            text,
            "Сводка подборки: сезонов 2; на просмотр уйдёт часов примерно 9; жанры: Драма, Комедия, Фантастика."
        );
    }

    #[test]
    fn template_lines_alternate() {
        for m in Mascot::ALL {
            assert_ne!(fallback(m, 1), fallback(m, 2));
            assert_eq!(fallback(m, 1), fallback(m, 3));
        }
    }
}
