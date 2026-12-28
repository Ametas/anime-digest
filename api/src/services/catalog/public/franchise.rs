//! Открытая страница франшизы: в каком порядке смотреть. Основная история и дополнительное — раздельно, внутри — по порядку выхода.
//! Деление — тот же признак, что у экрана франшизы в дневнике (`story::is_side`); источник не спрашиваем, где признака нет, решает вид тайтла.

use anime_core::text::plural;
use sqlx::PgPool;

use super::{
    super::{brief::TitleBriefRow, personal},
    VIEWER,
    shelf::{CatalogShelf, ShelfKind, ShelfRef, ShelfTitle, not_a_clip, shelf_cols},
};
use crate::{
    error::ApiError,
    services::{
        diary::groups::{PAGE_TITLES, page_slug, primary_rank},
        providers::{ProvidersConfig, story::is_side},
    },
};

/// Сколько франшиз на странице каталога.
const TOP: usize = 24;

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
            };
            // по самой известной части: сумма поднимала бы франшизы с десятками мелких выпусков
            let members = parts.iter().map(|p| p.members).max().unwrap_or(0);
            (members, shelf)
        })
        .collect();
    found.sort_by_key(|(members, _)| std::cmp::Reverse(*members));
    Ok(found.into_iter().map(|(_, shelf)| shelf).collect())
}

pub async fn top(db: &PgPool) -> Result<Vec<ShelfRef>, sqlx::Error> {
    let mut all = list(db).await?;
    all.truncate(TOP);
    Ok(all)
}

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    aired_on: Option<chrono::NaiveDate>,
    genres: Vec<String>,
    side_story: Option<bool>,
    duration_min: Option<i32>,
}

/// Страница франшизы; `None` — такой нет или частей меньше трёх.
pub async fn shelf(
    db: &PgPool,
    cfg: &ProvidersConfig,
    id: i64,
) -> Result<Option<CatalogShelf>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        shelf_cols!(),
        ", f.side_story, t.duration_min from catalog.franchise_titles f join catalog.titles t on t.id = f.title_id
         where f.franchise_id = $1 and ",
        visible!("t"),
        " and ",
        not_a_clip!(),
        " order by t.aired_on nulls last, t.id"
    ))
    .bind(id)
    .fetch_all(db)
    .await?;
    if rows.len() < PAGE_TITLES {
        return Ok(None);
    }
    let slug = {
        let main = primary(rows.iter().map(|r| r.title.t_kind.as_deref()));
        page_slug(id, &rows[main].title.t_name_orig)
    };
    let approximate = rows.iter().any(|r| r.side_story.is_none());
    let minutes: Vec<i64> = rows
        .iter()
        .map(|r| {
            i64::from(r.duration_min.unwrap_or(0))
                * i64::from(r.title.t_episodes_total.unwrap_or(0))
        })
        .collect();
    let mut items: Vec<ShelfTitle> = rows
        .into_iter()
        .map(|r| ShelfTitle {
            side: is_side(r.side_story, r.title.t_kind.as_deref()),
            title: r.title.into(),
            aired_on: r.aired_on,
            genres: r.genres,
        })
        .collect();
    // ни одной основной части (одни OVA без признака) — делить нечего
    if items.iter().all(|i| i.side) {
        items.iter_mut().for_each(|i| i.side = false);
    }
    personal::decorate_briefs(
        db,
        cfg,
        VIEWER,
        items.iter_mut().map(|i| &mut i.title).collect(),
    )
    .await?;
    let name = items[primary(items.iter().map(|i| i.title.kind.as_deref()))]
        .title
        .name
        .clone();
    Ok(Some(CatalogShelf {
        kind: Some(ShelfKind::Franchise),
        slug: Some(slug),
        title: format!("{name}: порядок просмотра"),
        intro: intro(&name, &items, &minutes, approximate),
        name,
        total: items.len() as i64,
        items,
    }))
}

fn intro(name: &str, items: &[ShelfTitle], minutes: &[i64], approximate: bool) -> String {
    let main: Vec<(&ShelfTitle, i64)> = items
        .iter()
        .zip(minutes.iter().copied())
        .filter(|(i, _)| !i.side)
        .collect();
    let (count, side) = (main.len() as i64, (items.len() - main.len()) as i64);
    let episodes: i64 = main
        .iter()
        .map(|(i, _)| i64::from(i.title.episodes_total.unwrap_or(0)))
        .sum();
    let hours = (main.iter().map(|(_, m)| m).sum::<i64>() + 30) / 60;
    let mut text = format!(
        "Во франшизе «{name}» {} аниме, ниже они в порядке выхода. Основная история — {count} {}",
        items.len(),
        plural(count, "часть", "части", "частей")
    );
    if episodes > count {
        text.push_str(&format!(
            ", {episodes} {}",
            plural(episodes, "серия", "серии", "серий")
        ));
    }
    if hours > 0 {
        text.push_str(&format!(
            ", примерно {hours} {} просмотра",
            plural(hours, "час", "часа", "часов")
        ));
    }
    text.push('.');
    if let [(first, _), .., (last, _)] = main[..] {
        let year = |t: &ShelfTitle| t.title.year.map(|y| format!(" ({y})")).unwrap_or_default();
        text.push_str(&format!(
            " Начинайте с «{}»{}, {} — «{}»{}.",
            first.title.name,
            year(first),
            match last.title.release_status.as_str() {
                "anons" => "впереди",
                "ongoing" => "сейчас выходит",
                _ => "последний сезон или фильм",
            },
            last.title.name,
            year(last)
        ));
    }
    // финал сериала бывает спецвыпуском («Атака титанов»), а признак источника этого не различает: советовать пропустить нельзя
    if side > 0 {
        text.push_str(&format!(
            " Ещё {side} {} — спецвыпуски, пересказы и побочные истории. Иногда так выходит и продолжение, поэтому загляните в описание, прежде чем пропускать.",
            plural(side, "выпуск", "выпуска", "выпусков")
        ));
    }
    if approximate {
        text.push_str(" Деление на основное и дополнительное приблизительное: источник ещё не сообщил связи всех частей.");
    }
    text
}
