//! Офлайн-оценка подбора на дневнике владельца: «без одной франшизы». Каждую франшизу истории по очереди убираем, пересчитываем модель по остальным и ранжируем весь каталог
//! (головы франшиз, кроме оставшихся в истории): на каком месте оказалась убранная. Так видно, находит ли подбор то, что человек сам выбрал бы, и лучше ли он простых
//! правил (случайно, по популярности, по оценке каталога). Единица разбиения — франшиза целиком: сезоны одной франшизы подсказывали бы друг друга.
//! Чистая функция [`evaluate`] без БД; [`run`] собирает данные и считает на отдельном потоке.

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    order::{Candidate, features_of, quality, rank},
    pool,
    similar::{self, Item, Model, Space},
    taste::{self, TitleSignal},
};
use crate::error::ApiError;

/// Минимум франшиз истории, с которых оценка осмысленна.
const MIN_FOLDS: usize = 8;
/// Пороги «попал в первые k».
const TOP: [usize; 3] = [10, 50, 100];

#[derive(Debug, Serialize, ToSchema)]
pub struct EvalModel {
    /// `random`, `popularity`, `quality` (оценка каталога), `interest` (сходство с историей), `full` (итоговый порядок подбора без кнопок и бонуса продолжений).
    pub key: String,
    /// Средний перцентиль убранной франшизы среди кандидатов, 0…1 (0,5 — как случайно, 1 — всегда первая).
    pub percentile: f64,
    /// Медианное место убранной франшизы (1 — лучшее).
    pub median_rank: f64,
    /// Доля убранных франшиз, оказавшихся в первых 10, 50 и 100.
    pub hit10: f64,
    pub hit50: f64,
    pub hit100: f64,
    /// Доля попаданий в первые 50 отдельно для редких, средних и популярных убранных франшиз (по числу участников); `null` — франшиз мало.
    pub hit50_by_popularity: Vec<Option<f64>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Evaluation {
    /// Сколько франшиз истории оценено.
    pub folds: i64,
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

/// Место цели среди оценок кандидатов (1 — лучшее; при равных оценках — среднее место).
fn place(scores: &[f64], target: usize) -> f64 {
    let t = scores[target];
    let greater = scores.iter().filter(|s| **s > t).count();
    let equal_others = scores.iter().filter(|s| **s == t).count() - 1;
    1.0 + greater as f64 + equal_others as f64 / 2.0
}

struct Fold {
    /// Место и размер набора кандидатов по каждой из моделей (`MODELS` по порядку).
    places: [f64; 4],
    pool: usize,
    members: i64,
}

const MODELS: [&str; 4] = ["popularity", "quality", "interest", "full"];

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
    let pool_keys: Vec<i64> = pool.iter().map(|c| key_of(c.franchise, c.id)).collect();
    let mut by_key: Vec<(i64, Vec<&TitleSignal>)> = Vec::new();
    let mut at: HashMap<i64, usize> = HashMap::new();
    for t in titles {
        let k = key_of(t.franchise, t.title_id);
        let i = *at.entry(k).or_insert_with(|| {
            by_key.push((k, Vec::new()));
            by_key.len() - 1
        });
        by_key[i].1.push(t);
    }
    let mut folds: Vec<Fold> = Vec::new();
    let mut skipped = 0;
    if by_key.len() >= MIN_FOLDS {
        for (held, _) in &by_key {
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
            let model = Model::build(space, &rest);
            let set: Vec<usize> = (0..pool.len())
                .filter(|i| !remaining.contains(&pool_keys[*i]))
                .collect();
            let Some(target) = set.iter().position(|i| *i == target_in_pool) else {
                skipped += 1;
                continue;
            };
            let mut popularity = Vec::with_capacity(set.len());
            let mut quality_scores = Vec::with_capacity(set.len());
            let mut interest = Vec::with_capacity(set.len());
            let mut full = Vec::with_capacity(set.len());
            for &i in &set {
                let a = model.assess(&items[i], None);
                popularity.push(f64::from(pool[i].members));
                quality_scores.push(quality(&pool[i]));
                interest.push(a.interest);
                full.push(rank(&a, &pool[i]));
            }
            folds.push(Fold {
                places: [
                    place(&popularity, target),
                    place(&quality_scores, target),
                    place(&interest, target),
                    place(&full, target),
                ],
                pool: set.len(),
                members: i64::from(pool[target_in_pool].members),
            });
        }
    }
    report(&folds, skipped, pool.len())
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

fn model_report(
    key: &str,
    folds: &[Fold],
    places: impl Fn(&Fold) -> f64,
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
    EvalModel {
        key: key.to_string(),
        percentile: folds
            .iter()
            .map(|f| percentile(places(f), f.pool))
            .sum::<f64>()
            / n,
        median_rank: median(folds.iter().map(&places).collect()),
        hit10: hit(TOP[0]),
        hit50: hit(TOP[1]),
        hit100: hit(TOP[2]),
        hit50_by_popularity: vec![
            tercile(i64::MIN, bounds[0]),
            tercile(bounds[0], bounds[1]),
            tercile(bounds[1], i64::MAX),
        ],
    }
}

fn report(folds: &[Fold], skipped: usize, candidates: usize) -> Evaluation {
    if folds.is_empty() {
        return Evaluation {
            folds: 0,
            skipped: skipped as i64,
            candidates: candidates as i64,
            popularity_bounds: Vec::new(),
            models: Vec::new(),
        };
    }
    let mut members: Vec<i64> = folds.iter().map(|f| f.members).collect();
    members.sort_unstable();
    let bounds = vec![members[members.len() / 3], members[members.len() * 2 / 3]];
    let n = folds.len() as f64;
    // случайный порядок: место убранной франшизы равновероятно любое, поэтому доли считаются без перебора
    let random_hit = |k: usize| {
        folds
            .iter()
            .map(|f| (k as f64 / f.pool as f64).min(1.0))
            .sum::<f64>()
            / n
    };
    let mut models = vec![EvalModel {
        key: "random".into(),
        percentile: 0.5,
        median_rank: median(folds.iter().map(|f| (f.pool as f64 + 1.0) / 2.0).collect()),
        hit10: random_hit(TOP[0]),
        hit50: random_hit(TOP[1]),
        hit100: random_hit(TOP[2]),
        hit50_by_popularity: vec![None, None, None],
    }];
    for (i, key) in MODELS.iter().enumerate() {
        models.push(model_report(key, folds, |f| f.places[i], &bounds));
    }
    Evaluation {
        folds: folds.len() as i64,
        skipped: skipped as i64,
        candidates: candidates as i64,
        popularity_bounds: bounds,
        models,
    }
}

/// Оценка для пользователя: профиль и каталог из БД, расчёт на отдельном потоке (несколько секунд на реальном каталоге).
pub async fn run(db: &PgPool, user_id: i64) -> Result<Evaluation, ApiError> {
    let profile = taste::load(db, user_id).await?;
    let mut space = similar::load_space(db).await?;
    let pool = pool::catalog_heads(db).await?;
    tokio::task::spawn_blocking(move || evaluate(&mut space, &profile.titles, &pool))
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("evaluation task failed: {e}")))
}

#[cfg(test)]
mod tests {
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
