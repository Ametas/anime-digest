//! Модель вкуса на небольших придуманных историях.

use super::*;
use crate::taste::Affinity;

fn space() -> Space {
    // каталог из 10 000: «взрослые герои» у половины, «игровой мир» и «турниры» редкие, «романтика» средняя
    Space::from_df(
        HashMap::from([
            ("adult_cast".to_string(), 5000),
            ("game_world".to_string(), 150),
            ("tournament_battles".to_string(), 900),
            ("romance_main".to_string(), 1400),
            ("sports".to_string(), 500),
            ("isekai".to_string(), 600),
        ]),
        10_000,
    )
}

#[allow(clippy::too_many_arguments)]
fn title(
    id: i64,
    franchise: i64,
    name: &str,
    status: Status,
    rating: Option<i16>,
    signal: f64,
    features: &[&str],
) -> TitleSignal {
    TitleSignal {
        title_id: id,
        signal,
        affinity: Affinity::of(signal),
        name: name.into(),
        status,
        rating,
        franchise: Some(franchise),
        features: features.iter().map(|f| (*f).to_string()).collect(),
    }
}

fn history() -> Vec<TitleSignal> {
    let mut t = Vec::new();
    // десять франшиз «игровой мир и турниры» разной удовлетворённости и три романтические
    for i in 0..10 {
        let rpg: &[&str] = if i % 2 == 0 {
            &["game_world", "tournament_battles", "adult_cast"]
        } else {
            &["tournament_battles", "isekai", "adult_cast"]
        };
        t.push(title(
            i,
            100 + i,
            &format!("RPG {i}"),
            Status::Completed,
            Some(8),
            0.4,
            rpg,
        ));
    }
    for i in 0..3 {
        t.push(title(
            50 + i,
            200 + i,
            &format!("Love {i}"),
            Status::Completed,
            Some(8),
            0.4,
            &["romance_main", "adult_cast"],
        ));
    }
    t
}

#[test]
fn duplicated_genres_collapse_into_the_tag_they_repeat() {
    assert_eq!(genre_feature(35, "Исэкай"), "isekai");
    assert_eq!(genre_feature(224, "Исекай"), "isekai");
    assert_eq!(genre_feature(182, "Видеоигры"), "game_world");
    assert_eq!(genre_feature(3, "Фэнтези"), "g3");
}

#[test]
fn interest_follows_the_niche_and_the_bar_comes_from_the_history_itself() {
    let mut s = space();
    let m = Model::build(&mut s, &history());
    let rpg = s.candidate([
        "game_world".to_string(),
        "tournament_battles".to_string(),
        "adult_cast".to_string(),
    ]);
    let romance_sports = s.candidate(["sports".to_string(), "adult_cast".to_string()]);
    let a = m.assess(&rpg, None);
    let b = m.assess(&romance_sports, None);
    assert!(
        a.interest > b.interest + 0.2,
        "{} {}",
        a.interest,
        b.interest
    );
    assert_eq!(a.below_niche, 0.0);
    assert!(b.below_niche > 0.0, "чужая ниша ниже порога");
    assert!(
        !a.similar_to.is_empty() && a.similar_to.iter().all(|n| n.starts_with("RPG")),
        "{:?}",
        a.similar_to
    );
}

#[test]
fn many_seasons_of_one_franchise_do_not_count_as_many_tastes() {
    let love = |id: i64, franchise: i64| {
        title(
            id,
            franchise,
            &format!("Love {id}"),
            Status::Completed,
            Some(9),
            0.8,
            &["romance_main", "adult_cast"],
        )
    };
    let probe_interest = |extra: Vec<TitleSignal>| {
        let mut s = space();
        let mut h = history();
        h.extend(extra);
        let m = Model::build(&mut s, &h);
        let probe = s.candidate(["romance_main".to_string(), "adult_cast".to_string()]);
        (m.assess(&probe, None).interest, m.franchises())
    };
    let (one, f_one) = probe_interest(vec![love(1000, 300)]);
    // двадцать сезонов той же франшизы
    let (long, f_long) = probe_interest((0..20).map(|i| love(1000 + i, 300)).collect());
    // двадцать разных франшиз
    let (spread, _) = probe_interest((0..20).map(|i| love(1000 + i, 300 + i)).collect());
    assert_eq!(f_one, f_long, "сезоны одной франшизы — одна франшиза");
    assert!(long - one < 0.05, "{one} → {long}");
    assert!(
        spread > long + 0.05,
        "двадцать разных франшиз — вкус, а двадцать сезонов — нет: {long} vs {spread}"
    );
}

#[test]
fn ratings_are_ignored_while_they_do_not_predict_new_franchises() {
    // оценки франшиз никак не связаны с признаками: модель удовлетворённости отключается (проверка на новых франшизах ≈ 0)
    let mut s = space();
    let mut h = history();
    for (i, t) in h.iter_mut().enumerate() {
        let y = if (i * 7) % 3 == 0 { 0.9 } else { -0.7 };
        t.signal = y;
        t.rating = Some(if y > 0.0 { 10 } else { 4 });
    }
    let m = Model::build(&mut s, &h);
    let probe = s.candidate(["game_world".to_string(), "adult_cast".to_string()]);
    assert_eq!(
        m.assess(&probe, None).satisfaction,
        0.0,
        "validation {:?}",
        m.validation()
    );
}

#[test]
fn ratings_start_to_matter_when_they_predict_new_franchises() {
    // игровой мир любим, романтика нет — и так по всем франшизам: проверка проходит, доверие появляется
    let mut s = space();
    let mut h = Vec::new();
    for i in 0..8 {
        h.push(title(
            i,
            100 + i,
            &format!("RPG {i}"),
            Status::Completed,
            Some(9),
            0.8,
            &["game_world", "tournament_battles"],
        ));
        h.push(title(
            40 + i,
            200 + i,
            &format!("Love {i}"),
            Status::Completed,
            Some(4),
            -0.8,
            &["romance_main", "sports"],
        ));
    }
    let m = Model::build(&mut s, &h);
    assert!(m.validation().unwrap() > 0.5, "{:?}", m.validation());
    let good = m.assess(
        &s.candidate(["game_world".to_string(), "tournament_battles".to_string()]),
        None,
    );
    let bad = m.assess(
        &s.candidate(["romance_main".to_string(), "sports".to_string()]),
        None,
    );
    assert!(
        good.satisfaction > 0.0 && bad.satisfaction < 0.0,
        "{} {}",
        good.satisfaction,
        bad.satisfaction
    );
}

#[test]
fn a_common_feature_is_not_typical_but_a_rare_one_often_seen_is() {
    let mut s = space();
    let m = Model::build(&mut s, &history());
    assert!(
        !m.is_typical("adult_cast"),
        "есть у половины каталога и у всей истории — не характерно"
    );
    assert!(m.is_typical("game_world") && m.is_typical("tournament_battles"));
    let top: Vec<&str> = m
        .top_typical(3)
        .iter()
        .map(|t| t.feature.as_str())
        .collect();
    assert!(
        top.contains(&"game_world")
            && top.contains(&"tournament_battles")
            && !top.contains(&"adult_cast"),
        "{top:?}"
    );
}

fn level_space() -> Space {
    let mut df = HashMap::new();
    for l in 0..=3 {
        df.insert(format!("darkness#{l}"), 2500);
    }
    for f in [
        "isekai",
        "game_world",
        "sports",
        "mecha",
        "school",
        "romance_main",
    ] {
        df.insert(f.to_string(), 500);
    }
    Space::from_df(df, 10_000)
}

#[test]
fn adjacent_levels_are_closer_than_distant_ones() {
    let mut s = level_space();
    let l = |s: &mut Space, n: i16| s.candidate([format!("darkness#{n}")]);
    let (l0, l2, l3) = (l(&mut s, 0), l(&mut s, 2), l(&mut s, 3));
    let near = Space::similarity(&l2, &l3);
    let far = Space::similarity(&l0, &l3);
    assert!(near > 0.5, "соседние уровни близки: {near}");
    assert_eq!(far, 0.0, "крайние уровни не пересекаются: {far}");
    assert!(Space::similarity(&l2, &l2) > 0.999);
}

#[test]
fn a_level_bucket_does_not_count_twice_next_to_its_ordinal_feature() {
    let mut s = level_space();
    let with_bucket = s.candidate(["darkness:high".to_string(), "darkness#3".to_string()]);
    let ordinal_only = s.candidate(["darkness#3".to_string()]);
    assert!((Space::similarity(&with_bucket, &ordinal_only) - 1.0).abs() < 1e-9);
}

#[test]
fn related_features_of_one_family_count_as_one() {
    let mut s = level_space();
    let shared_family = (
        s.candidate([
            "isekai".to_string(),
            "game_world".to_string(),
            "school".to_string(),
        ]),
        s.candidate([
            "isekai".to_string(),
            "game_world".to_string(),
            "mecha".to_string(),
        ]),
    );
    let shared_unrelated = (
        s.candidate([
            "sports".to_string(),
            "school".to_string(),
            "mecha".to_string(),
        ]),
        s.candidate([
            "sports".to_string(),
            "school".to_string(),
            "romance_main".to_string(),
        ]),
    );
    let a = Space::similarity(&shared_family.0, &shared_family.1);
    let b = Space::similarity(&shared_unrelated.0, &shared_unrelated.1);
    assert!(
        a < b - 0.1,
        "два общих признака одной семьи весят меньше двух независимых: {a} vs {b}"
    );
}

#[test]
fn a_similarity_power_leans_on_the_closest_franchises() {
    let mut s = space();
    let h = history();
    let flat = Model::build_with(
        &mut s,
        &h,
        Params {
            neighbors: 100,
            power: 0.0,
            ..Params::default()
        },
    );
    let sharp = Model::build_with(
        &mut s,
        &h,
        Params {
            neighbors: 100,
            power: 4.0,
            ..Params::default()
        },
    );
    // кандидат совпадает с RPG-франшизами и далёк от романтических: при степени интерес ближе к сходству с ближайшими, а не к среднему по всей истории
    let probe = s.candidate([
        "game_world".to_string(),
        "tournament_battles".to_string(),
        "adult_cast".to_string(),
    ]);
    let a = flat.assess(&probe, None).interest;
    let b = sharp.assess(&probe, None).interest;
    assert!(b > a + 0.05, "{a} → {b}");
    // у далёкого от всех кандидата степень интерес не поднимает
    let far = s.candidate(["sports".to_string()]);
    assert!(sharp.assess(&far, None).interest <= flat.assess(&far, None).interest + 1e-9);
}

#[test]
fn a_peak_lifts_a_title_close_to_a_small_group_of_franchises() {
    let mut s = space();
    let h = history();
    let flat = Model::build_with(
        &mut s,
        &h,
        Params {
            neighbors: 100,
            ..Params::default()
        },
    );
    let peaked = Model::build_with(
        &mut s,
        &h,
        Params {
            neighbors: 100,
            peak: 0.5,
            ..Params::default()
        },
    );
    // кандидат совпадает с романтическими франшизами (их трое из тринадцати) и далёк от остальных
    let probe = s.candidate(["romance_main".to_string(), "adult_cast".to_string()]);
    let (a, b) = (
        flat.assess(&probe, None).interest,
        peaked.assess(&probe, None).interest,
    );
    assert!(b > a + 0.05, "{a} → {b}");
    // при нулевой доле пика формула прежняя
    let zero = Model::build_with(
        &mut s,
        &h,
        Params {
            neighbors: 100,
            peak: 0.0,
            ..Params::default()
        },
    );
    assert!((zero.assess(&probe, None).interest - a).abs() < 1e-12);
}

#[test]
fn v3_families_share_one_contribution_and_the_exponent_can_switch_them_off() {
    let df = HashMap::from([
        ("level_system".to_string(), 100),
        ("loot_equipment".to_string(), 100),
        ("boss_battles".to_string(), 100),
    ]);
    let feats = || ["level_system", "loot_equipment", "boss_battles"].map(String::from);
    let on = Space::from_df(df.clone(), 10_000)
        .with_vocab("v3")
        .candidate(feats());
    let mut off_space = Space::from_df(df.clone(), 10_000).with_vocab("v3");
    off_space.set_classes(FeatureWeights {
        family: 0.0,
        ..FeatureWeights::default()
    });
    let off = off_space.candidate(feats());
    // три признака одной семьи весят как один; без семей — каждый сам по себе
    assert!((off.norm / on.norm - 3f64.sqrt()).abs() < 1e-9);
    // действующий словарь семей v3 не знает, поэтому ничего не склеивает
    let v2 = Space::from_df(df, 10_000).candidate(feats());
    assert!((v2.norm - off.norm).abs() < 1e-9);
}
