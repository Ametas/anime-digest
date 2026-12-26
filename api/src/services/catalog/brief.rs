//! Краткая карточка тайтла в ответах API: одно определение типа, колонок выборки (`title_brief_cols!`) и разбора строки.
//!
//! Раньше эти поля, их порядок и преобразование повторялись в каждой выборке и расходились бы при первой правке; теперь выборка берёт
//! `title_brief_cols!("t")`, строка содержит `#[sqlx(flatten)] title: TitleBriefRow`, а преобразование — `TitleBrief::from(row)`.

use crate::services::providers::MediaType;
use serde::Serialize;
use sqlx::FromRow;
use utoipa::ToSchema;

/// Что есть только у манги.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct MangaBrief {
    /// Глав всего; пусто — неизвестно (обычно у выходящей).
    pub chapters_total: Option<i32>,
    pub volumes_total: Option<i32>,
}

/// Тайтл рядом с записью: достаточно, чтобы нарисовать строку списка и карточку.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TitleBrief {
    pub id: i64,
    pub name: String,
    pub name_orig: String,
    /// Часть адреса страницы тайтла после id (`/anime/{id}-{slug}`); пустая — адрес только из id.
    pub slug: String,
    pub kind: Option<String>,
    pub year: Option<i32>,
    /// `anons`, `ongoing`, `released`; у манги ещё `paused` и `discontinued`.
    pub release_status: String,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    pub score: Option<f64>,
    pub poster_url: Option<String>,
    /// Допущенные источники, давшие данные тайтла (заполняется при выдаче).
    pub sources: Vec<crate::services::catalog::personal::TitleSource>,
    /// Франшиза каталога, в которой не меньше двух видимых тайтлов (иначе `null`): по ней открывается экран франшизы (заполняется при выдаче).
    pub franchise_id: Option<i64>,
    /// Главы и тома; поля нет — это аниме.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manga: Option<MangaBrief>,
}

impl TitleBrief {
    /// Карточка только с id и названием: для подмены названия по предпочитаемому источнику (`personal::decorate_briefs`).
    pub fn bare(id: i64, name: String) -> Self {
        Self {
            id,
            name,
            name_orig: String::new(),
            slug: String::new(),
            kind: None,
            year: None,
            release_status: String::new(),
            episodes_total: None,
            episodes_aired: 0,
            score: None,
            poster_url: None,
            sources: Vec::new(),
            franchise_id: None,
            manga: None,
        }
    }
}

/// Строка выборки с колонками `title_brief_cols!`.
#[derive(Debug, FromRow)]
pub struct TitleBriefRow {
    pub t_id: i64,
    pub t_name: String,
    pub t_name_orig: String,
    pub t_kind: Option<String>,
    pub t_year: Option<i32>,
    pub t_release_status: String,
    pub t_episodes_total: Option<i32>,
    pub t_episodes_aired: i32,
    pub t_media_type: String,
    pub t_chapters_total: Option<i32>,
    pub t_volumes_total: Option<i32>,
    pub t_score: Option<f64>,
    pub t_poster_url: Option<String>,
}

impl From<TitleBriefRow> for TitleBrief {
    fn from(r: TitleBriefRow) -> Self {
        Self {
            id: r.t_id,
            name: r.t_name,
            slug: super::slug::slug(&r.t_name_orig),
            name_orig: r.t_name_orig,
            kind: r.t_kind,
            year: r.t_year,
            release_status: r.t_release_status,
            episodes_total: r.t_episodes_total,
            episodes_aired: r.t_episodes_aired,
            score: r.t_score,
            poster_url: r.t_poster_url,
            sources: Vec::new(),
            franchise_id: None,
            manga: (MediaType::from_column(&r.t_media_type) == MediaType::Manga).then_some(
                MangaBrief {
                    chapters_total: r.t_chapters_total,
                    volumes_total: r.t_volumes_total,
                },
            ),
        }
    }
}
