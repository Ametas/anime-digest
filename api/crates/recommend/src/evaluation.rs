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
    co_watch::{CoWatch, key_of},
    order::{Candidate, NICHE_PENALTY, features_of, quality, rank, rank_with},
    pool::{self, Popularity},
    similar::{self, FeatureWeights, Item, Model, Params, Space},
    taste::{self, TitleSignal},
};
use anime_core::{error::ApiError, vocab};

/// Минимум франшиз истории, с которых оценка осмысленна.
const MIN_FOLDS: usize = 8;
/// Насколько близко интерес двух кандидатов к истории, чтобы считать их двойниками.
const LOOKALIKE_TOLERANCE: f64 = 0.005;
/// Пороги «попал в первые k».
const TOP: [usize; 3] = [10, 50, 100];
/// Веса популярности (перцентиль числа участников по каталогу) в вариантах с примесью.
const POP_MEDIUM: f64 = 0.30;
const POP_MORE: f64 = 0.45;
/// Варианты числа соседей рядом с боевым (оно задаётся `Params::default()`).
const FEW_NEIGHBORS: usize = 10;
const MANY_NEIGHBORS: usize = 20;

/// Варианты порядка в том порядке, в каком их считает [`evaluate`] и показывает страница (после `random`). `full` — боевой порядок подбора.
const VARIANTS: [&str; 22] = [
    "popularity",
    "quality",
    "interest_k10",
    "interest",
    "interest_pop30",
    "full",
    "full_k20",
    "full_pop45",
    "full_genres_x1",
    "full_genres_x15",
    "full_genres_x3",
    "full_levels_half",
    "full_no_levels",
    "full_no_families",
    "full_family_035",
    "full_k10",
    "full_k5",
    "full_pop15",
    "co_watch",
    "full_co30",
    "full_co60",
    "full_co100",
];

/// Веса «с этим смотрят» (доля от максимума среди кандидатов, 0…1) в вариантах `full_co*`, после опытов в [`VARIANTS`].
const CO_WEIGHTS: [f64; 3] = [0.30, 0.60, 1.00];
/// Число вариантов «с этим смотрят» в конце [`VARIANTS`]: только сигнал и три смеси с боевым порядком.
const CO_VARIANTS: usize = 1 + CO_WEIGHTS.len();

/// Опыт над боевым порядком: другие веса классов признаков, параметры интереса, вес популярности.
struct Experiment {
    classes: FeatureWeights,
    params: Params,
    pop: f64,
}

/// Боевые веса классов признаков: опыты меняют по одному классу.
const PRODUCTION: FeatureWeights = FeatureWeights {
    genres: 2.0,
    levels: 1.0,
    art: 1.0,
    family: 0.5,
};
const POP: f64 = crate::order::POPULARITY_WEIGHT;
const DEFAULT_PARAMS: Params = Params {
    neighbors: crate::similar::NEIGHBORS,
    power: 0.0,
    peak: 0.0,
};

const fn classes(genres: f64, levels: f64, family: f64) -> Experiment {
    Experiment {
        classes: FeatureWeights {
            genres,
            levels,
            family,
            ..PRODUCTION
        },
        params: DEFAULT_PARAMS,
        pop: POP,
    }
}

const fn neighbors(n: usize) -> Experiment {
    Experiment {
        classes: PRODUCTION,
        params: Params {
            neighbors: n,
            ..DEFAULT_PARAMS
        },
        pop: POP,
    }
}

const fn popularity(pop: f64) -> Experiment {
    Experiment {
        classes: PRODUCTION,
        params: DEFAULT_PARAMS,
        pop,
    }
}

/// Опыты, идущие в [`VARIANTS`] после основных (в том же порядке).
const EXPERIMENTS: [Experiment; 10] = [
    classes(1.0, 1.0, 0.5),
    classes(1.5, 1.0, 0.5),
    classes(3.0, 1.0, 0.5),
    classes(2.0, 0.5, 0.5),
    classes(2.0, 0.0, 0.5),
    classes(2.0, 1.0, 0.0),
    classes(2.0, 1.0, 0.35),
    neighbors(10),
    neighbors(5),
    popularity(0.15),
];

#[derive(Debug, Serialize, ToSchema)]
pub struct EvalModel {
    /// `random`, `popularity`, `quality` (оценка каталога), `interest_k10` (сходство с историей при 10 соседях), `interest` (то же при боевом числе соседей),
    /// `interest_pop30` (оно плюс перцентиль популярности с весом 0,30), `full` (боевой порядок: сходство, популярность 0,30, качество каталога, ниша, без кнопок
    /// и бонуса продолжений), `full_k20`, `full_pop45` (он же при 20 соседях и с весом популярности 0,45), `full_genres_x1`, `full_genres_x15`, `full_genres_x3`
    /// (жанры источников вдвое слабее, в 0,75 и в 1,5 раза сильнее боевого), `full_levels_half`, `full_no_levels` (уровни вполсилы и без них), `full_no_families`,
    /// `full_family_035` (семьи признаков выключены и с показателем 0,35 вместо 0,5), `full_k10`, `full_k5` (боевой порядок при 10 и 5 соседях), `full_pop15` (боевой порядок с весом популярности 0,15),
    /// `co_watch` (только «с этим смотрят» по спискам похожих Shikimori), `full_co30`, `full_co60`, `full_co100` (боевой порядок плюс «с этим смотрят» с весом 0,3, 0,6 и 1).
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
    /// Место только по сходству с историей, без примеси популярности и качества (`interest`): разделяет «словарь не различает» и «популярность тянет вниз».
    pub place_interest: i64,
    /// Место при боевом порядке плюс «с этим смотрят» с весом 0,6 (`full_co60`): какие франшизы сигнал подтянул, а какие опустил. Без списков равно `place`.
    pub place_co_watch: i64,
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
    /// Словарь тегов, по которому считалась оценка (`v2` или `v3`).
    pub vocab_version: String,
    /// Если задано, кандидаты и частоты признаков ограничены тайтлами, размеченными прогоном этой версии (сравнение словарей на одной выборке).
    pub only_tagged_in: Option<String>,
    /// «С этим смотрят»: у скольких тайтлов истории загружены списки похожих Shikimori и сколько тайтлов в истории всего. Без списков варианты `co_watch`
    /// и `full_co*` совпадают с популярностью и боевым порядком.
    pub co_watch_titles: i64,
    pub history_titles: i64,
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

/// Оценки кандидатов `set` по основным вариантам и штраф «ниши» боевой модели у каждого (его снимает «с этим смотрят»).
fn scores_of(
    set: &[usize],
    pool: &[Candidate],
    items: &[Item],
    models: &[(usize, Model)],
) -> (Vec<Vec<f64>>, Vec<f64>) {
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
        vec![Vec::with_capacity(set.len()); VARIANTS.len() - EXPERIMENTS.len() - CO_VARIANTS];
    let mut niche = Vec::with_capacity(set.len());
    for &i in set {
        let c = &pool[i];
        let a = base.assess(&items[i], None);
        niche.push(a.below_niche);
        let a_few = few.assess(&items[i], None);
        let a_many = many.assess(&items[i], None);
        let row = [
            f64::from(c.members),
            quality(c),
            a_few.interest,
            a.interest,
            a.interest + POP_MEDIUM * c.popularity,
            rank(&a, c),
            rank(&a_many, c),
            rank_with(&a, c, POP_MORE),
        ];
        for (col, v) in out.iter_mut().zip(row) {
            col.push(v);
        }
    }
    (out, niche)
}

/// Оценка модели на всех франшизах истории. `pool` — кандидаты каталога (головы франшиз).
pub fn evaluate(
    space: &mut Space,
    titles: &[TitleSignal],
    pool: &[Candidate],
    co: &CoWatch,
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
                                    ..Params::default()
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
            let (mut scores, niche) = scores_of(&set, pool, &items, &models);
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
            let co_rows = co_watch_scores(co, &rest, &set, pool, &pool_keys, &scores[FULL], &niche);
            scores.extend(co_rows);
            let places: Vec<f64> = scores.iter().map(|s| place(s, target)).collect();
            let base = &models
                .iter()
                .find(|(n, _)| *n == Params::default().neighbors)
                .expect("base model is built")
                .1;
            let detail = FranchiseReport {
                place_co_watch: places[FULL_CO_WATCH].round() as i64,
                ..franchise_report(
                    titles,
                    *held,
                    base,
                    &items[target_in_pool],
                    &pool[target_in_pool],
                    &scores[INTEREST],
                    target,
                    places[FULL],
                    places[INTEREST],
                    set.len(),
                )
            };
            folds.push(Fold {
                places,
                pool: set.len(),
                members: i64::from(pool[target_in_pool].members),
                tune: is_tune(*held),
                detail,
            });
        }
    }
    let mut out = report(&folds, skipped, pool.len());
    out.co_watch_titles = co.covered(titles) as i64;
    out.history_titles = titles.len() as i64;
    out
}

/// Варианты «с этим смотрят» для набора кандидатов `set`: только сигнал (при равенстве — популярнее выше) и смеси с боевым порядком `full`.
/// Сигнал нормирован на максимум среди кандидатов, чтобы вес смеси не зависел от длины истории. Смесь снимает штраф «ниши» (`niche`) пропорционально сигналу:
/// франшиза вне ваших тег-кластеров, которую смотрят вместе с вашими, — не ниша, а именно то, чего не видят теги; иначе штраф (до двух единиц) перебивает сигнал.
#[allow(clippy::too_many_arguments)]
fn co_watch_scores(
    co: &CoWatch,
    rest: &[TitleSignal],
    set: &[usize],
    pool: &[Candidate],
    pool_keys: &[i64],
    full: &[f64],
    niche: &[f64],
) -> Vec<Vec<f64>> {
    let raw = co.scores(rest);
    let signal: Vec<f64> = set
        .iter()
        .map(|&i| raw.get(&pool_keys[i]).copied().unwrap_or(0.0))
        .collect();
    let top = signal.iter().copied().fold(0.0, f64::max);
    let norm: Vec<f64> = signal
        .iter()
        .map(|v| if top > 0.0 { v / top } else { 0.0 })
        .collect();
    let mut out = vec![
        norm.iter()
            .zip(set)
            .map(|(v, &i)| v + 1e-3 * pool[i].popularity)
            .collect::<Vec<f64>>(),
    ];
    for w in CO_WEIGHTS {
        out.push(
            full.iter()
                .zip(&norm)
                .zip(niche)
                .map(|((f, v), n)| f + w * v + NICHE_PENALTY * n * v)
                .collect(),
        );
    }
    out
}

/// Индексы вариантов в [`VARIANTS`] (после `random`), нужные разбору.
const INTEREST: usize = 3;
const FULL: usize = 5;
/// Индекс `full_co60` в [`VARIANTS`]: варианты «с этим смотрят» идут в конце — только сигнал, затем смеси по [`CO_WEIGHTS`].
const FULL_CO_WATCH: usize = VARIANTS.len() - CO_VARIANTS + 2;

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
    place_interest: f64,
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
        place_interest: place_interest.round() as i64,
        place_co_watch: place.round() as i64,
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
        vocab_version: String::new(),
        only_tagged_in: None,
        co_watch_titles: 0,
        history_titles: 0,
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

/// Оценка для пользователя: профиль и каталог из БД, расчёт на отдельном потоке (секунды на реальном каталоге). `vocab` — словарь тегов; `only_tagged_in`
/// ограничивает каталог тайтлами, размеченными прогоном этой версии: так два словаря сравниваются на одной выборке.
pub async fn run(
    db: &PgPool,
    user_id: i64,
    vocab: &'static str,
    only_tagged_in: Option<&'static str>,
) -> Result<Evaluation, ApiError> {
    let profile = taste::load_in(db, user_id, vocab).await?;
    let mut space = similar::load_space_in(db, vocab, only_tagged_in).await?;
    let mut pool = pool::catalog_heads(db, vocab, only_tagged_in).await?;
    Popularity::load(db).await?.apply(&mut pool);
    let ids: Vec<i64> = profile.titles.iter().map(|t| t.title_id).collect();
    let co = CoWatch::load(db, &ids).await?;
    let mut out =
        tokio::task::spawn_blocking(move || evaluate(&mut space, &profile.titles, &pool, &co))
            .await
            .map_err(|e| ApiError::Internal(anyhow::anyhow!("evaluation task failed: {e}")))?;
    out.vocab_version = vocab.to_string();
    out.only_tagged_in = only_tagged_in.map(str::to_string);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::taste::Affinity;
    use anime_core::diary::Status;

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
        let e = evaluate(&mut space, &history, &pool, &CoWatch::default());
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
            get("interest").percentile > 0.85,
            "{}",
            get("interest").percentile
        );
        assert!(get("full").percentile > 0.85);
        // среди кандидатов 11 франшиз A (убранная и десять других) и 40 B: убранная A почти всегда в первой десятке и всегда в первых пятидесяти
        assert!(get("interest").hit10 >= 0.8, "{}", get("interest").hit10);
        assert!((get("interest").hit50 - 1.0).abs() < 1e-9);
        assert!(get("random").hit10 < 0.3 && get("interest").hit10 > get("random").hit10 + 0.5);
    }

    /// Франшиза вне вкуса по признакам (B среди 40 одинаковых B) находится по «с этим смотрят»: её называют списки похожих франшиз A из истории.
    #[test]
    fn co_watch_finds_a_franchise_that_tags_cannot_tell_apart() {
        let (mut space, mut history, pool) = scenario();
        history.push(title(
            30,
            1030,
            &["school", "romance_main", "slice_of_life"],
        ));
        let lists = (0..10).map(|i| (i, vec![(1030, 0)])).collect();
        let co = CoWatch::from_lists(lists);
        let e = evaluate(&mut space, &history, &pool, &co);
        let get = |k: &str| e.models.iter().find(|m| m.key == k).unwrap();
        assert_eq!((e.co_watch_titles, e.history_titles), (10, 11));
        assert!(
            get("full_co100").hit10 > get("full").hit10,
            "{} {}",
            get("full_co100").hit10,
            get("full").hit10
        );
        // разбор показывает место со смесью 0,6: франшизу B сигнал подтянул
        assert_eq!(VARIANTS[FULL_CO_WATCH], "full_co60");
        assert!(e.franchises.iter().any(|f| f.place_co_watch < f.place));
        // без списков смеси совпадают с боевым порядком
        let plain = evaluate(&mut space, &history, &pool, &CoWatch::default());
        let p = |k: &str| plain.models.iter().find(|m| m.key == k).unwrap().percentile;
        assert!((p("full_co60") - p("full")).abs() < 1e-12);
        assert!(plain.franchises.iter().all(|f| f.place_co_watch == f.place));
    }

    #[test]
    fn every_variant_is_reported_in_order_and_the_halves_cover_all_folds() {
        let (mut space, history, pool) = scenario();
        let e = evaluate(&mut space, &history, &pool, &CoWatch::default());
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
        let m = e.models.iter().find(|m| m.key == "interest").unwrap();
        let mix = (m.percentile_tune.unwrap() * e.tune_folds as f64
            + m.percentile_report.unwrap() * e.report_folds as f64)
            / e.folds as f64;
        assert!((mix - m.percentile).abs() < 1e-9, "{mix} {}", m.percentile);
    }

    #[test]
    fn each_held_out_franchise_gets_a_breakdown_with_lookalikes_neighbours_and_tags() {
        let (mut space, history, pool) = scenario();
        let e = evaluate(&mut space, &history, &pool, &CoWatch::default());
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
        let e = evaluate(&mut space, &history, &pool, &CoWatch::default());
        let get = |k: &str| e.models.iter().find(|m| m.key == k).unwrap();
        assert!(
            get("full_no_levels").percentile >= get("full").percentile,
            "{} {}",
            get("full_no_levels").percentile,
            get("full").percentile
        );
        assert!(get("full_levels_half").percentile > 0.8);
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
        let e = evaluate(&mut space, &history, &pool, &CoWatch::default());
        let get = |k: &str| e.models.iter().find(|m| m.key == k).unwrap();
        assert!(
            get("interest_pop30").percentile > get("interest").percentile + 0.02,
            "{} {}",
            get("interest_pop30").percentile,
            get("interest").percentile
        );
    }

    #[test]
    fn too_few_franchises_give_no_verdict() {
        let (mut space, history, pool) = scenario();
        let e = evaluate(&mut space, &history[..5], &pool, &CoWatch::default());
        assert_eq!(e.folds, 0);
        assert!(e.models.is_empty());
    }

    #[test]
    fn a_franchise_missing_from_the_catalog_is_skipped_not_counted() {
        let (mut space, mut history, pool) = scenario();
        history.push(title(99, 9999, &["game_world"]));
        let e = evaluate(&mut space, &history, &pool, &CoWatch::default());
        assert_eq!((e.folds, e.skipped), (10, 1));
    }

    #[test]
    fn ties_take_the_average_place() {
        assert_eq!(place(&[1.0, 1.0, 1.0, 0.0], 0), 2.0);
        assert_eq!(place(&[3.0, 1.0, 2.0], 0), 1.0);
        assert_eq!(place(&[1.0, 3.0, 2.0], 0), 3.0);
    }
}
