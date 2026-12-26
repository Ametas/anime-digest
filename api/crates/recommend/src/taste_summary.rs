//! Сводка вкуса для экрана «Рекомендации»: что алгоритм узнал о пользователе по его дневнику. Нужна, чтобы подбор можно было проверить глазами (если вы любите
//! мечи и RPG, а в сводке их нет, дело во вкусе, а не в порядке выдачи) и чтобы пользователь видел, на чём построены советы и насколько им можно верить.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    similar::{self, Model, genre_feature},
    taste,
};
use anime_core::{
    error::ApiError,
    vocab::{self, split_feature},
};
use anime_providers::MediaType;

/// Сколько характерных признаков каждого вида показываем.
const SHOWN_GENRES: usize = 8;
const SHOWN_TAGS: usize = 10;
/// Выборка характерных признаков: берём с запасом, потому что жанры и теги делят один список.
const TYPICAL_POOL: usize = 40;

#[derive(Debug, Serialize, ToSchema)]
pub struct TasteGenre {
    pub name: String,
    /// В скольких франшизах вашей истории встречается жанр.
    pub count: i64,
}

/// Тег вкуса; у тегов-уровней `bucket` — `low` (0–1) или `high` (2–3).
#[derive(Debug, Serialize, ToSchema)]
pub struct TasteTag {
    pub key: String,
    pub ru: String,
    pub bucket: Option<String>,
    /// В скольких франшизах вашей истории встречается тег.
    pub count: i64,
}

/// Насколько можно верить оценкам похожих тайтлов: каждая франшиза дневника с оценкой угадывается по остальным франшизам (не по своим сезонам), число — корреляция
/// предсказания с настоящей оценкой (−1…1; около нуля — не лучше случайного). Пока она не заметно выше нуля, оценки на порядок не влияют вовсе.
#[derive(Debug, Serialize, ToSchema)]
pub struct TasteFit {
    /// Корреляция проверки по франшизам; `null` — франшиз с оценкой мало.
    pub validation: Option<f64>,
    /// Какая доля влияния оценок включена, 0…1 (0 — порядок строится только по сходству с тем, что вы смотрите).
    pub trust: f64,
    /// Сколько франшиз с оценкой участвует в проверке.
    pub rated_franchises: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TasteSummary {
    /// Сколько ваших тайтлов дали сигнал вкусу (без «в планах»).
    pub signal_titles: i64,
    /// Сколько из них с оценкой.
    pub rated_titles: i64,
    /// Сколько разных франшиз в вашей истории: сезоны одной франшизы вкус считают один раз.
    pub franchises: i64,
    /// Жанры, которые в вашей истории встречаются заметно чаще, чем в каталоге.
    pub typical_genres: Vec<TasteGenre>,
    /// Теги, которые в вашей истории встречаются заметно чаще, чем в каталоге.
    pub typical_tags: Vec<TasteTag>,
    pub fit: TasteFit,
}

pub async fn load(db: &PgPool, user_id: i64) -> Result<TasteSummary, ApiError> {
    let p = taste::load(db, user_id).await?;
    let mut space = similar::load_space(db, MediaType::Anime).await?;
    let model = Model::build(&mut space, &p.titles);
    let names: HashMap<String, &str> = p
        .genres
        .iter()
        .map(|g| (genre_feature(g.id, &g.name), g.name.as_str()))
        .collect();
    let mut typical_genres = Vec::new();
    let mut typical_tags = Vec::new();
    for t in model.top_typical(TYPICAL_POOL) {
        let count = t.franchises as i64;
        if let Some(name) = names.get(&t.feature) {
            typical_genres.push(TasteGenre {
                name: (*name).to_string(),
                count,
            });
            continue;
        }
        let (key, bucket) = split_feature(&t.feature);
        if let Some(def) = vocab::find(key) {
            typical_tags.push(TasteTag {
                key: key.to_string(),
                ru: def.ru.to_string(),
                bucket: bucket.map(str::to_string),
                count,
            });
        }
    }
    typical_genres.truncate(SHOWN_GENRES);
    typical_tags.truncate(SHOWN_TAGS);
    Ok(TasteSummary {
        signal_titles: p.titles.len() as i64,
        rated_titles: p.scale.rated() as i64,
        franchises: model.franchises() as i64,
        typical_genres,
        typical_tags,
        fit: TasteFit {
            validation: model.validation(),
            trust: model.trust(),
            rated_franchises: model.rated_franchises() as i64,
        },
    })
}
