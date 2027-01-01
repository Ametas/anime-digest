//! Сводка оценки: медианы, доли попаданий и отчёт по франшизам.

use super::*;

/// Разбор убранной франшизы `held`: её теги, ближайшие франшизы остальной истории и число «двойников» среди кандидатов.
#[allow(clippy::too_many_arguments)]
pub(super) fn franchise_report(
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

pub(super) fn percentile(place: f64, pool: usize) -> f64 {
    if pool < 2 {
        0.5
    } else {
        1.0 - (place - 1.0) / (pool as f64 - 1.0)
    }
}

pub(super) fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n if n % 2 == 1 => v[n / 2],
        n => (v[n / 2 - 1] + v[n / 2]) / 2.0,
    }
}

/// Среднее перцентилей и доля первых 50 по подмножеству франшиз; `None`, если подмножество пусто.
pub(super) fn half_stats(
    folds: &[&Fold],
    places: &dyn Fn(&Fold) -> f64,
) -> (Option<f64>, Option<f64>) {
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

pub(super) fn model_report(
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

pub(super) fn report(folds: &[Fold], skipped: usize, candidates: usize) -> Evaluation {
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
