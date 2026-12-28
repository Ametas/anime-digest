//! Подборка каталога по условиям гостя: жанры вместе и период выхода (`/anime?genres=fantasy,romance&period=2020-01..2022-12`). Один жанр и один сезон
//! — это полки со своими адресами (`shelf`), сюда сайт ходит за остальным.

use sqlx::PgPool;

use super::{
    period::Span,
    shelf::{CatalogShelf, GENRE_LIMIT, PERIOD_LIMIT, ShelfKind, Shelves},
    shelf_rows as rows, shelf_words,
};
use crate::{
    error::ApiError,
    services::providers::{MediaType, ProvidersConfig},
};

/// Больше жанров разом почти никогда не встречается у одного тайтла.
const MAX_GENRES: usize = 6;

/// Проверенные условия: жанры есть в каталоге, порядок и повторы роли не играют.
#[derive(Debug, PartialEq, Eq)]
pub struct Choice {
    media: MediaType,
    genres: Vec<String>,
    span: Option<Span>,
}

impl Choice {
    pub fn parse(
        media: MediaType,
        genres: &str,
        period: &str,
        known: &Shelves,
    ) -> Result<Self, ApiError> {
        let bad = |what: &str| ApiError::InvalidPayload(what.into());
        let mut genres: Vec<String> = genres
            .split(',')
            .filter(|g| !g.is_empty())
            .map(str::to_owned)
            .collect();
        genres.sort_unstable();
        genres.dedup();
        if genres.len() > MAX_GENRES {
            return Err(bad("too many genres"));
        }
        if genres
            .iter()
            .any(|g| known.has(ShelfKind::Genre, g).is_none())
        {
            return Err(bad("unknown genre"));
        }
        let span = match period {
            "" => None,
            raw => Some(Span::parse(raw).ok_or_else(|| bad("bad period"))?),
        };
        Ok(Self {
            media,
            genres,
            span,
        })
    }

    /// Ключ кеша: одни и те же условия, записанные по-разному, — одна запись.
    pub fn key(&self) -> String {
        let days = self
            .span
            .map(|s| format!("{}..{}", s.from, s.to))
            .unwrap_or_default();
        format!("{}:{}:{days}", self.media.as_str(), self.genres.join(","))
    }
}

/// За период — самые отслеживаемые, без периода — лучшие по оценке, как на полках сезона и жанра.
pub async fn selection(
    db: &PgPool,
    cfg: &ProvidersConfig,
    choice: &Choice,
) -> Result<CatalogShelf, ApiError> {
    let Choice {
        media,
        genres,
        span,
    } = choice;
    let list = async {
        match span {
            Some(_) => rows::followed(db, *media, genres, *span, PERIOD_LIMIT).await,
            None => rows::best(db, *media, genres, GENRE_LIMIT).await,
        }
    };
    let (rows, total) = tokio::try_join!(list, rows::count(db, *media, genres, *span))?;
    let items = rows::finish(db, cfg, rows).await?;
    let title = shelf_words::root(*media);
    Ok(CatalogShelf {
        kind: None,
        slug: None,
        name: title.into(),
        title: title.into(),
        caption: Some(shelf_words::shown(items.len(), total)),
        approximate: false,
        page_title: String::new(),
        description: String::new(),
        total,
        items,
    })
}
