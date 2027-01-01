//! Страницы сайта, открытые поиску: один список для карты сайта (`sitemap`) и уведомлений IndexNow (`jobs::index_now`).

use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::PgPool;

use super::{
    character, franchise, like, pages,
    shelf::{self, ShelfKind},
    week,
};
use crate::services::{catalog::language::Lang, providers::MediaType};

/// Одна страница на всех её языках.
pub struct Listed {
    /// По чему узнаём страницу: у тайтла — номер (`title:59`, адрес меняется вместе с названием), у остальных — путь.
    pub key: String,
    /// Без приставки языка (`Site::href`).
    pub path: String,
    /// На каких языках страницу стоит отдавать.
    pub langs: Vec<Lang>,
    /// Когда страница менялась; пусто — не знаем.
    pub updated_at: Option<DateTime<Utc>>,
    /// Отпечаток того, что видно на странице: `updated_at` меняется и от служебных обновлений. Пусто — о странице сообщаем один раз.
    pub fingerprint: String,
}

impl Listed {
    /// Страница, которая есть на обоих языках.
    pub(super) fn both(path: String, fingerprint: String) -> Self {
        Self {
            key: path.clone(),
            path,
            langs: vec![Lang::Ru, Lang::En],
            updated_at: None,
            fingerprint,
        }
    }
}

/// Раздел списка — свои файлы карты сайта.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
#[schema(as = SitemapSection)]
pub enum Section {
    Anime,
    Manga,
    Characters,
    /// Главная, расписание, полки каталога, порядок просмотра франшиз и «похожие на …».
    Pages,
}

impl Section {
    /// Разделы сайта; выключенной манги нет.
    pub fn all(manga: bool) -> impl Iterator<Item = Self> {
        [Self::Anime, Self::Manga, Self::Characters, Self::Pages]
            .into_iter()
            .filter(move |s| manga || *s != Self::Manga)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anime => "anime",
            Self::Manga => "manga",
            Self::Characters => "characters",
            Self::Pages => "pages",
        }
    }

    /// Страницы раздела, популярные первыми.
    pub async fn list(self, db: &PgPool, manga: bool) -> Result<Vec<Listed>, sqlx::Error> {
        match self {
            Self::Anime => pages::list(db, MediaType::Anime).await,
            Self::Manga if manga => pages::list(db, MediaType::Manga).await,
            Self::Manga => Ok(Vec::new()),
            Self::Characters => character::list(db, None).await,
            Self::Pages => shelves(db, manga).await,
        }
    }
}

/// Состав полок и «похожих» меняется чуть ли не каждый день, поэтому отпечаток у них пустой: о новых тайтлах поисковики узнают из страниц самих тайтлов.
async fn shelves(db: &PgPool, manga: bool) -> Result<Vec<Listed>, sqlx::Error> {
    let once = |path| Listed::both(path, String::new());
    let mut out = vec![once("/".into()), once(format!("/{}", week::ADDRESS))];
    let media = [MediaType::Anime, MediaType::Manga];
    for media in media.into_iter().filter(|m| manga || m.is_anime()) {
        // пути от языка не зависят
        let known = shelf::shelves(db, media, Utc::now(), Lang::Ru).await?;
        out.push(once(format!("/{}", media.as_str())));
        for (kind, list) in [
            (ShelfKind::Season, known.seasons),
            (ShelfKind::Genre, known.genres),
        ] {
            out.extend(list.iter().map(|s| once(shelf::path(media, kind, &s.slug))));
        }
        let like = like::list(db, media, None).await?;
        out.extend(
            like.iter()
                .map(|slug| once(shelf::path(media, ShelfKind::Like, slug))),
        );
    }
    // у франшизы вышла новая часть — порядок просмотра стал другим
    out.extend(franchise::list(db).await?.into_iter().map(|f| {
        let path = shelf::path(MediaType::Anime, ShelfKind::Franchise, &f.slug);
        Listed::both(path, f.titles.to_string())
    }));
    Ok(out)
}
