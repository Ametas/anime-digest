//! Офлайн-оценка на придуманных дневниках.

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

/// Параллельный расчёт совпадает с последовательным до бита: те же места, перцентили и разбор, в том же порядке.
#[test]
fn parallel_evaluation_matches_the_sequential_one() {
    let (mut space, mut history, pool) = scenario();
    history.push(title(
        30,
        1030,
        &["school", "romance_main", "slice_of_life"],
    ));
    let lists = (0..10).map(|i| (i, vec![(1030, 0)])).collect();
    let co = CoWatch::from_lists(lists);
    let mut copy = space.clone();
    let one = evaluate_in(&mut space, &history, &pool, &co, 1);
    let many = evaluate_in(&mut copy, &history, &pool, &co, 4);
    assert_eq!(
        serde_json::to_string(&one).unwrap(),
        serde_json::to_string(&many).unwrap()
    );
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
