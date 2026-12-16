//! Расчёт одной франшизы офлайн-оценки («без одной франшизы»): модели по остальной истории, оценки кандидатов всеми вариантами, место убранной.

use std::collections::HashSet;

use super::{
    CO_VARIANTS, CO_WEIGHTS, CoWatch, EXPERIMENTS, FEW_NEIGHBORS, FULL, FULL_CO_WATCH, Fold,
    FranchiseReport, INTEREST, MANY_NEIGHBORS, POP_MEDIUM, POP_MORE, VARIANTS, franchise_report,
    is_tune, key_of, place,
};
use crate::{
    order::{Candidate, NICHE_PENALTY, quality, rank, rank_with},
    similar::{FeatureWeights, Item, Model, Params, Space},
    taste::TitleSignal,
};

/// Общие для всех франшиз данные одного расчёта: история, кандидаты и их векторы (основные и по опытам с другими весами классов).
#[derive(Clone, Copy)]
pub(super) struct Context<'a> {
    pub titles: &'a [TitleSignal],
    pub pool: &'a [Candidate],
    pub co: &'a CoWatch,
    pub items: &'a [Item],
    pub class_items: &'a [Vec<Item>],
    pub pool_keys: &'a [i64],
}

/// Все франшизы `held` по порядку; `None` — франшиза пропущена (см. [`fold`]). Франшизы независимы, поэтому считаются в `threads` потоках, каждый на своей
/// копии пространства признаков. Признаки истории регистрируются заранее во всех весах классов: тогда копии не добавляют новых номеров признаков,
/// и результат совпадает с последовательным расчётом до бита.
pub(super) fn run_all(
    space: &mut Space,
    ctx: &Context<'_>,
    held: &[i64],
    threads: usize,
) -> Vec<Option<Fold>> {
    register(space, ctx.titles);
    let threads = threads.clamp(1, held.len().max(1));
    if threads == 1 {
        return held.iter().map(|h| fold(space, ctx, *h)).collect();
    }
    let mut done: Vec<(usize, Option<Fold>)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|t| {
                let mut own = space.clone();
                s.spawn(move || {
                    (t..held.len())
                        .step_by(threads)
                        .map(|i| (i, fold(&mut own, ctx, held[i])))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("evaluation thread panicked"))
            .collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, f)| f).collect()
}

/// Регистрирует признаки истории в пространстве при боевых весах классов и весах всех опытов (номер признака даётся при первой встрече).
fn register(space: &mut Space, titles: &[TitleSignal]) {
    for classes in
        std::iter::once(FeatureWeights::default()).chain(EXPERIMENTS.iter().map(|e| e.classes))
    {
        space.set_classes(classes);
        for t in titles {
            space.encode(t.features.iter().map(|f| (f.clone(), 1.0)));
        }
    }
    space.set_classes(FeatureWeights::default());
}

/// Одна франшиза истории `held`: убираем её, строим модели по остальной истории и ранжируем кандидатов всеми вариантами.
/// `None` — франшизы нет среди кандидатов (не голова каталога или осталась в истории другой записью).
pub(super) fn fold(space: &mut Space, ctx: &Context<'_>, held: i64) -> Option<Fold> {
    let Context {
        titles,
        pool,
        co,
        items,
        class_items,
        pool_keys,
    } = *ctx;
    let target_in_pool = pool_keys.iter().position(|k| *k == held)?;
    let rest: Vec<TitleSignal> = titles
        .iter()
        .filter(|t| key_of(t.franchise, t.title_id) != held)
        .cloned()
        .collect();
    let remaining: HashSet<i64> = rest
        .iter()
        .map(|t| key_of(t.franchise, t.title_id))
        .collect();
    let models: Vec<(usize, Model)> = [FEW_NEIGHBORS, Params::default().neighbors, MANY_NEIGHBORS]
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
    let target = set.iter().position(|i| *i == target_in_pool)?;
    let (mut scores, niche) = scores_of(&set, pool, items, &models);
    for (e, masked) in EXPERIMENTS.iter().zip(class_items) {
        space.set_classes(e.classes);
        let model = Model::build_with(space, &rest, e.params);
        scores.push(
            set.iter()
                .map(|&i| rank_with(&model.assess(&masked[i], None), &pool[i], e.pop))
                .collect(),
        );
    }
    space.set_classes(FeatureWeights::default());
    let co_rows = co_watch_scores(co, &rest, &set, pool, pool_keys, &scores[FULL], &niche);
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
            held,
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
    Some(Fold {
        places,
        pool: set.len(),
        members: i64::from(pool[target_in_pool].members),
        tune: is_tune(held),
        detail,
    })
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
