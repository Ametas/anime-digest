//! Офлайн-оценка подбора на дневнике владельца: «без одной франшизы». Каждую франшизу истории по очереди убираем, пересчитываем модель по остальным и ранжируем весь каталог
//! (головы франшиз, кроме оставшихся в истории): на каком месте оказалась убранная. Так видно, находит ли подбор то, что человек сам выбрал бы, и лучше ли он простых
//! правил (случайно, по популярности, по оценке каталога). Единица разбиения — франшиза целиком: сезоны одной франшизы подсказывали бы друг друга.
//! Рядом варианты модели (число соседей, примесь популярности): франшизы делятся на половину для подбора варианта и половину для отчёта, чтобы выбранный вариант
//! проверялся не на тех же точках, на которых выбирался. Чистая функция [`evaluate`] без БД; [`run`] собирает данные и считает на отдельном потоке.

use std::collections::HashSet;

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

mod folds;
#[cfg(test)]
mod manga;

use super::{
    co_watch::{CoWatch, key_of},
    order::{Candidate, features_of},
    pool::{self, Popularity},
    similar::{self, FeatureWeights, Item, Model, Params, Space},
    taste::{self, TitleSignal},
};
use anime_core::{error::ApiError, vocab};
use anime_providers::MediaType;

mod report;
use report::*;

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

/// Оценка модели на всех франшизах истории. `pool` — кандидаты каталога (головы франшиз).
pub fn evaluate(
    space: &mut Space,
    titles: &[TitleSignal],
    pool: &[Candidate],
    co: &CoWatch,
) -> Evaluation {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    evaluate_in(space, titles, pool, co, threads)
}

/// То же в заданном числе потоков (тесты сверяют параллельный расчёт с последовательным).
fn evaluate_in(
    space: &mut Space,
    titles: &[TitleSignal],
    pool: &[Candidate],
    co: &CoWatch,
    threads: usize,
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
    let ctx = folds::Context {
        titles,
        pool,
        co,
        items: &items,
        class_items: &class_items,
        pool_keys: &pool_keys,
    };
    let mut folds: Vec<Fold> = Vec::new();
    let mut skipped = 0;
    if by_key.len() >= MIN_FOLDS {
        for f in folds::run_all(space, &ctx, &by_key, threads) {
            match f {
                Some(f) => folds.push(f),
                None => skipped += 1,
            }
        }
    }
    let mut out = report(&folds, skipped, pool.len());
    out.co_watch_titles = co.covered(titles) as i64;
    out.history_titles = titles.len() as i64;
    out
}

/// Потоков офлайн-оценки не больше этого (франшиз в истории десятки, больше потоков не ускоряют).
const MAX_THREADS: usize = 8;

/// Индексы вариантов в [`VARIANTS`] (после `random`), нужные разбору.
const INTEREST: usize = 3;
const FULL: usize = 5;
/// Индекс `full_co60` в [`VARIANTS`]: варианты «с этим смотрят» идут в конце — только сигнал, затем смеси по [`CO_WEIGHTS`].
const FULL_CO_WATCH: usize = VARIANTS.len() - CO_VARIANTS + 2;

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
    Popularity::load(db, MediaType::Anime)
        .await?
        .apply(&mut pool);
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
mod tests;
