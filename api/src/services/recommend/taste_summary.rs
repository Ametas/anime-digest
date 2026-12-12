//! Сводка вкуса для экрана «Рекомендации»: что алгоритм узнал о пользователе по его дневнику. Нужна, чтобы подбор можно было проверить глазами (если вы любите
//! мечи и RPG, а в сводке их нет, дело во вкусе, а не в порядке выдачи) и чтобы пользователь видел, на чём построены советы.

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    similar::{self, Space},
    taste::{self, LIKED, TAG_MIN_COUNT},
};
use crate::{
    error::ApiError,
    services::tags::{
        metrics::loo_correlation,
        vocab::{self, split_feature},
    },
};

/// Сколько признаков каждого вида показываем.
const LOVED: usize = 8;
const DISLIKED: usize = 5;

#[derive(Debug, Serialize, ToSchema)]
pub struct TasteGenre {
    pub name: String,
    /// Сколько ваших тайтлов с этим жанром учтено.
    pub count: i64,
}

/// Тег вкуса; у тегов-уровней `bucket` — `low` (0–1) или `high` (2–3).
#[derive(Debug, Serialize, ToSchema)]
pub struct TasteTag {
    pub key: String,
    pub ru: String,
    pub bucket: Option<String>,
    pub count: i64,
}

/// Насколько хорошо вкус предсказывает ваши же оценки: каждый тайтл дневника угадывается по остальным, число — корреляция предсказания с настоящей оценкой
/// (−1…1; около нуля — не лучше случайного). `null` — тайтлов мало. Две модели рядом, чтобы видеть, какая из них вас понимает.
#[derive(Debug, Serialize, ToSchema)]
pub struct TasteFit {
    /// По весам жанров и тегов.
    pub by_features: Option<f64>,
    /// По сходству с вашими тайтлами (на этом строится порядок выдачи вместе с весами).
    pub by_similarity: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TasteSummary {
    /// Сколько ваших тайтлов дали сигнал вкусу (без «в планах»).
    pub signal_titles: i64,
    /// Сколько из них с оценкой.
    pub rated_titles: i64,
    pub loved_genres: Vec<TasteGenre>,
    pub disliked_genres: Vec<TasteGenre>,
    pub loved_tags: Vec<TasteTag>,
    pub disliked_tags: Vec<TasteTag>,
    pub fit: TasteFit,
}

pub async fn load(db: &PgPool, user_id: i64) -> Result<TasteSummary, ApiError> {
    let p = taste::load(db, user_id).await?;
    let genre = |g: &taste::GenreWeight| TasteGenre {
        name: g.name.clone(),
        count: g.count as i64,
    };
    let tag = |t: &taste::TagWeight| {
        let (key, bucket) = split_feature(&t.key);
        vocab::find(key).map(|def| TasteTag {
            key: key.to_string(),
            ru: def.ru.to_string(),
            bucket: bucket.map(str::to_string),
            count: t.count as i64,
        })
    };
    let (idf, unseen) = similar::load_idf(db).await?;
    let mut space = Space::new(idf, unseen);
    let known: Vec<_> = p.titles.iter().map(|t| space.known(t)).collect();
    let samples: Vec<(f64, Vec<String>)> = p
        .titles
        .iter()
        .map(|t| (t.signal, t.features.clone()))
        .collect();
    let fit = TasteFit {
        by_features: loo_correlation(&samples),
        by_similarity: space.leave_one_out(&known),
    };
    Ok(TasteSummary {
        signal_titles: p.titles.len() as i64,
        rated_titles: p.scale.rated() as i64,
        loved_genres: p
            .genres
            .iter()
            .filter(|g| g.weight >= LIKED && g.count >= TAG_MIN_COUNT)
            .take(LOVED)
            .map(genre)
            .collect(),
        disliked_genres: p
            .genres
            .iter()
            .rev()
            .filter(|g| g.weight <= -LIKED && g.count >= TAG_MIN_COUNT)
            .take(DISLIKED)
            .map(genre)
            .collect(),
        loved_tags: p
            .tags
            .iter()
            .filter(|t| t.weight >= LIKED)
            .take(LOVED)
            .filter_map(tag)
            .collect(),
        fit,
        disliked_tags: p
            .tags
            .iter()
            .rev()
            .filter(|t| t.weight <= -LIKED)
            .take(DISLIKED)
            .filter_map(tag)
            .collect(),
    })
}
