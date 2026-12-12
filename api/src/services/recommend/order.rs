//! Порядок выдачи подбора: вкус (жанры и теги из профиля пользователя), качество (оценка каталога) и малый бонус популярности. Здесь же «почему подходит»
//! по любимым тегам. Чистые функции без БД: кандидата читает `browse`, профиль строит `taste`.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::FromRow;
use utoipa::ToSchema;

use super::taste::{LIKED, TasteProfile};
use crate::services::tags::vocab::{self, feature_key, split_feature};

/// Вес вкуса (среднее по жанрам тайтла), качества (оценка и популярность) и бонус продолжения в итоговом порядке.
const TASTE_WEIGHT: f64 = 1.0;
const QUALITY_WEIGHT: f64 = 0.35;
/// Бонус популярности не больше этого значения (логарифм числа участников Shikimori, 100 тыс. участников — максимум).
const POPULARITY_MAX: f64 = 0.15;
/// Сколько совпавших любимых тегов показываем.
const MATCHED_TAGS: usize = 3;
/// Сколько совпавших любимых жанров показываем.
const MATCHED_GENRES: usize = 3;
/// Доли двух оценок вкуса: по весам признаков (жанры и теги) и по сходству с тайтлами дневника (`similar`). Сходство точнее ловит «как мои любимые»,
/// веса признаков держат общие предпочтения. `SIMILAR_GAIN` растягивает предсказание сходства (оно в единицах сигнала и редко выше 0,6) до масштаба весов.
const WEIGHTS_SHARE: f64 = 0.4;
const SIMILAR_SHARE: f64 = 0.6;
const SIMILAR_GAIN: f64 = 1.5;
/// Вес вкуса по тегам относительно вкуса по жанрам: теги добавляются к жанрам, а не заменяют их. Неизвестный профилю тег добавляет ноль, поэтому
/// размеченный тайтл с чужими тегами стоит ровно столько же, сколько неразмеченный с теми же жанрами.
const TAG_WEIGHT: f64 = 1.0;
/// Нижняя граница масштаба вкуса: у тонкого профиля (мало оценок) слабые веса не раздуваются до «любимого».
const TASTE_FLOOR: f64 = 0.25;
/// Вкус после нормировки не выходит за эти пределы: жанры и теги складываются, и сумма может превысить единицу.
const TASTE_LIMIT: f64 = 1.5;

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

/// Все признаки кандидата для сходства: жанры (`similar::genre_feature`) и теги.
pub(super) fn features_of(c: &Candidate) -> Vec<String> {
    c.genre_ids
        .iter()
        .map(|g| super::similar::genre_feature(*g))
        .chain(tag_features_of(c))
        .collect()
}

/// Признаки кандидата по тегам (`vocab::feature_key`): флаг — ключ, уровень — ключ с корзиной.
fn tag_features_of(c: &Candidate) -> impl Iterator<Item = String> + '_ {
    c.tag_keys
        .iter()
        .zip(&c.tag_levels)
        .map(|(tag, level)| feature_key(tag, *level))
}

/// Веса вкуса пользователя для порядка и «почему подходит». `scale` — самый сильный вес профиля (не меньше `TASTE_FLOOR`): вкус кандидата делится на него,
/// чтобы самая любимая черта давала единицу и не тонула рядом с оценкой каталога и популярностью.
pub(super) struct Weights {
    genres: HashMap<i64, f64>,
    tags: HashMap<String, f64>,
    scale: f64,
}

impl Weights {
    pub fn new(genres: HashMap<i64, f64>, tags: HashMap<String, f64>) -> Self {
        let scale = genres
            .values()
            .chain(tags.values())
            .fold(TASTE_FLOOR, |m, w| m.max(w.abs()));
        Weights {
            genres,
            tags,
            scale,
        }
    }

    pub fn from_profile(p: &TasteProfile) -> Self {
        Self::new(
            p.genres.iter().map(|g| (g.id, g.weight)).collect(),
            p.tags.iter().map(|t| (t.key.clone(), t.weight)).collect(),
        )
    }
}

/// Итоговая оценка порядка (`similar` — предсказание по сходству с дневником): вкус и качество (оценка и популярность). Вкус — среднее веса жанров тайтла (неизвестные жанры дают ноль) плюс среднее веса его
/// тегов (неизвестные дают ноль): жанры у источников неполны, теги закрывают этот пробел. Сумма делится на самый сильный вес профиля.
pub(super) fn rank(w: &Weights, c: &Candidate, similar: f64) -> f64 {
    let genre_taste = if c.genre_ids.is_empty() {
        0.0
    } else {
        c.genre_ids
            .iter()
            .map(|g| w.genres.get(g).copied().unwrap_or(0.0))
            .sum::<f64>()
            / c.genre_ids.len() as f64
    };
    let features: Vec<String> = tag_features_of(c).collect();
    let tag_taste = if features.is_empty() {
        0.0
    } else {
        features
            .iter()
            .map(|f| w.tags.get(f).copied().unwrap_or(0.0))
            .sum::<f64>()
            / features.len() as f64
    };
    let by_weights = (genre_taste + TAG_WEIGHT * tag_taste) / w.scale;
    let taste = (WEIGHTS_SHARE * by_weights + SIMILAR_SHARE * SIMILAR_GAIN * similar)
        .clamp(-TASTE_LIMIT, TASTE_LIMIT);
    let quality = c.score.map_or(0.0, |s| ((s - 7.0) / 3.0).clamp(-1.0, 1.0));
    let popularity = ((f64::from(c.members) + 1.0).log10() / 5.0).clamp(0.0, 1.0) * POPULARITY_MAX;
    TASTE_WEIGHT * taste + QUALITY_WEIGHT * quality + popularity
}

/// «Любимое» для объяснения: вес не меньше порога «понравилось» (`LIKED`). Ничтожный плюс у общего жанра или тега («взрослые герои» есть почти у всех) любовью не считается.
fn loved(weight: f64) -> bool {
    weight >= LIKED
}

/// Любимые жанры кандидата для «почему подходит», самые весомые первыми.
pub(super) fn matched_genres(w: &Weights, c: &Candidate) -> Vec<String> {
    let mut m: Vec<(f64, &String)> = c
        .genre_ids
        .iter()
        .zip(&c.genre_names)
        .filter_map(|(g, n)| w.genres.get(g).filter(|x| loved(**x)).map(|x| (*x, n)))
        .collect();
    m.sort_by(|a, b| b.0.total_cmp(&a.0));
    m.into_iter()
        .take(MATCHED_GENRES)
        .map(|(_, n)| n.clone())
        .collect()
}

/// Любимые теги кандидата для «почему подходит», самые весомые первыми.
pub(super) fn matched_tags(w: &Weights, c: &Candidate) -> Vec<MatchedTag> {
    let mut m: Vec<(f64, String)> = tag_features_of(c)
        .filter_map(|f| w.tags.get(&f).filter(|x| loved(**x)).map(|x| (*x, f)))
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

    fn weights(genres: &[(i64, f64)], tags: &[(&str, f64)]) -> Weights {
        Weights::new(
            genres.iter().copied().collect(),
            tags.iter().map(|(k, w)| ((*k).to_string(), *w)).collect(),
        )
    }

    #[test]
    fn a_loved_genre_lifts_a_title_and_a_disliked_one_sinks_it() {
        let w = weights(&[(1, 0.8), (2, -0.8)], &[]);
        let loved = rank(&w, &cand(&[1], Some(7.0), 1000), 0.0);
        let neutral = rank(&w, &cand(&[3], Some(7.0), 1000), 0.0);
        let disliked = rank(&w, &cand(&[2], Some(7.0), 1000), 0.0);
        assert!(loved > neutral && neutral > disliked);
    }

    #[test]
    fn a_loved_tag_lifts_a_tagged_title_and_unknown_tags_change_nothing() {
        let w = weights(
            &[],
            &[("isekai", 0.8), ("school", -0.8), ("fanservice:high", 0.6)],
        );
        let base = || cand(&[], Some(7.0), 1000);
        let loved = rank(&w, &tagged(base(), &[("isekai", None)]), 0.0);
        let disliked = rank(&w, &tagged(base(), &[("school", None)]), 0.0);
        let untagged = rank(&w, &base(), 0.0);
        assert!(loved > untagged && untagged > disliked);
        // уровень читается корзиной: высокий фансервис любим, низкий профилю неизвестен
        let high = rank(&w, &tagged(base(), &[("fanservice", Some(3))]), 0.0);
        let low = rank(&w, &tagged(base(), &[("fanservice", Some(0))]), 0.0);
        assert!(high > low);
        assert!(
            (low - untagged).abs() < 1e-9,
            "неизвестные профилю теги вкус не меняют"
        );
    }

    #[test]
    fn one_common_tag_does_not_outweigh_a_title_that_matches_several_loved_ones() {
        // раньше средний вес считался только по известным тегам: единственный общий тег давал тайтлу полный вес
        let w = weights(
            &[],
            &[
                ("adult_cast", 0.2),
                ("game_world", 0.8),
                ("tournament_battles", 0.7),
                ("weak_to_strong", 0.6),
            ],
        );
        let base = || cand(&[], Some(7.0), 1000);
        let common = rank(
            &w,
            &tagged(
                base(),
                &[
                    ("adult_cast", None),
                    ("romance_main", None),
                    ("slow_burn", None),
                    ("slice_of_life", None),
                ],
            ),
            0.0,
        );
        let rpg = rank(
            &w,
            &tagged(
                base(),
                &[
                    ("game_world", None),
                    ("tournament_battles", None),
                    ("weak_to_strong", None),
                    ("romance_main", None),
                ],
            ),
            0.0,
        );
        assert!(rpg > common, "{rpg} <= {common}");
    }

    #[test]
    fn taste_is_normalized_so_it_can_beat_a_catalog_legend() {
        // самый сильный вес профиля даёт единицу вкуса: тайтл по любимому жанру со средней оценкой обгоняет «легенду» вне вкуса
        let w = weights(&[(1, 0.4), (2, 0.0)], &[]);
        let liked = rank(&w, &cand(&[1], Some(7.5), 5_000), 0.0);
        let legend = rank(&w, &cand(&[2], Some(9.2), 900_000), 0.0);
        assert!(liked > legend, "{liked} <= {legend}");
    }

    #[test]
    fn only_clearly_loved_features_are_named_and_the_strongest_come_first() {
        let w = weights(
            &[(1, 0.05), (2, 0.5)],
            &[
                ("isekai", 0.4),
                ("adult_cast", 0.04),
                ("fanservice:high", 0.9),
            ],
        );
        let c = tagged(
            cand(&[1, 2], Some(7.0), 1000),
            &[
                ("isekai", None),
                ("adult_cast", None),
                ("harem", None),
                ("fanservice", Some(3)),
            ],
        );
        let tags = matched_tags(&w, &c);
        let got: Vec<(&str, Option<&str>)> = tags
            .iter()
            .map(|t| (t.key.as_str(), t.bucket.as_deref()))
            .collect();
        assert_eq!(
            got,
            [("fanservice", Some("high")), ("isekai", None)],
            "ничтожный плюс общего тега любовью не считается"
        );
        assert_eq!(tags[1].ru, "Исекай");
        assert_eq!(
            matched_genres(&w, &c),
            ["g2"],
            "жанр с весом 0,05 не «нравится»"
        );
    }

    #[test]
    fn similarity_to_loved_titles_lifts_and_to_disliked_ones_sinks_beyond_the_weights() {
        let w = weights(&[], &[]);
        let base = cand(&[], Some(7.0), 1000);
        assert!(
            rank(&w, &base, 0.6) > rank(&w, &base, 0.0)
                && rank(&w, &base, -0.6) < rank(&w, &base, 0.0)
        );
    }

    #[test]
    fn quality_breaks_ties_and_a_missing_score_is_neutral() {
        let w = weights(&[], &[]);
        assert!(
            rank(&w, &cand(&[], Some(9.0), 1000), 0.0) > rank(&w, &cand(&[], Some(6.0), 1000), 0.0)
        );
        let none = rank(&w, &cand(&[], None, 1000), 0.0);
        assert!(rank(&w, &cand(&[], Some(8.0), 1000), 0.0) > none);
    }

    #[test]
    fn popularity_is_a_small_bonus_only() {
        let w = weights(&[], &[]);
        let big = rank(&w, &cand(&[], Some(7.0), 1_000_000), 0.0);
        let small = rank(&w, &cand(&[], Some(7.0), 10), 0.0);
        assert!(big > small && big - small <= POPULARITY_MAX + 1e-9);
    }
}
