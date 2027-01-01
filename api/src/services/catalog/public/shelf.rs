//! Открытые полки каталога: разделы (`/anime`, `/manga`), сезоны (`/anime/season/winter-2027`) и жанры (`/anime/genre/fantasy`). По ним тайтлы находят
//! из поиска: «аниме зимы 2027», «лучшее фэнтези». Франшизы с порядком просмотра (`/anime/franchise/…`) — в `franchise`, похожие на тайтл (`/anime/like/…`) — в `like`. Заголовок и подпись пишет API, одни и те же для сайта и для HTML поисковикам (`shelf_page`).

use std::collections::HashMap;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    super::{
        brief::TitleBrief,
        language::{self, Lang},
        season::Season,
    },
    answers::Answer,
    franchise,
    genre_group::GenreGroup,
    like,
    shelf_rows::{self as rows, Part, not_a_clip},
    shelf_words::Words,
    site::Site,
};
use crate::{
    error::ApiError,
    services::{
        diary::Status,
        providers::{MediaType, ProvidersConfig},
    },
};

/// Полка короче — ещё не страница: сравнивать нечего.
const MIN_GENRE: i64 = 12;
const MIN_SEASON: i64 = 8;
/// Лучших тайтлов на полке жанра.
const GENRE_LIMIT: i64 = 100;
/// Премьер в сезоне меньше: предел — страховка.
const SEASON_LIMIT: i64 = 300;
/// Тайтлов на странице раздела и в каждой догрузке списка (`selection`).
pub(super) const PAGE: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShelfKind {
    Genre,
    Season,
    /// Порядок просмотра франшизы; слово адреса — номер и название.
    Franchise,
    /// Похожие на популярный тайтл (`like`); слово адреса — номер тайтла и название.
    Like,
}

impl ShelfKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Genre => "genre",
            Self::Season => "season",
            Self::Franchise => "franchise",
            Self::Like => "like",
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
            (Some("like"), Some(slug)) => Some((ShelfKind::Like, slug.to_owned())),
            _ => return None,
        };
        parts.next().is_none().then_some(Self { media, shelf })
    }

    /// Номер в адресе франшизы или «похожих»: `366-death-note` → 366.
    pub fn number(&self) -> Option<(ShelfKind, i64)> {
        let (kind, slug) = self.shelf.as_ref()?;
        if !matches!(kind, ShelfKind::Franchise | ShelfKind::Like) {
            return None;
        }
        Some((*kind, slug.split('-').next()?.parse().ok()?))
    }

    /// Ключ кеша: страницу с номером находит он один, иначе выдуманные слова после него плодили бы одинаковые записи.
    pub fn key(&self) -> String {
        match self.number() {
            Some((kind, id)) => path(self.media, kind, &id.to_string()),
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
    /// Раздел списка жанров; у сезонов и франшиз его нет.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GenreGroup>,
}

/// Крайние годы выхода тайтлов раздела: границы выбора периода.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub struct YearSpan {
    pub from: i32,
    pub to: i32,
}

/// Все полки раздела.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Shelves {
    /// Новые первыми; у манги сезонов нет.
    pub seasons: Vec<ShelfRef>,
    /// Большие первыми.
    pub genres: Vec<ShelfRef>,
    /// Сезон, который идёт сейчас, и следующий, если премьеры уже известны.
    pub fresh: Vec<ShelfRef>,
    pub years: Option<YearSpan>,
}

impl Shelves {
    pub fn has(&self, kind: ShelfKind, slug: &str) -> Option<&ShelfRef> {
        let list = match kind {
            ShelfKind::Genre => &self.genres,
            ShelfKind::Season => &self.seasons,
            // таких страниц сотни, их находит номер
            ShelfKind::Franchise | ShelfKind::Like => return None,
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
    /// Статус в дневнике. Есть только в подборке для вошедшего; тайтла в дневнике нет — поля тоже нет.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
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
    /// Короткая подпись рядом: «87 премьер», «1420 тайтлов».
    pub caption: Option<String>,
    /// Франшиза: с чего начать, что пропустить, сколько времени займёт. У остальных полок поля нет.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Answer>,
    /// Деление франшизы на основное и дополнительное частью угадано по виду: источник ещё не сообщил связи. Страница обязана это сказать.
    pub approximate: bool,
    /// Заголовок и описание для выдачи поисковика; на странице их нет.
    #[serde(skip)]
    pub page_title: String,
    #[serde(skip)]
    pub description: String,
    /// Сколько тайтлов в списке; остальные догружает подборка с `offset`.
    pub total: i64,
    pub items: Vec<ShelfTitle>,
}

/// Полки раздела: сезоны и жанры, в которых есть что показать.
pub async fn shelves(
    db: &PgPool,
    media: MediaType,
    now: DateTime<Utc>,
    lang: Lang,
) -> Result<Shelves, sqlx::Error> {
    // 18+ жанров нет ни в списке, ни в адресе; `shikimori_…` — жанр, названия которого мы не знаем
    let mut genres: Vec<(String, String, i64)> = sqlx::query_as(concat!(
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
    let names = genres.iter_mut().map(|g| &mut g.1).collect();
    language::genres(db, lang.as_str(), names).await?;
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
            name: match lang {
                Lang::Ru => s.name(),
                Lang::En => s.english_name(),
            },
            titles,
            group: None,
        })
        .collect();
    let today = Season::at((now + Duration::hours(3)).date_naive()).slug();
    Ok(Shelves {
        fresh: fresh(&seasons, &today),
        seasons,
        genres: genres
            .into_iter()
            .map(|(slug, name, titles)| ShelfRef {
                group: Some(GenreGroup::of(&slug)),
                slug,
                name,
                titles,
            })
            .collect(),
        years: rows::years(db, media).await?,
    })
}

/// Полка по адресу; `known` — полки раздела. Полки с таким адресом нет — `None`, и база не спрашивается: перебор адресов ничего не стоит.
pub async fn shelf(
    db: &PgPool,
    cfg: &ProvidersConfig,
    address: &Address,
    known: &Shelves,
    site: Site<'_>,
    now: DateTime<Utc>,
) -> Result<Option<CatalogShelf>, ApiError> {
    let media = address.media;
    match address.number() {
        Some((ShelfKind::Like, id)) => return like::shelf(db, cfg, media, id, site.lang).await,
        Some((_, id)) if media.is_anime() => {
            return franchise::shelf(db, cfg, id, site.lang, now).await;
        }
        Some(_) => return Ok(None),
        None => {}
    }
    let (rows, entry) = match &address.shelf {
        None => (
            rows::followed(db, media, &[], None, Part::first(PAGE)).await?,
            None,
        ),
        Some((kind, slug)) => {
            let Some(entry) = known.has(*kind, slug) else {
                return Ok(None);
            };
            let rows = match (kind, Season::parse(slug)) {
                (ShelfKind::Genre, _) => {
                    rows::best(
                        db,
                        media,
                        std::slice::from_ref(slug),
                        Part::first(GENRE_LIMIT),
                    )
                    .await?
                }
                (ShelfKind::Season, Some(season)) => {
                    rows::followed(
                        db,
                        media,
                        &[],
                        Some(season.into()),
                        Part::first(SEASON_LIMIT),
                    )
                    .await?
                }
                _ => return Ok(None),
            };
            (rows, Some(entry))
        }
    };
    let (items, total) = rows::finish(db, cfg, site.lang.guest(), rows).await?;
    let kind = address.shelf.as_ref().map(|s| s.0);
    let words = Words::of(site, address, entry, known, &items, total, now);
    Ok(Some(CatalogShelf {
        kind,
        slug: address.shelf.as_ref().map(|s| s.1.clone()),
        name: entry.map_or_else(|| site.words().catalog.into(), |e| e.name.clone()),
        title: words.title,
        caption: words.caption,
        answers: Vec::new(),
        approximate: false,
        page_title: words.page_title,
        description: words.description,
        total,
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
            "manga/like/5-berserk",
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
    fn a_numbered_page_is_found_by_its_number_whatever_the_words() {
        let id = |raw| Address::parse(raw).unwrap().number().map(|(_, id)| id);
        assert_eq!(id("anime/franchise/366-death-note"), Some(366));
        assert_eq!(id("anime/franchise/366"), Some(366));
        assert_eq!(id("anime/franchise/death-note"), None);
        assert_eq!(id("anime/genre/366"), None);
        let key = |raw| Address::parse(raw).unwrap().key();
        assert_eq!(key("anime/franchise/366-a"), key("anime/franchise/366-b"));
        assert_ne!(key("anime/franchise/366"), key("anime/like/366"));
    }

    #[test]
    fn the_fresh_seasons_are_the_current_one_and_the_next() {
        let seasons = ["spring-2027", "winter-2027", "fall-2026"].map(|slug| ShelfRef {
            slug: slug.into(),
            name: slug.into(),
            titles: 10,
            group: None,
        });
        let slugs =
            |today| -> Vec<String> { fresh(&seasons, today).into_iter().map(|s| s.slug).collect() };
        assert_eq!(slugs("winter-2027"), ["winter-2027", "spring-2027"]);
        assert_eq!(slugs("spring-2027"), ["spring-2027"]);
        assert!(slugs("summer-2027").is_empty());
    }
}
