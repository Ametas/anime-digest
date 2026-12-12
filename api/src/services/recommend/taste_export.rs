//! Выгрузка данных вкуса: то, на чём считаются профиль и порядок выдачи (тайтлы дневника с оценкой, сигналом, жанрами и тегами каталога, редкость признаков),
//! одним JSON. Нужна, чтобы сверять и настраивать подбор вне сервера: на тех же данных вкус можно пересчитать и проверить на ваших же оценках.

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    similar::{self, genre_feature},
    taste,
};
use crate::{error::ApiError, services::tags::vocab::VOCAB_VERSION};

#[derive(Debug, Serialize, ToSchema)]
pub struct ExportEntry {
    pub title_id: i64,
    pub name: String,
    pub status: String,
    pub rating: Option<i16>,
    /// Франшиза каталога (сезоны одной франшизы вкус считает один раз); у тайтла без франшизы пусто.
    pub franchise: Option<i64>,
    /// Сигнал вкуса по вашей шкале, −1…1.
    pub signal: f64,
    /// Признаки: жанры (`g<id>`) и теги каталога (`isekai`, `fanservice:high`).
    pub features: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExportFeature {
    pub feature: String,
    /// Сколько видимых тайтлов каталога несёт признак.
    pub titles: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExportGenre {
    pub feature: String,
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TasteExport {
    pub vocab_version: String,
    pub visible_titles: i64,
    /// Шкала оценок относительная (оценок достаточно, чтобы читать их по вашему распределению).
    pub relative_scale: bool,
    pub entries: Vec<ExportEntry>,
    pub catalog: Vec<ExportFeature>,
    /// Названия жанров из признаков.
    pub genres: Vec<ExportGenre>,
}

pub async fn load(db: &PgPool, user_id: i64) -> Result<TasteExport, ApiError> {
    let p = taste::load(db, user_id).await?;
    let (df, visible_titles) = similar::load_df(db).await?;
    let mut genres: Vec<ExportGenre> = Vec::new();
    for g in &p.genres {
        genres.push(ExportGenre {
            feature: genre_feature(g.id, &g.name),
            name: g.name.clone(),
        });
    }
    let mut catalog: Vec<ExportFeature> = df
        .into_iter()
        .map(|(feature, titles)| ExportFeature { feature, titles })
        .collect();
    catalog.sort_by(|a, b| a.feature.cmp(&b.feature));
    Ok(TasteExport {
        vocab_version: VOCAB_VERSION.to_string(),
        visible_titles,
        relative_scale: p.scale.is_relative(),
        entries: p
            .titles
            .iter()
            .map(|t| ExportEntry {
                title_id: t.title_id,
                name: t.name.clone(),
                status: format!("{:?}", t.status).to_lowercase(),
                rating: t.rating,
                franchise: t.franchise,
                signal: (t.signal * 1000.0).round() / 1000.0,
                features: t.features.clone(),
            })
            .collect(),
        catalog,
        genres,
    })
}
