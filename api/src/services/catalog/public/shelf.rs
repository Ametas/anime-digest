//! Открытые полки каталога: разделы (`/anime`, `/manga`), сезоны (`/anime/season/winter-2027`) и жанры (`/anime/genre/fantasy`). По ним тайтлы находят
//! из поиска: «аниме зимы 2027», «лучшее фэнтези». Франшизы с порядком просмотра (`/anime/franchise/…`) — в `franchise`. Заголовок и подпись пишет API, одни и те же для сайта и для HTML поисковикам (`shelf_page`).

use std::collections::HashMap;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    super::{
        brief::{TitleBrief, TitleBriefRow},
        personal,
        season::Season,
    },
    VIEWER, franchise,
    shelf_words::Words,
};
use crate::{
    error::ApiError,
    services::providers::{MediaType, ProvidersConfig},
};

/// Полка короче — ещё не страница: сравнивать нечего.
const MIN_GENRE: i64 = 12;
const MIN_SEASON: i64 = 8;
/// Лучших тайтлов на полке жанра.
const GENRE_LIMIT: i64 = 100;
/// Премьер в сезоне меньше: предел — страховка.
const SEASON_LIMIT: i64 = 300;
/// Популярных тайтлов на странице раздела.
const ROOT_LIMIT: i64 = 24;

/// Клипы и трейлеры — не то, что ищут в сезоне и среди лучших.
macro_rules! not_a_clip {
    () => {
        "coalesce(t.kind, '') not in ('music', 'pv', 'cm')"
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShelfKind {
    Genre,
    Season,
    /// Порядок просмотра франшизы; слово адреса — номер и название.
    Franchise,
}

impl ShelfKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Genre => "genre",
            Self::Season => "season",
            Self::Franchise => "franchise",
        }
    }
}

/// Адрес полки на сайте без первой черты: `anime`, `anime/season/winter-2027`, `manga/genre/fantasy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub media: MediaType,
    pub shelf: Option<(ShelfKind, String)>,
}

impl Address {
    pub fn parse(raw: &str) -> Option<Self> {
        let mut parts = raw.split('/');
        let media = match parts.next()? {
            "anime" => MediaType::Anime,
            "manga" => MediaType::Manga,
            _ => return None,
        };
        let shelf = match (parts.next(), parts.next()) {
            (None, _) => None,
            (Some("genre"), Some(slug)) => Some((ShelfKind::Genre, slug.to_owned())),
            (Some("season"), Some(slug)) => Some((ShelfKind::Season, slug.to_owned())),
            (Some("franchise"), Some(slug)) => Some((ShelfKind::Franchise, slug.to_owned())),
            _ => return None,
        };
        parts.next().is_none().then_some(Self { media, shelf })
    }

    /// Номер франшизы, если это её страница: `366-death-note` → 366.
    pub fn franchise_id(&self) -> Option<i64> {
        let (ShelfKind::Franchise, slug) = self.shelf.as_ref()? else {
            return None;
        };
        slug.split('-').next()?.parse().ok()
    }

    /// Ключ кеша: у франшизы только номер, иначе выдуманные слова после него плодили бы одинаковые записи.
    pub fn key(&self) -> String {
        match self.franchise_id() {
            Some(id) => format!("franchise:{id}"),
            None => self.path(),
        }
    }

    /// Путь на сайте.
    pub fn path(&self) -> String {
        match &self.shelf {
            None => format!("/{}", self.media.as_str()),
            Some((kind, slug)) => path(self.media, *kind, slug),
        }
    }
}

pub fn path(media: MediaType, kind: ShelfKind, slug: &str) -> String {
    format!("/{}/{}/{slug}", media.as_str(), kind.as_str())
}

/// Ссылка на полку.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ShelfRef {
    pub slug: String,
    pub name: String,
    /// Сколько тайтлов каталога под ней.
    pub titles: i64,
}

/// Все полки раздела.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Shelves {
    /// Новые первыми; у манги сезонов нет.
    pub seasons: Vec<ShelfRef>,
    /// Большие первыми.
    pub genres: Vec<ShelfRef>,
    /// Самые популярные франшизы, у которых есть страница; все остальные — по адресу.
    pub franchises: Vec<ShelfRef>,
    /// Сезон, который идёт сейчас, и следующий, если премьеры уже известны.
    pub fresh: Vec<ShelfRef>,
}

impl Shelves {
    pub fn has(&self, kind: ShelfKind, slug: &str) -> Option<&ShelfRef> {
        let list = match kind {
            ShelfKind::Genre => &self.genres,
            ShelfKind::Season => &self.seasons,
            ShelfKind::Franchise => &self.franchises,
        };
        list.iter().find(|s| s.slug == slug)
    }
}

/// Текущий сезон и следующий; `seasons` — новые первыми.
fn fresh(seasons: &[ShelfRef], today: &str) -> Vec<ShelfRef> {
    match seasons.iter().position(|s| s.slug == today) {
        Some(i) => seasons[i.saturating_sub(1)..=i]
            .iter()
            .rev()
            .cloned()
            .collect(),
        None => Vec::new(),
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShelfTitle {
    pub title: TitleBrief,
    pub aired_on: Option<NaiveDate>,
    /// До трёх жанров.
    pub genres: Vec<String>,
    /// Побочная история франшизы: спецвыпуск, пересказ, спин-офф. Вне страницы франшизы всегда `false`.
    pub side: bool,
}

/// Полка каталога; у страницы раздела нет ни `kind`, ни `slug`.
#[derive(Debug, Serialize, ToSchema)]
pub struct CatalogShelf {
    pub kind: Option<ShelfKind>,
    pub slug: Option<String>,
    /// «Фэнтези», «Зима 2027», «Каталог».
    pub name: String,
    /// Заголовок страницы.
    pub title: String,
    /// Короткая подпись рядом: «87 премьер», «топ-100 из 2808».
    pub caption: Option<String>,
    /// Деление франшизы на основное и дополнительное частью угадано по виду: источник ещё не сообщил связи. Страница обязана это сказать.
    pub approximate: bool,
    /// Заголовок и описание для выдачи поисковика; на странице их нет.
    #[serde(skip)]
    pub page_title: String,
    #[serde(skip)]
    pub description: String,
    /// Сколько тайтлов каталога подходит; показаны могут быть не все.
    pub total: i64,
    pub items: Vec<ShelfTitle>,
}

/// Полки раздела: сезоны и жанры, в которых есть что показать.
pub async fn shelves(
    db: &PgPool,
    media: MediaType,
    now: DateTime<Utc>,
) -> Result<Shelves, sqlx::Error> {
    // 18+ жанров нет ни в списке, ни в адресе; `shikimori_…` — жанр, названия которого мы не знаем
    let genres: Vec<(String, String, i64)> = sqlx::query_as(concat!(
        "select replace(g.code, '_', '-'), g.name_ru, count(*)
         from catalog.genres g join catalog.title_genres tg on tg.genre_id = g.id join catalog.titles t on t.id = tg.title_id
         where not g.is_adult and g.code ~ '^[a-z0-9_]{1,60}$' and g.code not like 'shikimori%' and ",
        visible_media!("t", "$1"),
        " and ",
        not_a_clip!(),
        " group by g.id having count(*) >= $2 order by count(*) desc, g.name_ru"
    ))
    .bind(media.as_str())
    .bind(MIN_GENRE)
    .fetch_all(db)
    .await?;
    let mut seasons: HashMap<Season, i64> = HashMap::new();
    if media.is_anime() {
        let days: Vec<(NaiveDate, i64)> = sqlx::query_as(concat!(
            "select t.aired_on, count(*) from catalog.titles t where t.aired_on is not null and ",
            visible!("t"),
            " and ",
            not_a_clip!(),
            " group by 1"
        ))
        .fetch_all(db)
        .await?;
        for (day, n) in days {
            if let Some(s) = Season::of(day) {
                *seasons.entry(s).or_default() += n;
            }
        }
    }
    let mut seasons: Vec<(Season, i64)> = seasons
        .into_iter()
        .filter(|(_, n)| *n >= MIN_SEASON)
        .collect();
    seasons.sort_unstable_by_key(|s| std::cmp::Reverse(s.0));
    let seasons: Vec<ShelfRef> = seasons
        .into_iter()
        .map(|(s, titles)| ShelfRef {
            slug: s.slug(),
            name: s.name(),
            titles,
        })
        .collect();
    let today = Season::at((now + Duration::hours(3)).date_naive()).slug();
    Ok(Shelves {
        franchises: if media.is_anime() {
            franchise::top(db).await?
        } else {
            Vec::new()
        },
        fresh: fresh(&seasons, &today),
        seasons,
        genres: genres
            .into_iter()
            .map(|(slug, name, titles)| ShelfRef { slug, name, titles })
            .collect(),
    })
}

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    aired_on: Option<NaiveDate>,
    genres: Vec<String>,
}

/// Колонки [`ShelfTitle`] для тайтла с псевдонимом `t`.
macro_rules! shelf_cols {
    () => {
        concat!(
            title_brief_cols!("t"),
            ", t.aired_on, array(select g.name_ru from catalog.title_genres x join catalog.genres g on g.id = x.genre_id
               where x.title_id = t.id and not g.is_adult order by g.id limit 3) as genres"
        )
    };
}

pub(super) use not_a_clip;
pub(super) use shelf_cols;

/// Лучшие тайтлы жанра. Оценка тянется к средней по жанру тем сильнее, чем меньше людей следит за тайтлом: иначе первыми стояли бы редкости с
/// десятком оценок. От франшизы — один тайтл, иначе половину полки займут сезоны одного сериала.
async fn best_of_genre(db: &PgPool, media: MediaType, slug: &str) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(concat!(
        "with pool as (
           select t.id, coalesce(-f.franchise_id, t.id) as family, coalesce(t.members, 0)::float8 as members, t.score::float8 as score
           from catalog.genres g join catalog.title_genres tg on tg.genre_id = g.id join catalog.titles t on t.id = tg.title_id
           left join catalog.franchise_titles f on f.title_id = t.id
           where replace(g.code, '_', '-') = $2 and not g.is_adult and t.score > 0 and ",
        visible_media!("t", "$1"),
        " and ",
        not_a_clip!(),
        "), mean as (select avg(members) + 1 as members, avg(score) as score from pool),
         rated as (select p.id, p.family, (p.members * p.score + m.members * m.score) / (p.members + m.members) as rating from pool p, mean m),
         best as (select distinct on (family) id, rating from rated order by family, rating desc, id)
         select ",
        shelf_cols!(),
        " from best b join catalog.titles t on t.id = b.id order by b.rating desc, t.id limit $3"
    ))
    .bind(media.as_str())
    .bind(slug)
    .bind(GENRE_LIMIT)
    .fetch_all(db)
    .await
}

/// Премьеры сезона, самые отслеживаемые первыми.
async fn premieres(db: &PgPool, season: Season) -> Result<Vec<Row>, sqlx::Error> {
    let (from, to) = season.days();
    sqlx::query_as(concat!(
        "select ",
        shelf_cols!(),
        " from catalog.titles t where t.aired_on >= $1 and t.aired_on < $2 and extract(doy from t.aired_on) <> 1 and ",
        visible!("t"),
        " and ",
        not_a_clip!(),
        " order by t.members desc nulls last, t.id limit $3"
    ))
    .bind(from)
    .bind(to)
    .bind(SEASON_LIMIT)
    .fetch_all(db)
    .await
}

async fn popular(db: &PgPool, media: MediaType) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(concat!(
        "select ",
        shelf_cols!(),
        " from catalog.titles t where ",
        visible_media!("t", "$1"),
        " and ",
        not_a_clip!(),
        " order by t.members desc nulls last, t.id limit $2"
    ))
    .bind(media.as_str())
    .bind(ROOT_LIMIT)
    .fetch_all(db)
    .await
}

/// Полка по адресу; `known` — полки раздела. Полки с таким адресом нет — `None`, и база не спрашивается: перебор адресов ничего не стоит.
pub async fn shelf(
    db: &PgPool,
    cfg: &ProvidersConfig,
    address: &Address,
    known: &Shelves,
    now: DateTime<Utc>,
) -> Result<Option<CatalogShelf>, ApiError> {
    let media = address.media;
    if let Some((ShelfKind::Franchise, _)) = &address.shelf {
        return match address.franchise_id().filter(|_| media.is_anime()) {
            Some(id) => franchise::shelf(db, cfg, id).await,
            None => Ok(None),
        };
    }
    let (rows, entry) = match &address.shelf {
        None => (popular(db, media).await?, None),
        Some((kind, slug)) => {
            let Some(entry) = known.has(*kind, slug) else {
                return Ok(None);
            };
            let rows = match (kind, Season::parse(slug)) {
                (ShelfKind::Genre, _) => best_of_genre(db, media, slug).await?,
                (ShelfKind::Season, Some(season)) => premieres(db, season).await?,
                _ => return Ok(None),
            };
            (rows, Some(entry))
        }
    };
    let mut items: Vec<ShelfTitle> = rows
        .into_iter()
        .map(|r| ShelfTitle {
            title: r.title.into(),
            aired_on: r.aired_on,
            genres: r.genres,
            side: false,
        })
        .collect();
    personal::decorate_briefs(
        db,
        cfg,
        VIEWER,
        items.iter_mut().map(|i| &mut i.title).collect(),
    )
    .await?;
    let kind = address.shelf.as_ref().map(|s| s.0);
    let words = Words::of(address, entry, known, &items, now);
    Ok(Some(CatalogShelf {
        kind,
        slug: address.shelf.as_ref().map(|s| s.1.clone()),
        name: entry.map_or_else(|| "Каталог".into(), |e| e.name.clone()),
        title: words.title,
        caption: words.caption,
        approximate: false,
        page_title: words.page_title,
        description: words.description,
        total: entry.map_or_else(
            || i64::try_from(items.len()).unwrap_or_default(),
            |e| e.titles,
        ),
        items,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_read_back_and_foreign_paths_are_not() {
        for raw in [
            "anime",
            "manga",
            "anime/season/winter-2027",
            "manga/genre/slice-of-life",
            "anime/franchise/366-death-note",
        ] {
            assert_eq!(Address::parse(raw).unwrap().path(), format!("/{raw}"));
        }
        for raw in [
            "",
            "novel",
            "anime/",
            "anime/genre",
            "anime/year/2027",
            "anime/genre/a/b",
        ] {
            assert_eq!(Address::parse(raw), None, "{raw}");
        }
    }

    #[test]
    fn a_franchise_is_found_by_its_number_whatever_the_words() {
        let id = |raw| Address::parse(raw).unwrap().franchise_id();
        assert_eq!(id("anime/franchise/366-death-note"), Some(366));
        assert_eq!(id("anime/franchise/366"), Some(366));
        assert_eq!(id("anime/franchise/death-note"), None);
        assert_eq!(id("anime/genre/366"), None);
        let key = |raw| Address::parse(raw).unwrap().key();
        assert_eq!(key("anime/franchise/366-a"), key("anime/franchise/366-b"));
    }

    #[test]
    fn the_fresh_seasons_are_the_current_one_and_the_next() {
        let seasons = ["spring-2027", "winter-2027", "fall-2026"].map(|slug| ShelfRef {
            slug: slug.into(),
            name: slug.into(),
            titles: 10,
        });
        let slugs =
            |today| -> Vec<String> { fresh(&seasons, today).into_iter().map(|s| s.slug).collect() };
        assert_eq!(slugs("winter-2027"), ["winter-2027", "spring-2027"]);
        assert_eq!(slugs("spring-2027"), ["spring-2027"]);
        assert!(slugs("summer-2027").is_empty());
    }
}
