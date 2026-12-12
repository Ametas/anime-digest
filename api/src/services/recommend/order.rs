//! Порядок выдачи подбора: вкус (жанры и теги из профиля пользователя), качество (оценка каталога) и малый бонус популярности. Здесь же «почему подходит»
//! по любимым тегам. Чистые функции без БД: кандидата читает `browse`, профиль строит `taste`.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::FromRow;
use utoipa::ToSchema;

use crate::services::tags::vocab::{self, feature_key, split_feature};

/// Вес вкуса (среднее по жанрам тайтла), качества (оценка и популярность) и бонус продолжения в итоговом порядке.
const TASTE_WEIGHT: f64 = 1.0;
const QUALITY_WEIGHT: f64 = 0.35;
/// Бонус популярности не больше этого значения (логарифм числа участников Shikimori, 100 тыс. участников — максимум).
const POPULARITY_MAX: f64 = 0.15;
/// Сколько совпавших любимых тегов показываем.
const MATCHED_TAGS: usize = 3;
/// Доля тегов во вкусе, когда у тайтла они есть (остальное — жанры). У неразмеченного тайтла вкус — только жанры, без штрафа за отсутствие тегов.
const TAG_SHARE: f64 = 0.5;

/// Любимый тег пользователя, который есть у тайтла. У тегов-уровней `bucket` — `low` (0–1) или `high` (2–3): клиент подписывает её сам.
#[derive(Debug, Serialize, ToSchema)]
pub struct MatchedTag {
    pub key: String,
    pub ru: String,
    pub bucket: Option<String>,
}

#[derive(FromRow)]
pub(super) struct Candidate {
    pub id: i64,
    pub score: Option<f64>,
    pub members: i32,
    pub genre_ids: Vec<i64>,
    pub genre_names: Vec<String>,
    /// Теги тайтла (текущая разметка) и их уровни: параллельные массивы, у флагов уровень пуст.
    pub tag_keys: Vec<String>,
    pub tag_levels: Vec<Option<i16>>,
}

/// Признаки кандидата по тегам (`vocab::feature_key`): флаг — ключ, уровень — ключ с корзиной.
fn tag_features_of(c: &Candidate) -> impl Iterator<Item = String> + '_ {
    c.tag_keys
        .iter()
        .zip(&c.tag_levels)
        .map(|(tag, level)| feature_key(tag, *level))
}

/// Среднее весов известных признаков; `None`, если ни один не известен профилю.
fn mean_weight(weights: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    let known: Vec<f64> = weights.flatten().collect();
    (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
}

/// Итоговая оценка порядка: вкус и качество (оценка и популярность). Вкус — среднее веса жанров тайтла (неизвестные жанры дают ноль), а у размеченного
/// тайтла — смесь со средним веса его тегов, которые профиль знает (`TAG_SHARE`): жанры у источников неполны, теги закрывают этот пробел. Нет известных
/// тегов — вкус только по жанрам, без штрафа за отсутствие разметки.
pub(super) fn rank(weights: &HashMap<i64, f64>, tags: &HashMap<String, f64>, c: &Candidate) -> f64 {
    let genre_taste = if c.genre_ids.is_empty() {
        0.0
    } else {
        c.genre_ids
            .iter()
            .map(|g| weights.get(g).copied().unwrap_or(0.0))
            .sum::<f64>()
            / c.genre_ids.len() as f64
    };
    let taste = match mean_weight(tag_features_of(c).map(|f| tags.get(&f).copied())) {
        Some(tag_taste) => (1.0 - TAG_SHARE) * genre_taste + TAG_SHARE * tag_taste,
        None => genre_taste,
    };
    let quality = c.score.map_or(0.0, |s| ((s - 7.0) / 3.0).clamp(-1.0, 1.0));
    let popularity = ((f64::from(c.members) + 1.0).log10() / 5.0).clamp(0.0, 1.0) * POPULARITY_MAX;
    TASTE_WEIGHT * taste + QUALITY_WEIGHT * quality + popularity
}

/// Любимые теги кандидата для «почему подходит»: положительный вес профиля, самые весомые первыми.
pub(super) fn matched_tags(love: &HashMap<String, f64>, c: &Candidate) -> Vec<MatchedTag> {
    let mut m: Vec<(f64, String)> = tag_features_of(c)
        .filter_map(|f| love.get(&f).map(|w| (*w, f)))
        .collect();
    m.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    m.into_iter()
        .take(MATCHED_TAGS)
        .filter_map(|(_, feature)| {
            let (key, bucket) = split_feature(&feature);
            let def = vocab::find(key)?;
            Some(MatchedTag {
                key: key.to_string(),
                ru: def.ru.to_string(),
                bucket: bucket.map(str::to_string),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(genres: &[i64], score: Option<f64>, members: i32) -> Candidate {
        Candidate {
            id: 1,
            score,
            members,
            genre_ids: genres.to_vec(),
            genre_names: genres.iter().map(|g| format!("g{g}")).collect(),
            tag_keys: Vec::new(),
            tag_levels: Vec::new(),
        }
    }

    fn tagged(mut c: Candidate, tags: &[(&str, Option<i16>)]) -> Candidate {
        c.tag_keys = tags.iter().map(|(t, _)| (*t).to_string()).collect();
        c.tag_levels = tags.iter().map(|(_, l)| *l).collect();
        c
    }

    #[test]
    fn a_loved_genre_lifts_a_title_and_a_disliked_one_sinks_it() {
        let w = HashMap::from([(1, 0.8), (2, -0.8)]);
        let loved = rank(&w, &HashMap::new(), &cand(&[1], Some(7.0), 1000));
        let neutral = rank(&w, &HashMap::new(), &cand(&[3], Some(7.0), 1000));
        let disliked = rank(&w, &HashMap::new(), &cand(&[2], Some(7.0), 1000));
        assert!(loved > neutral && neutral > disliked);
    }

    #[test]
    fn a_loved_tag_lifts_a_tagged_title_and_an_untagged_one_is_not_punished() {
        let genres = HashMap::new();
        let tags = HashMap::from([
            ("isekai".to_string(), 0.8),
            ("school".to_string(), -0.8),
            ("fanservice:high".to_string(), 0.6),
        ]);
        let base = || cand(&[], Some(7.0), 1000);
        let loved = rank(&genres, &tags, &tagged(base(), &[("isekai", None)]));
        let disliked = rank(&genres, &tags, &tagged(base(), &[("school", None)]));
        let untagged = rank(&genres, &tags, &base());
        assert!(loved > untagged && untagged > disliked);
        // уровень читается корзиной: высокий фансервис любим, низкий профилю неизвестен
        let high = rank(&genres, &tags, &tagged(base(), &[("fanservice", Some(3))]));
        let low = rank(&genres, &tags, &tagged(base(), &[("fanservice", Some(0))]));
        assert!(high > low);
        assert!(
            (low - untagged).abs() < 1e-9,
            "неизвестные профилю теги вкус не меняют"
        );
    }

    #[test]
    fn matched_tags_are_the_loved_ones_of_the_title_strongest_first() {
        let love = HashMap::from([
            ("isekai".to_string(), 0.4),
            ("fanservice:high".to_string(), 0.9),
        ]);
        let c = tagged(
            cand(&[], Some(7.0), 1000),
            &[("isekai", None), ("harem", None), ("fanservice", Some(3))],
        );
        let m = matched_tags(&love, &c);
        let got: Vec<(&str, Option<&str>)> = m
            .iter()
            .map(|t| (t.key.as_str(), t.bucket.as_deref()))
            .collect();
        assert_eq!(got, [("fanservice", Some("high")), ("isekai", None)]);
        assert_eq!(m[1].ru, "Исекай");
    }

    #[test]
    fn quality_breaks_ties_and_a_missing_score_is_neutral() {
        let w = HashMap::new();
        assert!(
            rank(&w, &HashMap::new(), &cand(&[], Some(9.0), 1000))
                > rank(&w, &HashMap::new(), &cand(&[], Some(6.0), 1000))
        );
        let none = rank(&w, &HashMap::new(), &cand(&[], None, 1000));
        assert!(rank(&w, &HashMap::new(), &cand(&[], Some(8.0), 1000)) > none);
    }

    #[test]
    fn popularity_is_a_small_bonus_only() {
        let w = HashMap::new();
        let big = rank(&w, &HashMap::new(), &cand(&[], Some(7.0), 1_000_000));
        let small = rank(&w, &HashMap::new(), &cand(&[], Some(7.0), 10));
        assert!(big > small && big - small <= POPULARITY_MAX + 1e-9);
    }
}
