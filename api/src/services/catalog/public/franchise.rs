//! Открытая страница франшизы: в каком порядке смотреть. Основная история и дополнительное — раздельно, внутри — по порядку выхода.
//! Деление — тот же признак, что у экрана франшизы в дневнике (`story::is_side`); источник не спрашиваем, где признака нет, решает вид тайтла.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use super::{
    super::{brief::TitleBriefRow, language::Lang},
    answers, english,
    shelf::{CatalogShelf, ShelfKind, ShelfRef, ShelfTitle},
    shelf_rows::{self, not_a_clip, shelf_cols},
    site::{Noun, count},
};
use crate::{
    error::ApiError,
    services::{
        diary::groups::{PAGE_TITLES, page_slug, primary_rank},
        providers::{
            ProvidersConfig,
            story::{is_main_kind, is_side},
        },
    },
};

#[derive(sqlx::FromRow)]
struct Part {
    franchise_id: i64,
    kind: Option<String>,
    name: String,
    name_orig: String,
    members: i64,
}

/// Номер основного тайтла: первый сериал, иначе фильм, иначе самый ранний (как у экрана франшизы).
fn primary<'a>(kinds: impl Iterator<Item = Option<&'a str>>) -> usize {
    kinds
        .enumerate()
        .min_by_key(|(i, kind)| (primary_rank(*kind), *i))
        .map_or(0, |(i, _)| i)
}

/// Все франшизы со страницей, самые популярные первыми.
pub async fn list(db: &PgPool) -> Result<Vec<ShelfRef>, sqlx::Error> {
    let parts: Vec<Part> = sqlx::query_as(concat!(
        "select f.franchise_id, t.kind, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, coalesce(t.members, 0)::int8 as members
         from catalog.franchise_titles f join catalog.titles t on t.id = f.title_id where ",
        visible!("t"),
        " and ",
        not_a_clip!(),
        " order by f.franchise_id, t.aired_on nulls last, t.id"
    ))
    .fetch_all(db)
    .await?;
    let mut found: Vec<(i64, ShelfRef)> = parts
        .chunk_by(|a, b| a.franchise_id == b.franchise_id)
        .filter(|parts| parts.len() >= PAGE_TITLES)
        .map(|parts| {
            let main = &parts[primary(parts.iter().map(|p| p.kind.as_deref()))];
            let shelf = ShelfRef {
                slug: page_slug(main.franchise_id, &main.name_orig),
                name: main.name.clone(),
                titles: parts.len() as i64,
                group: None,
            };
            // по самой известной части: сумма поднимала бы франшизы с десятками мелких выпусков
            let members = parts.iter().map(|p| p.members).max().unwrap_or(0);
            (members, shelf)
        })
        .collect();
    found.sort_by_key(|(members, _)| std::cmp::Reverse(*members));
    Ok(found.into_iter().map(|(_, shelf)| shelf).collect())
}

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    aired_on: Option<chrono::NaiveDate>,
    genres: Vec<String>,
    side_story: Option<bool>,
    duration_min: Option<i32>,
    members: i64,
}

/// Части франшизы по порядку выхода, без клипов: основное и побочное размечено.
pub(super) struct Parts {
    pub items: Vec<ShelfTitle>,
    /// Длительность каждой части целиком, минут.
    pub minutes: Vec<i64>,
    /// Деление частью угадано по виду: источник ещё не сообщил связи.
    pub approximate: bool,
    /// Номер самой известной части, если источник считает её побочной: во франшизе несколько историй («Хаос;Голова» и «Врата Штейна»), и одного начала у
    /// неё нет. Тогда `side` — по виду: всё, что вышло сериалом и фильмом, равноправно.
    pub many_stories: Option<usize>,
}

#[cfg(test)]
impl Parts {
    /// Одна история с известными связями.
    pub fn of(items: Vec<ShelfTitle>) -> Self {
        Self {
            minutes: vec![0; items.len()],
            items,
            approximate: false,
            many_stories: None,
        }
    }
}

/// Все части франшизы; названия — на языке `lang`.
pub(super) async fn parts(
    db: &PgPool,
    cfg: &ProvidersConfig,
    id: i64,
    lang: Lang,
) -> Result<Parts, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        shelf_cols!(),
        ", f.side_story, t.duration_min, coalesce(t.members, 0)::int8 as members
         from catalog.franchise_titles f join catalog.titles t on t.id = f.title_id
         where f.franchise_id = $1 and ",
        visible!("t"),
        " and ",
        not_a_clip!(),
        " order by t.aired_on nulls last, t.id"
    ))
    .bind(id)
    .fetch_all(db)
    .await?;
    let approximate = rows.iter().any(|r| r.side_story.is_none());
    let many_stories = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| is_main_kind(r.title.t_kind.as_deref()))
        .max_by_key(|(_, r)| r.members)
        .filter(|(_, r)| r.side_story == Some(true))
        .map(|(i, _)| i);
    let minutes = rows
        .iter()
        .map(|r| {
            i64::from(r.duration_min.unwrap_or(0))
                * i64::from(r.title.t_episodes_total.unwrap_or(0))
        })
        .collect();
    let mut items: Vec<ShelfTitle> = rows
        .into_iter()
        .map(|r| ShelfTitle {
            side: is_side(
                r.side_story.filter(|_| many_stories.is_none()),
                r.title.t_kind.as_deref(),
            ),
            status: None,
            title: r.title.into(),
            aired_on: r.aired_on,
            genres: r.genres,
        })
        .collect();
    // ни одной основной части (одни OVA без признака) — делить нечего
    if items.iter().all(|i| i.side) {
        items.iter_mut().for_each(|i| i.side = false);
    }
    shelf_rows::decorate(db, cfg, lang.guest(), &mut items).await?;
    Ok(Parts {
        items,
        minutes,
        approximate,
        many_stories,
    })
}

/// Страница франшизы; `None` — такой нет или частей меньше трёх.
pub async fn shelf(
    db: &PgPool,
    cfg: &ProvidersConfig,
    id: i64,
    lang: Lang,
    now: DateTime<Utc>,
) -> Result<Option<CatalogShelf>, ApiError> {
    let all = parts(db, cfg, id, lang).await?;
    if all.items.len() < PAGE_TITLES {
        return Ok(None);
    }
    let items = &all.items;
    let main = &items[primary(items.iter().map(|i| i.title.kind.as_deref()))].title;
    let name = main.name.clone();
    Ok(Some(CatalogShelf {
        kind: Some(ShelfKind::Franchise),
        slug: Some(page_slug(id, &main.name_orig)),
        title: name.clone(),
        caption: Some(caption(items, &all.minutes, lang)),
        answers: answers::of_franchise(&name, &all, lang, now),
        approximate: all.approximate,
        page_title: format!("{name}: {}", order(lang).to_lowercase()),
        description: description(&name, &all, lang),
        name,
        total: items.len() as i64,
        items: all.items,
    }))
}

/// «Порядок просмотра: 6 частей, 87 серий, 34 часа» — по основной истории.
fn caption(items: &[ShelfTitle], minutes: &[i64], lang: Lang) -> String {
    let main = || items.iter().zip(minutes).filter(|(i, _)| !i.side);
    let parts = main().count() as i64;
    let episodes: i64 = main()
        .map(|(i, _)| i64::from(i.title.episodes_total.unwrap_or(0)))
        .sum();
    let hours = (main().map(|(_, m)| m).sum::<i64>() + 30) / 60;
    let mut facts = vec![count(lang, parts, Noun::Part)];
    if episodes > parts {
        facts.push(count(lang, episodes, Noun::Episode));
    }
    if hours > 0 {
        facts.push(count(lang, hours, Noun::Hour));
    }
    format!("{}: {}", order(lang).to_lowercase(), facts.join(", "))
}

fn order(lang: Lang) -> &'static str {
    match lang {
        Lang::Ru => "Порядок просмотра",
        Lang::En => "Watch order",
    }
}

fn description(name: &str, all: &Parts, lang: Lang) -> String {
    let items = &all.items;
    // нескольким историям общего начала не назвать
    let first = items.iter().find(|i| !i.side && all.many_stories.is_none());
    if lang == Lang::En {
        return english::franchise(name, items.len(), first);
    }
    let year = |t: &ShelfTitle| t.title.year.map(|y| format!(" ({y})")).unwrap_or_default();
    let start = first
        .map(|f| format!(" Начинать стоит с «{}»{}.", f.title.name, year(f)))
        .unwrap_or_default();
    format!(
        "В каком порядке смотреть «{name}»: все {} аниме франшизы по дате выхода, основная история отдельно от спецвыпусков.{start}",
        items.len()
    )
}
