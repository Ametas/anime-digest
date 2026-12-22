//! Подборки по каталогу: «Что посмотреть на выходных» (тема недели) и «За пределами популярного» (высокая оценка, мало зрителей).
//! Отбирает код по жанрам, оценке и длительности; модель пишет только реплику. Порядок случайный, но постоянный в пределах дня.
use super::{
    preparation::{Edition, Job},
    rubric::{Check, Snapshot},
    titles::{self, Facts, Post, Title, editorial_title_cols, plural},
    *,
};
use chrono::Datelike;

/// Меньше тайтлов подборкой не считаем: берём следующую тему или пропускаем день.
const MIN: usize = 3;

struct Theme {
    code: &'static str,
    /// Продолжение заголовка «Что посмотреть на выходных: …».
    title: &'static str,
    /// Пояснение для модели.
    mood: &'static str,
    /// Коды жанров каталога: нужен хотя бы один из `any` и ни одного из `none`.
    any: &'static [&'static str],
    none: &'static [&'static str],
}

/// Темы сменяются по неделям. Жанры есть у любого тайтла источника, в отличие от разметки тегами.
const THEMES: &[Theme] = &[
    Theme {
        code: "light",
        title: "вечер без забот",
        mood: "лёгкое и смешное, чтобы выдохнуть после недели",
        any: &["comedy", "slice_of_life", "cgdct", "iyashikei"],
        none: &[
            "horror",
            "psychological",
            "suspense",
            "thriller",
            "drama",
            "ecchi",
            "gore",
        ],
    },
    Theme {
        code: "think",
        title: "загадки на два вечера",
        mood: "детективы и психологические истории, где приходится думать",
        any: &["mystery", "detective", "psychological"],
        none: &["ecchi", "harem", "slice_of_life"],
    },
    Theme {
        code: "road",
        title: "дальняя дорога",
        mood: "приключения и путешествия по чужим мирам",
        any: &["adventure"],
        none: &["horror", "ecchi", "harem", "gore"],
    },
    Theme {
        code: "love",
        title: "истории о любви",
        mood: "романтика, где чувства важнее недоразумений",
        any: &["romance"],
        none: &["horror", "ecchi", "harem", "gore"],
    },
    Theme {
        code: "future",
        title: "взгляд в будущее",
        mood: "научная фантастика, техника и космос",
        any: &["sci_fi", "space", "mecha"],
        none: &["ecchi", "harem"],
    },
    Theme {
        code: "tears",
        title: "повод достать платок",
        mood: "драмы, после которых хочется помолчать",
        any: &["drama"],
        none: &["comedy", "ecchi", "harem", "horror"],
    },
    Theme {
        code: "nerves",
        title: "для крепких нервов",
        mood: "ужасы и триллеры, которые лучше не смотреть в одиночку",
        any: &["horror", "suspense", "thriller"],
        none: &["ecchi", "harem", "comedy"],
    },
    Theme {
        code: "sport",
        title: "спортивный азарт",
        mood: "спорт, соревнования и командный дух",
        any: &["sports", "team_sports", "combat_sports", "racing"],
        none: &["ecchi", "harem"],
    },
];

fn theme(facts: &Facts) -> Option<&'static Theme> {
    let code = facts.theme.as_deref()?;
    THEMES.iter().find(|t| t.code == code)
}

/// Условия отбора. Популярность — место тайтла среди вышедших по числу зрителей, от 0 до 1: шкала не зависит от размера каталога.
struct Filter<'a> {
    any: &'a [&'a str],
    none: &'a [&'a str],
    score: f64,
    popularity: (f64, f64),
    /// Наибольшее время просмотра, минут.
    minutes: i32,
    limit: i64,
}

/// Продолжение или побочный тайтл франшизы (тайтл — `t`).
macro_rules! sequel {
    () => {
        "exists(select from catalog.franchise_titles own
           left join catalog.franchise_titles other on other.franchise_id=own.franchise_id and other.title_id<>own.title_id
           left join catalog.titles o on o.id=other.title_id
           where own.title_id=t.id and (own.side_story is true
             or (o.media_type='anime' and other.side_story is not true and (o.aired_on,o.id)<(t.aired_on,t.id))))"
    };
}
pub(super) use sequel;

// Начало истории (не продолжение и не побочный тайтл), один тайтл на франшизу, с постером и описанием.
// Дешёвые условия — первым шагом (`fit`): иначе жанры и франшизы проверяются по всему каталогу.
// Для боевого выпуска не повторяем то, что уже выходило в любой рубрике.
async fn select(
    conn: &mut PgConnection,
    f: Filter<'_>,
    seed: &str,
    test: bool,
) -> Result<Vec<Title>, sqlx::Error> {
    sqlx::query_as(concat!(
        "with ranked as (
      select t.id,percent_rank() over (order by t.members) as popularity from catalog.titles t
      where t.media_type='anime' and t.release_status='released' and t.members>0 and ",
        visible!("t"),
        "), fit as materialized (
      select t.id from ranked r join catalog.titles t on t.id=r.id
      where r.popularity between $4 and $5 and t.score>=$3
      and t.kind in ('tv','movie','ona','ova') and t.poster_url is not null and char_length(t.description)>=60
      and t.duration_min*greatest(t.episodes_total,1) between 60 and $6
      and ($8 or not exists(select from hub.editorial_items i where i.title_id=t.id)))
      select ",
        editorial_title_cols!(),
        " from fit join catalog.titles t on t.id=fit.id
      where (cardinality($1::text[])=0 or exists(select from catalog.title_genres x join catalog.genres g on g.id=x.genre_id
           where x.title_id=t.id and g.code=any($1)))
      and not exists(select from catalog.title_genres x join catalog.genres g on g.id=x.genre_id
           where x.title_id=t.id and g.code=any($2))
      and not ",
        sequel!(),
        "
      order by md5($7||t.id) limit $9"
    ))
    .bind(f.any)
    .bind(f.none)
    .bind(f.score)
    .bind(f.popularity.0)
    .bind(f.popularity.1)
    .bind(f.minutes)
    .bind(seed)
    .bind(test)
    .bind(f.limit)
    .fetch_all(conn)
    .await
}

pub(super) async fn weekend(
    conn: &mut PgConnection,
    day: NaiveDate,
    target: Target,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let test = !matches!(target, Target::Live(_));
    let first = day.iso_week().week() as usize;
    for step in 0..THEMES.len() {
        let theme = &THEMES[(first + step) % THEMES.len()];
        let filter = Filter {
            any: theme.any,
            none: theme.none,
            score: 7.4,
            popularity: (0.4, 1.0),
            minutes: 13 * 25,
            limit: 4,
        };
        let found = select(conn, filter, &day.to_string(), test).await?;
        if found.len() >= MIN {
            return Ok(titles::snapshot(Some(theme.code), found));
        }
    }
    Ok(None)
}

pub(super) async fn hidden(
    conn: &mut PgConnection,
    day: NaiveDate,
    target: Target,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let filter = Filter {
        any: &[],
        none: &["ecchi", "harem"],
        score: 7.2,
        // самый низ не берём: у оценки слишком мало голосов
        popularity: (0.15, 0.6),
        minutes: 26 * 25,
        limit: MIN as i64,
    };
    let test = !matches!(target, Target::Live(_));
    let found = select(conn, filter, &day.to_string(), test).await?;
    Ok(if found.len() < MIN {
        None
    } else {
        titles::snapshot(None, found)
    })
}

const WEEKEND: &str = "Ты пишешь одну реплику в телеграм-канал об аниме к пятничной подборке на выходные: несколько законченных историй на одну тему. \
Реплика стоит сразу после заголовка, перед списком. Обыграй тему подборки и то, зачем она тебе самой по душе.";
const HIDDEN: &str = "Ты пишешь одну реплику в телеграм-канал об аниме к подборке малоизвестных, но высоко оценённых тайтлов: их легко пропустить. \
Реплика стоит сразу после заголовка, перед списком. Объясни своим отношением, почему стоит выйти за пределы популярного.";

fn facts(facts: &Facts) -> String {
    let years = facts.titles.iter().filter_map(|t| t.year);
    let mut text = match theme(facts) {
        Some(t) => format!("Тема подборки — «{}»: {}. ", t.title, t.mood),
        None => String::new(),
    };
    text.push_str(&format!("Тайтлов {}", facts.titles.len()));
    if let (Some(from), Some(to)) = (years.clone().min(), years.max()) {
        text.push_str(&format!("; годы выхода с {from} по {to}"));
    }
    let genres = titles::genres(&facts.titles);
    if !genres.is_empty() {
        text.push_str(&format!("; жанры: {genres}"));
    }
    text.push('.');
    text
}

pub(super) async fn prepare(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<&str>,
    job: &Job,
) -> anyhow::Result<Edition> {
    let snapshot = Facts::read(&job.facts)?;
    let list = &snapshot.titles;
    anyhow::ensure!(!list.is_empty(), "empty picks snapshot");
    let author = job.mascot()?;
    let count = format!(
        "{} {}",
        list.len(),
        plural(list.len() as i64, "тайтл", "тайтла", "тайтлов")
    );
    let (lines, caption, headline, task) = match theme(&snapshot) {
        Some(t) => (
            ["Что посмотреть", "на выходных"],
            titles::capitalize(t.title),
            format!("Что посмотреть на выходных: {}", t.title),
            WEEKEND,
        ),
        None => (
            ["За пределами", "популярного"],
            count,
            "За пределами популярного".to_owned(),
            HIDDEN,
        ),
    };
    let (cover, remark) = tokio::join!(
        titles::cover(bin, author, lines, &caption, list),
        job.remark(db, llm, task, facts(&snapshot))
    );
    let (plain, rich) = Post {
        headline: &headline,
        remark: remark.as_deref().unwrap_or_else(|| job.fallback(author)),
        titles: list,
        with_year: true,
        note: "",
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

/// Подборке достаточно, чтобы тайтл оставался видимым и вышедшим.
pub(super) async fn recheck(conn: &mut PgConnection, id: i64) -> Result<Check, sqlx::Error> {
    let facts = Facts::load(conn, id).await?;
    let ok: Vec<i64> = sqlx::query_scalar(concat!(
        "select t.id from catalog.titles t where t.id=any($1) and t.release_status='released' and ",
        visible!("t")
    ))
    .bind(facts.ids())
    .fetch_all(conn)
    .await?;
    Ok(facts.keep(|t| ok.contains(&t.id)))
}

#[cfg(test)]
mod tests {
    use super::{super::titles::tests::title, *};

    #[test]
    fn themes_have_unique_codes_and_no_contradictions() {
        for (i, t) in THEMES.iter().enumerate() {
            assert!(THEMES[..i].iter().all(|o| o.code != t.code), "{}", t.code);
            assert!(t.any.iter().all(|g| !t.none.contains(g)), "{}", t.code);
        }
    }

    #[test]
    fn the_model_gets_the_theme_and_years_without_names() {
        let mut old = title("Секрет");
        old.year = Some(1998);
        let snapshot = Facts {
            theme: Some("think".into()),
            titles: vec![title("Тайна"), old],
        };
        let text = facts(&snapshot);
        assert!(
            text.starts_with("Тема подборки — «загадки на два вечера»"),
            "{text}"
        );
        assert!(
            text.contains("Тайтлов 2; годы выхода с 1998 по 2011; жанры: Драма, Фантастика."),
            "{text}"
        );
    }
}
