//! Подборка каталога по условиям гостя: жанры вместе и период выхода (`/anime?genres=fantasy,romance&period=2020-01..2022-12`). Один жанр и один сезон
//! — это полки со своими адресами (`shelf`), сюда сайт ходит за остальным.

use std::collections::HashMap;

use sqlx::PgPool;

use super::{
    super::language::{self, Lang},
    period::Span,
    shelf::{CatalogShelf, PAGE, ShelfKind, ShelfTitle, Shelves},
    shelf_rows::{self as rows, Part},
    site::{Noun, Site, count},
};
use crate::{
    error::ApiError,
    services::{
        diary::Status,
        providers::{MediaType, ProvidersConfig},
    },
};

/// Больше жанров разом почти никогда не встречается у одного тайтла.
const MAX_GENRES: usize = 6;
/// Дальше список никто не листает, а перебор страниц занимал бы кеш.
const MAX_OFFSET: i64 = 6000;

/// Проверенные условия: жанры есть в каталоге, порядок и повторы роли не играют.
#[derive(Debug, PartialEq, Eq)]
pub struct Choice {
    media: MediaType,
    genres: Vec<String>,
    span: Option<Span>,
    offset: i64,
}

impl Choice {
    pub fn parse(
        media: MediaType,
        genres: &str,
        period: &str,
        offset: i64,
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
        if !(0..=MAX_OFFSET).contains(&offset) {
            return Err(bad("bad offset"));
        }
        Ok(Self {
            media,
            genres,
            span,
            offset,
        })
    }

    /// Ключ кеша: одни и те же условия, записанные по-разному, — одна запись.
    pub fn key(&self) -> String {
        let days = self
            .span
            .map(|s| format!("{}..{}", s.from, s.to))
            .unwrap_or_default();
        format!(
            "{}:{}:{days}:{}",
            self.media.as_str(),
            self.genres.join(","),
            self.offset
        )
    }
}

/// Статусы тайтлов, которые уже в дневнике.
async fn mark_diary(db: &PgPool, viewer: i64, items: &mut [ShelfTitle]) -> Result<(), sqlx::Error> {
    let ids: Vec<i64> = items.iter().map(|i| i.title.id).collect();
    let known: Vec<(i64, Status)> = sqlx::query_as(
        "select title_id, status from diary.entries where user_id = $1 and title_id = any($2)",
    )
    .bind(viewer)
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let known: HashMap<i64, Status> = known.into_iter().collect();
    for i in items {
        i.status = known.get(&i.title.id).copied();
    }
    Ok(())
}

/// Страница списка с места `offset`; `viewer` — для кого (гостю — `Lang::guest`). Порядок — как у полок, чтобы список продолжался ровно с того места, где полка кончилась: одни жанры — лучшие по
/// оценке, с периодом или совсем без условий — самые отслеживаемые.
pub async fn selection(
    db: &PgPool,
    cfg: &ProvidersConfig,
    viewer: i64,
    choice: &Choice,
) -> Result<CatalogShelf, ApiError> {
    let Choice {
        media,
        genres,
        span,
        offset,
    } = choice;
    let part = Part {
        limit: PAGE,
        offset: *offset,
    };
    let rows = if genres.is_empty() || span.is_some() {
        rows::followed(db, *media, genres, *span, part).await?
    } else {
        rows::best(db, *media, genres, part).await?
    };
    let (mut items, total) = rows::finish(db, cfg, viewer, rows).await?;
    if viewer > 0 {
        mark_diary(db, viewer, &mut items).await?;
    }
    let lang = Lang::of_code(&language::of_user(db, viewer).await?);
    let title = Site { origin: "", lang }.words().root(*media);
    Ok(CatalogShelf {
        kind: None,
        slug: None,
        name: title.into(),
        title: title.into(),
        caption: Some(count(lang, total, Noun::Title)),
        answers: Vec::new(),
        approximate: false,
        page_title: String::new(),
        description: String::new(),
        total,
        items,
    })
}
