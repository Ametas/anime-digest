//! Офлайн-оценка подбора на дневнике владельца: «без одной франшизы». Каждую франшизу истории по очереди убираем, пересчитываем модель по остальным и ранжируем весь каталог
//! (головы франшиз, кроме оставшихся в истории): на каком месте оказалась убранная. Так видно, находит ли подбор то, что человек сам выбрал бы, и лучше ли он простых
//! правил (случайно, по популярности, по оценке каталога). Единица разбиения — франшиза целиком: сезоны одной франшизы подсказывали бы друг друга.
//! Рядом варианты модели (число соседей, примесь популярности): франшизы делятся на половину для подбора варианта и половину для отчёта, чтобы выбранный вариант
//! проверялся не на тех же точках, на которых выбирался. Чистая функция [`evaluate`] без БД; [`run`] собирает данные и считает на отдельном потоке.

use std::collections::HashSet;

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    order::{Candidate, features_of, quality, rank, rank_with},
    pool::{self, Popularity},
    similar::{self, FeatureWeights, Item, Model, Params, Space},
    taste::{self, TitleSignal},
};
use crate::{error::ApiError, services::tags::vocab};

/// Минимум франшиз истории, с которых оценка осмысленна.
const MIN_FOLDS: usize = 8;
/// Насколько близко интерес двух кандидатов к истории, чтобы считать их двойниками.
const LOOKALIKE_TOLERANCE: f64 = 0.005;
/// Пороги «попал в первые k».
const TOP: [usize; 3] = [10, 50, 100];
/// Веса популярности (перцентиль числа участников по каталогу) в вариантах с примесью.
const POP_MEDIUM: f64 = 0.30;
const POP_MORE: f64 = 0.45;
const POP_HEAVY: f64 = 0.60;
/// Варианты числа соседей рядом с боевым.
const FEW_NEIGHBORS: usize = 5;
const MANY_NEIGHBORS: usize = 20;
/// «Все франшизы истории» для ядерных вариантов (больше любой истории).
const ALL_NEIGHBORS: usize = 1000;

/// Варианты порядка в том порядке, в каком их считает [`evaluate`] и показывает страница (после `random`). `full` — боевой порядок подбора.
const VARIANTS: [&str; 20] = [
    "popularity",
    "quality",
    "interest_k5",
    "interest_k10",
    "interest_k20",
    "interest_pop30",
    "full",
    "full_k20",
    "full_pop60",
    "full_no_levels",
    "full_levels_half",
    "full_no_genres",
    "full_no_art",
    "full_flags_only",
    "full_k40",
    "full_k20_levels_half",
    "full_k20_pop45",
    "full_k20_levels_half_pop45",
    "full_kernel2",
    "full_kernel4",
];

/// Опыт над боевым порядком: другие веса классов признаков, число соседей и степень ядра в сходстве, вес популярности.
struct Experiment {
    classes: FeatureWeights,
    params: Params,
    pop: f64,
}

const ALL_CLASSES: FeatureWeights = FeatureWeights {
    genres: 1.0,
    levels: 1.0,
    art: 1.0,
};
const HALF_LEVELS: FeatureWeights = FeatureWeights {
    genres: 1.0,
    levels: 0.5,
    art: 1.0,
};
const DEFAULT_PARAMS: Params = Params {
    neighbors: 10,
    power: 0.0,
};
const K20: Params = Params {
    neighbors: MANY_NEIGHBORS,
    power: 0.0,
};

/// Опыты, идущие в [`VARIANTS`] после основных (в том же порядке).
const EXPERIMENTS: [Experiment; 11] = [
    Experiment {
        classes: FeatureWeights {
            levels: 0.0,
            ..ALL_CLASSES
        },
        params: DEFAULT_PARAMS,
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
    Experiment {
        classes: HALF_LEVELS,
        params: DEFAULT_PARAMS,
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
    Experiment {
        classes: FeatureWeights {
            genres: 0.0,
            ..ALL_CLASSES
        },
        params: DEFAULT_PARAMS,
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
    Experiment {
        classes: FeatureWeights {
            art: 0.0,
            ..ALL_CLASSES
        },
        params: DEFAULT_PARAMS,
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
    Experiment {
        classes: FeatureWeights {
            genres: 0.0,
            levels: 0.0,
            art: 0.0,
        },
        params: DEFAULT_PARAMS,
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
    Experiment {
        classes: ALL_CLASSES,
        params: Params {
            neighbors: 40,
            power: 0.0,
        },
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
    Experiment {
        classes: HALF_LEVELS,
        params: K20,
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
    Experiment {
        classes: ALL_CLASSES,
        params: K20,
        pop: POP_MORE,
    },
    Experiment {
        classes: HALF_LEVELS,
        params: K20,
        pop: POP_MORE,
    },
    Experiment {
        classes: ALL_CLASSES,
        params: Params {
            neighbors: ALL_NEIGHBORS,
            power: 2.0,
        },
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
    Experiment {
        classes: ALL_CLASSES,
        params: Params {
            neighbors: ALL_NEIGHBORS,
            power: 4.0,
        },
        pop: crate::services::recommend::order::POPULARITY_WEIGHT,
    },
];

#[derive(Debug, Serialize, ToSchema)]
pub struct EvalModel {
    /// `random`, `popularity`, `quality` (оценка каталога), `interest_k5/k10/k20` (сходство с историей при 5, 10 и 20 соседях), `interest_pop30` (сходство при
    /// 10 соседях плюс перцентиль популярности с весом 0,30), `full` (боевой порядок: 10 соседей, популярность 0,30, качество каталога, ниша, без кнопок и бонуса
    /// продолжений), `full_k20`, `full_pop60` (он же при 20 соседях и с весом популярности 0,60), `full_no_levels`, `full_levels_half`, `full_no_genres`,
    /// `full_no_art`, `full_flags_only` (он же без уровней, с уровнями вполсилы, без жанров источников, без флагов рисовки, только флаги), `full_k40` (40 соседей),
    /// `full_k20_levels_half`, `full_k20_pop45`, `full_k20_levels_half_pop45` (сочетания), `full_kernel2`, `full_kernel4` (вся история с весом соседа «сходство в степени 2 и 4»).
    pub key: String,
    /// Средний перцентиль убранной франшизы среди кандидатов, 0…1 (0,5 — как случайно, 1 — всегда первая).
    pub percentile: f64,
    /// Он же отдельно на половине франшиз «для подбора варианта» и на половине «для отчёта»; `null` — в половине нет франшиз.
    pub percentile_tune: Option<f64>,
    pub percentile_report: Option<f64>,
    /// Медианное место убранной франшизы (1 — лучшее).
    pub median_rank: f64,
    /// Доля убранных франшиз, оказавшихся в первых 10, 50 и 100.
    pub hit10: f64,
    pub hit50: f64,
    pub hit100: f64,
    /// Доля попаданий в первые 50 на половине «для подбора» и «для отчёта».
    pub hit50_tune: Option<f64>,
    pub hit50_report: Option<f64>,
    /// Доля попаданий в первые 50 отдельно для редких, средних и популярных убранных франшиз (по числу участников); `null` — франшиз мало.
    pub hit50_by_popularity: Vec<Option<f64>>,
}

/// Тег убранной франшизы: русское название и встречается ли он в остальной истории характерно (иначе франшиза несёт то, чего у вас больше нигде нет).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FranchiseTag {
    pub ru: String,
    pub typical: bool,
}

/// Ближайшая к убранной франшиза истории и сходство с ней, 0…1.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FranchiseNeighbor {
    pub name: String,
    pub similarity: f64,
}

/// Разбор одной убранной франшизы: что с ней вышло и почему. Нужен, чтобы видеть, чего не хватает словарю тегов, а не гадать.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FranchiseReport {
    pub name: String,
    /// Место среди кандидатов по боевому порядку (1 — лучшее) и размер набора кандидатов.
    pub place: i64,
    pub pool: i64,
    /// Перцентиль популярности убранной франшизы по каталогу, 0…1.
    pub popularity: f64,
    /// Сколько кандидатов неотличимы от неё по сходству с историей (интерес с точностью до 0,005): двойники по признакам. Много двойников — словарь слишком грубый.
    pub lookalikes: i64,
    /// Три ближайшие франшизы остальной истории.
    pub neighbors: Vec<FranchiseNeighbor>,
    /// Теги франшизы из словаря (без жанров источников).
    pub tags: Vec<FranchiseTag>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Evaluation {
    /// Разбор каждой убранной франшизы, самые неудачные первыми.
    pub franchises: Vec<FranchiseReport>,
    /// Медианное число двойников по франшизам.
    pub median_lookalikes: i64,
    /// Сколько франшиз истории оценено.
    pub folds: i64,
    /// Из них в половине «для подбора варианта» и «для отчёта» (деление по хешу франшизы, одно и то же при каждом запуске).
    pub tune_folds: i64,
    pub report_folds: i64,
    /// Сколько пропущено (убранной франшизы нет среди видимых кандидатов каталога).
    pub skipped: i64,
    /// Кандидатов в каталоге (головы франшиз и тайтлы без франшизы).
    pub candidates: i64,
    /// Границы терцилей популярности убранных франшиз: число участников, ниже которого франшиза «редкая», и ниже которого «средняя».
    pub popularity_bounds: Vec<i64>,
    pub models: Vec<EvalModel>,
}

fn key_of(franchise: Option<i64>, title_id: i64) -> i64 {
    franchise.unwrap_or(-title_id)
}

/// Половина разбиения: детерминированный бит от ключа франшизы (`true` — «для подбора варианта»).
fn is_tune(key: i64) -> bool {
    (key as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 63 == 0
}

/// Место цели среди оценок кандидатов (1 — лучшее; при равных оценках — среднее место).
fn place(scores: &[f64], target: usize) -> f64 {
    let t = scores[target];
    let greater = scores.iter().filter(|s| **s > t).count();
    let equal_others = scores.iter().filter(|s| **s == t).count() - 1;
    1.0 + greater as f64 + equal_others as f64 / 2.0
}

struct Fold {
    /// Место убранной франшизы по каждому из [`VARIANTS`].
    places: Vec<f64>,
    pool: usize,
    members: i64,
    tune: bool,
    detail: FranchiseReport,
}

fn scores_of(
    set: &[usize],
    pool: &[Candidate],
    items: &[Item],
    models: &[(usize, Model)],
) -> Vec<Vec<f64>> {
    let at = |k: usize| {
        models
            .iter()
            .find(|(n, _)| *n == k)
            .map(|(_, m)| m)
            .expect("model of this size is built")
    };
    let (few, base, many) = (
        at(FEW_NEIGHBORS),
        at(Params::default().neighbors),
        at(MANY_NEIGHBORS),
    );
    let mut out: Vec<Vec<f64>> =
        vec![Vec::with_capacity(set.len()); VARIANTS.len() - EXPERIMENTS.len()];
    for &i in set {
        let c = &pool[i];
        let a = base.assess(&items[i], None);
        let a_many = many.assess(&items[i], None);
        let row = [
            f64::from(c.members),
            quality(c),
            few.assess(&items[i], None).interest,
            a.interest,
            a_many.interest,
            a.interest + POP_MEDIUM * c.popularity,
            rank(&a, c),
            rank(&a_many, c),
            rank_with(&a, c, POP_HEAVY),
        ];
        for (col, v) in out.iter_mut().zip(row) {
            col.push(v);
        }
    }
    out
}

/// Оценка модели на всех франшизах истории. `pool` — кандидаты каталога (головы франшиз).
pub(super) fn evaluate(
    space: &mut Space,
    titles: &[TitleSignal],
    pool: &[Candidate],
) -> Evaluation {
    let items: Vec<Item> = pool
        .iter()
        .map(|c| space.candidate(features_of(c)))
        .collect();
    let class_items: Vec<Vec<Item>> = EXPERIMENTS
        .iter()
        .map(|e| {
            space.set_classes(e.classes);
            pool.iter()
                .map(|c| space.candidate(features_of(c)))
                .collect()
        })
        .collect();
    space.set_classes(FeatureWeights::default());
    let pool_keys: Vec<i64> = pool.iter().map(|c| key_of(c.franchise, c.id)).collect();
    let mut by_key: Vec<i64> = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();
    for t in titles {
        let k = key_of(t.franchise, t.title_id);
        if seen.insert(k) {
            by_key.push(k);
        }
    }
    let mut folds: Vec<Fold> = Vec::new();
    let mut skipped = 0;
    if by_key.len() >= MIN_FOLDS {
        for held in &by_key {
            let Some(target_in_pool) = pool_keys.iter().position(|k| k == held) else {
                skipped += 1;
                continue;
            };
            let rest: Vec<TitleSignal> = titles
                .iter()
                .filter(|t| key_of(t.franchise, t.title_id) != *held)
                .cloned()
                .collect();
            let remaining: HashSet<i64> = rest
                .iter()
                .map(|t| key_of(t.franchise, t.title_id))
                .collect();
            let models: Vec<(usize, Model)> =
                [FEW_NEIGHBORS, Params::default().neighbors, MANY_NEIGHBORS]
                    .into_iter()
                    .map(|k| {
                        (
                            k,
                            Model::build_with(
                                space,
                                &rest,
                                Params {
                                    neighbors: k,
                                    power: 0.0,
                                },
                            ),
                        )
                    })
                    .collect();
            let set: Vec<usize> = (0..pool.len())
                .filter(|i| !remaining.contains(&pool_keys[*i]))
                .collect();
            let Some(target) = set.iter().position(|i| *i == target_in_pool) else {
                skipped += 1;
                continue;
            };
            let mut scores = scores_of(&set, pool, &items, &models);
            for (e, masked) in EXPERIMENTS.iter().zip(&class_items) {
                space.set_classes(e.classes);
                let model = Model::build_with(space, &rest, e.params);
                scores.push(
                    set.iter()
                        .map(|&i| rank_with(&model.assess(&masked[i], None), &pool[i], e.pop))
                        .collect(),
                );
            }
            space.set_classes(FeatureWeights::default());
            let places: Vec<f64> = scores.iter().map(|s| place(s, target)).collect();
            let base = &models
                .iter()
                .find(|(n, _)| *n == Params::default().neighbors)
                .expect("base model is built")
                .1;
            let detail = franchise_report(
                titles,
                *held,
                base,
                &items[target_in_pool],
                &pool[target_in_pool],
                &scores[INTEREST],
                target,
                places[FULL],
                set.len(),
            );
            folds.push(Fold {
                places,
                pool: set.len(),
                members: i64::from(pool[target_in_pool].members),
                tune: is_tune(*held),
                detail,
            });
        }
    }
    report(&folds, skipped, pool.len())
}

/// Индексы вариантов в [`VARIANTS`] (после `random`), нужные разбору.
const INTEREST: usize = 3;
const FULL: usize = 6;

/// Разбор убранной франшизы `held`: её теги, ближайшие франшизы остальной истории и число «двойников» среди кандидатов.
#[allow(clippy::too_many_arguments)]
fn franchise_report(
    titles: &[TitleSignal],
    held: i64,
    model: &Model,
    item: &Item,
    candidate: &Candidate,
    interest: &[f64],
    target: usize,
    place: f64,
    pool: usize,
) -> FranchiseReport {
    let own: Vec<&TitleSignal> = titles
        .iter()
        .filter(|t| key_of(t.franchise, t.title_id) == held)
        .collect();
    let name = own
        .iter()
        .map(|t| t.name.as_str())
        .min_by_key(|n| n.chars().count())
        .unwrap_or("")
        .to_string();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut tags = Vec::new();
    for f in own.iter().flat_map(|t| t.features.iter()) {
        // порядковые признаки нужны только сходству: уровень описываем корзиной (`darkness:high`)
        if vocab::split_level_feature(f).is_some() {
            continue;
        }
        let (key, bucket) = vocab::split_feature(f);
        let Some(def) = vocab::find(key) else {
            continue;
        };
        if !seen.insert(f.as_str()) {
            continue;
        }
        let ru = match bucket {
            Some("high") => format!("{} ↑", def.ru),
            Some("low") => format!("{} ↓", def.ru),
            _ => def.ru.to_string(),
        };
        tags.push(FranchiseTag {
            ru,
            typical: model.is_typical(f),
        });
    }
    let own_interest = interest[target];
    FranchiseReport {
        name,
        place: place.round() as i64,
        pool: pool as i64,
        popularity: candidate.popularity,
        lookalikes: interest
            .iter()
            .enumerate()
            .filter(|(i, v)| *i != target && (**v - own_interest).abs() <= LOOKALIKE_TOLERANCE)
            .count() as i64,
        neighbors: model
            .neighbors(item, 3)
            .into_iter()
            .map(|(name, similarity)| FranchiseNeighbor { name, similarity })
            .collect(),
        tags,
    }
}

fn percentile(place: f64, pool: usize) -> f64 {
    if pool < 2 {
        0.5
    } else {
        1.0 - (place - 1.0) / (pool as f64 - 1.0)
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n if n % 2 == 1 => v[n / 2],
        n => (v[n / 2 - 1] + v[n / 2]) / 2.0,
    }
}

/// Среднее перцентилей и доля первых 50 по подмножеству франшиз; `None`, если подмножество пусто.
fn half_stats(folds: &[&Fold], places: &dyn Fn(&Fold) -> f64) -> (Option<f64>, Option<f64>) {
    if folds.is_empty() {
        return (None, None);
    }
    let n = folds.len() as f64;
    (
        Some(
            folds
                .iter()
                .map(|f| percentile(places(f), f.pool))
                .sum::<f64>()
                / n,
        ),
        Some(folds.iter().filter(|f| places(f) <= TOP[1] as f64).count() as f64 / n),
    )
}

fn model_report(
    key: &str,
    folds: &[Fold],
    places: &dyn Fn(&Fold) -> f64,
    bounds: &[i64],
) -> EvalModel {
    let n = folds.len() as f64;
    let hit = |k: usize| folds.iter().filter(|f| places(f) <= k as f64).count() as f64 / n;
    let tercile = |lo: i64, hi: i64| {
        let group: Vec<&Fold> = folds
            .iter()
            .filter(|f| f.members >= lo && f.members < hi)
            .collect();
        (group.len() >= 3).then(|| {
            group.iter().filter(|f| places(f) <= TOP[1] as f64).count() as f64 / group.len() as f64
        })
    };
    let tune: Vec<&Fold> = folds.iter().filter(|f| f.tune).collect();
    let rest: Vec<&Fold> = folds.iter().filter(|f| !f.tune).collect();
    let (percentile_tune, hit50_tune) = half_stats(&tune, places);
    let (percentile_report, hit50_report) = half_stats(&rest, places);
    EvalModel {
        key: key.to_string(),
        percentile: folds
            .iter()
            .map(|f| percentile(places(f), f.pool))
            .sum::<f64>()
            / n,
        percentile_tune,
        percentile_report,
        median_rank: median(folds.iter().map(places).collect()),
        hit10: hit(TOP[0]),
        hit50: hit(TOP[1]),
        hit100: hit(TOP[2]),
        hit50_tune,
        hit50_report,
        hit50_by_popularity: vec![
            tercile(i64::MIN, bounds[0]),
            tercile(bounds[0], bounds[1]),
            tercile(bounds[1], i64::MAX),
        ],
    }
}

fn report(folds: &[Fold], skipped: usize, candidates: usize) -> Evaluation {
    let tune_folds = folds.iter().filter(|f| f.tune).count() as i64;
    let mut franchises: Vec<FranchiseReport> = folds.iter().map(|f| f.detail.clone()).collect();
    franchises.sort_by(|a, b| b.place.cmp(&a.place).then(a.name.cmp(&b.name)));
    let median_lookalikes =
        median(folds.iter().map(|f| f.detail.lookalikes as f64).collect()).round() as i64;
    let mut out = Evaluation {
        franchises,
        median_lookalikes,
        folds: folds.len() as i64,
        tune_folds,
        report_folds: folds.len() as i64 - tune_folds,
        skipped: skipped as i64,
        candidates: candidates as i64,
        popularity_bounds: Vec::new(),
        models: Vec::new(),
    };
    if folds.is_empty() {
        return out;
    }
    let mut members: Vec<i64> = folds.iter().map(|f| f.members).collect();
    members.sort_unstable();
    out.popularity_bounds = vec![members[members.len() / 3], members[members.len() * 2 / 3]];
    // случайный порядок: место убранной франшизы равновероятно любое, поэтому доли считаются без перебора
    let random_hit = |subset: &[&Fold], k: usize| {
        (!subset.is_empty()).then(|| {
            subset
                .iter()
                .map(|f| (k as f64 / f.pool as f64).min(1.0))
                .sum::<f64>()
                / subset.len() as f64
        })
    };
    let all: Vec<&Fold> = folds.iter().collect();
    let tune: Vec<&Fold> = folds.iter().filter(|f| f.tune).collect();
    let rest: Vec<&Fold> = folds.iter().filter(|f| !f.tune).collect();
    out.models.push(EvalModel {
        key: "random".into(),
        percentile: 0.5,
        percentile_tune: (!tune.is_empty()).then_some(0.5),
        percentile_report: (!rest.is_empty()).then_some(0.5),
        median_rank: median(folds.iter().map(|f| (f.pool as f64 + 1.0) / 2.0).collect()),
        hit10: random_hit(&all, TOP[0]).unwrap_or(0.0),
        hit50: random_hit(&all, TOP[1]).unwrap_or(0.0),
        hit100: random_hit(&all, TOP[2]).unwrap_or(0.0),
        hit50_tune: random_hit(&tune, TOP[1]),
        hit50_report: random_hit(&rest, TOP[1]),
        hit50_by_popularity: vec![None, None, None],
    });
    for (i, key) in VARIANTS.iter().enumerate() {
        out.models.push(model_report(
            key,
            folds,
            &|f: &Fold| f.places[i],
            &out.popularity_bounds,
        ));
    }
    out
}

/// Оценка для пользователя: профиль и каталог из БД, расчёт на отдельном потоке (секунды на реальном каталоге).
pub async fn run(db: &PgPool, user_id: i64) -> Result<Evaluation, ApiError> {
    let profile = taste::load(db, user_id).await?;
    let mut space = similar::load_space(db).await?;
    let mut pool = pool::catalog_heads(db).await?;
    Popularity::load(db).await?.apply(&mut pool);
    tokio::task::spawn_blocking(move || evaluate(&mut space, &profile.titles, &pool))
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("evaluation task failed: {e}")))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::services::{diary::Status, recommend::taste::Affinity};

    fn cand(id: i64, franchise: Option<i64>, members: i32, tags: &[&str]) -> Candidate {
        Candidate {
            id,
            score: Some(7.0),
            members,
            genre_ids: vec![],
            genre_names: vec![],
            tag_keys: tags.iter().map(|t| (*t).to_string()).collect(),
            tag_levels: vec![None; tags.len()],
            franchise,
            popularity: (f64::from(members) / 100_000.0).min(1.0),
        }
    }

    fn title(id: i64, franchise: i64, tags: &[&str]) -> TitleSignal {
        TitleSignal {
            title_id: id,
            signal: 0.5,
            affinity: Affinity::of(0.5),
            name: format!("t{id}"),
            status: Status::Completed,
            rating: Some(8),
            franchise: Some(franchise),
            features: tags.iter().map(|t| (*t).to_string()).collect(),
        }
    }

    /// Каталог: 20 франшиз «игрового» вкуса (A), 40 прочих (B); все с одинаковой популярностью. История — десять франшиз A.
    fn scenario() -> (Space, Vec<TitleSignal>, Vec<Candidate>) {
        let a = ["game_world", "tournament_battles", "isekai"];
        let b = ["school", "romance_main", "slice_of_life"];
        let mut df = HashMap::new();
        for f in a.iter().chain(&b) {
            df.insert((*f).to_string(), 30);
        }
        let space = Space::from_df(df, 60);
        let mut pool = Vec::new();
        for i in 0..20 {
            pool.push(cand(i, Some(1000 + i), 5000, &a[..2 + (i as usize % 2)]));
        }
        for i in 20..60 {
            pool.push(cand(i, Some(1000 + i), 5000, &b));
        }
        let history = (0..10).map(|i| title(i, 1000 + i, &a)).collect();
        (space, history, pool)
    }

    #[test]
    fn a_model_that_knows_the_taste_beats_random_and_popularity_on_held_out_franchises() {
        let (mut space, history, pool) = scenario();
        let e = evaluate(&mut space, &history, &pool);
        assert_eq!(e.folds, 10);
        assert_eq!(e.skipped, 0);
        let get = |k: &str| e.models.iter().find(|m| m.key == k).unwrap();
        assert!((get("random").percentile - 0.5).abs() < 1e-9);
        assert!(
            (get("popularity").percentile - 0.5).abs() < 0.01,
            "равная популярность — как случайно: {}",
            get("popularity").percentile
        );
        assert!(
            get("interest_k10").percentile > 0.85,
            "{}",
            get("interest_k10").percentile
        );
        assert!(get("full").percentile > 0.85);
        // среди кандидатов 11 франшиз A (убранная и десять других) и 40 B: убранная A почти всегда в первой десятке и всегда в первых пятидесяти
        assert!(
            get("interest_k10").hit10 >= 0.8,
            "{}",
            get("interest_k10").hit10
        );
        assert!((get("interest_k10").hit50 - 1.0).abs() < 1e-9);
        assert!(get("random").hit10 < 0.3 && get("interest_k10").hit10 > get("random").hit10 + 0.5);
    }

    #[test]
    fn every_variant_is_reported_in_order_and_the_halves_cover_all_folds() {
        let (mut space, history, pool) = scenario();
        let e = evaluate(&mut space, &history, &pool);
        let keys: Vec<&str> = e.models.iter().map(|m| m.key.as_str()).collect();
        let mut expected = vec!["random"];
        expected.extend(VARIANTS);
        assert_eq!(keys, expected);
        assert_eq!(e.tune_folds + e.report_folds, e.folds);
        assert!(
            e.tune_folds > 0 && e.report_folds > 0,
            "{} {}",
            e.tune_folds,
            e.report_folds
        );
        // средний перцентиль целого — взвешенное среднее перцентилей половин
        let m = e.models.iter().find(|m| m.key == "interest_k10").unwrap();
        let mix = (m.percentile_tune.unwrap() * e.tune_folds as f64
            + m.percentile_report.unwrap() * e.report_folds as f64)
            / e.folds as f64;
        assert!((mix - m.percentile).abs() < 1e-9, "{mix} {}", m.percentile);
    }

    #[test]
    fn each_held_out_franchise_gets_a_breakdown_with_lookalikes_neighbours_and_tags() {
        let (mut space, history, pool) = scenario();
        let e = evaluate(&mut space, &history, &pool);
        assert_eq!(e.franchises.len() as i64, e.folds);
        // самые неудачные первыми
        assert!(e.franchises.windows(2).all(|w| w[0].place >= w[1].place));
        let f = &e.franchises[0];
        assert_eq!(f.neighbors.len(), 3);
        assert!(
            f.neighbors.iter().all(|n| n.name.starts_with('t')),
            "{:?}",
            f.neighbors
        );
        let keys: Vec<&str> = f.tags.iter().map(|t| t.ru.as_str()).collect();
        assert!(keys.contains(&"Игровой мир"), "{keys:?}");
        // у десяти одинаково размеченных франшиз A есть двойники (остальные A с теми же тегами)
        assert!(e.median_lookalikes >= 4, "{}", e.median_lookalikes);
    }

    #[test]
    fn dropping_a_noisy_feature_class_changes_the_ranking_of_the_full_order() {
        // у «шумных» уровней у кандидатов случайные значения, у истории они противоположны; без уровней убранная франшиза находится лучше
        let (_, mut history, mut pool) = scenario();
        for (i, t) in history.iter_mut().enumerate() {
            t.features.push(format!("darkness#{}", (i % 2) * 3));
        }
        for (i, c) in pool.iter_mut().enumerate() {
            c.tag_keys.push("darkness".into());
            c.tag_levels.push(Some(((i * 7) % 4) as i16));
        }
        let mut df = HashMap::new();
        for f in [
            "game_world",
            "tournament_battles",
            "isekai",
            "school",
            "romance_main",
            "slice_of_life",
        ] {
            df.insert(f.to_string(), 30);
        }
        for l in 0..4 {
            df.insert(format!("darkness#{l}"), 15);
        }
        let mut space = Space::from_df(df, 60);
        let e = evaluate(&mut space, &history, &pool);
        let get = |k: &str| e.models.iter().find(|m| m.key == k).unwrap();
        assert!(
            get("full_no_levels").percentile >= get("full").percentile,
            "{} {}",
            get("full_no_levels").percentile,
            get("full").percentile
        );
        assert!(get("full_flags_only").percentile > 0.8);
    }

    #[test]
    fn the_split_into_halves_is_stable_and_uses_both_sides() {
        let tune = (0..200).filter(|k| is_tune(*k)).count();
        assert!((60..140).contains(&tune), "{tune}");
        assert_eq!(is_tune(12345), is_tune(12345));
    }

    #[test]
    fn mixing_in_popularity_lifts_a_popular_title_among_equally_similar_ones() {
        // история и все кандидаты одинаково размечены, различается только популярность (история — самые популярные): чистое сходство даёт ничью, примесь — порядок по популярности
        let tags = ["game_world", "tournament_battles"];
        let mut df = HashMap::new();
        for t in tags {
            df.insert(t.to_string(), 30);
        }
        let mut space = Space::from_df(df, 60);
        let pool: Vec<Candidate> = (0..30)
            .map(|i| cand(i, Some(1000 + i), 100 + 1000 * i as i32, &tags))
            .collect();
        let history: Vec<TitleSignal> = (20..30).map(|i| title(i, 1000 + i, &tags)).collect();
        let e = evaluate(&mut space, &history, &pool);
        let get = |k: &str| e.models.iter().find(|m| m.key == k).unwrap();
        assert!(
            get("interest_pop30").percentile > get("interest_k10").percentile + 0.02,
            "{} {}",
            get("interest_pop30").percentile,
            get("interest_k10").percentile
        );
    }

    #[test]
    fn too_few_franchises_give_no_verdict() {
        let (mut space, history, pool) = scenario();
        let e = evaluate(&mut space, &history[..5], &pool);
        assert_eq!(e.folds, 0);
        assert!(e.models.is_empty());
    }

    #[test]
    fn a_franchise_missing_from_the_catalog_is_skipped_not_counted() {
        let (mut space, mut history, pool) = scenario();
        history.push(title(99, 9999, &["game_world"]));
        let e = evaluate(&mut space, &history, &pool);
        assert_eq!((e.folds, e.skipped), (10, 1));
    }

    #[test]
    fn ties_take_the_average_place() {
        assert_eq!(place(&[1.0, 1.0, 1.0, 0.0], 0), 2.0);
        assert_eq!(place(&[3.0, 1.0, 2.0], 0), 1.0);
        assert_eq!(place(&[1.0, 3.0, 2.0], 0), 3.0);
    }
}
