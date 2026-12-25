//! Модель вкуса из двух раздельных частей (так устроены рекомендательные системы, где история короткая и однородная):
//!
//! * **Интерес** — насколько тайтл похож на то, что пользователь вообще выбирает смотреть. Считается по сходству с франшизами дневника и НЕ использует оценки:
//!   брошенный тайтл тоже говорит, что тематика привлекла. Единица наблюдения — франшиза, десять сезонов одной истории не равны десяти независимым вкусам.
//! * **Удовлетворённость** — что нравится внутри интереса. Считается по оценкам похожих франшиз и включается только после проверки: оценки каждой франшизы
//!   предсказываются по остальным (без неё самой), и если это не лучше случайного, влияние выключается. На однородной истории, где сезоны одной франшизы
//!   оцениваются от 5 до 10 при одинаковых признаках, оценки по признакам не предсказать, и модель честно отказывается.
//!
//! Сходство — косинус признаков (жанры и теги каталога) с весом редкости признака в каталоге, ограниченным сверху: общий признак почти ничего не значит,
//! редкий сближает сильно, но слишком редкий не должен перевешивать всё (ошибка разметки). Одинаковые понятия в жанрах и тегах сведены к одному признаку.

use std::collections::{HashMap, HashSet};

use sqlx::PgPool;

use super::taste::TitleSignal;
use anime_core::{
    diary::Status,
    error::ApiError,
    stats::pearson,
    vocab::{self, VOCAB_VERSION, feature_key},
};
use anime_providers::MediaType;

/// Насколько слабее соседний уровень (0–3) в векторе порядкового признака: уровни 2 и 3 близки, 0 и 3 нет.
const LEVEL_SPREAD: f64 = 0.5;
/// Сколько ближайших франшиз участвует в интересе. По офлайн-оценке на дневнике владельца (37 франшиз) 40 соседей, то есть почти вся история, лучше 10 во всех метриках верха
/// выдачи (первые 10/50/100: 11/32/51 % против 5/22/35 %, медианное место 95 против 195), у кого франшиз меньше, учитывается вся история.
pub const NEIGHBORS: usize = 40;
/// Сколько ближайших франшиз участвует в предсказании удовлетворённости (оно включается только после проверки и от числа соседей интереса не зависит).
const SATISFACTION_NEIGHBORS: usize = 5;
/// Насколько снижается вес франшизы, которую пользователь оценил явно низко (оценка на его шкале −1 → вес на 90% меньше). Сходство с ней — не то, что он ищет.
const DISLIKE_DISCOUNT: f64 = 0.9;
/// Потолок веса франшизы в профиле: много сезонов — устойчивый интерес, но не десять независимых вкусов.
const MAX_FRANCHISE_WEIGHT: f64 = 1.5;
/// Границы веса редкости признака: общий не обнуляется, сверхредкий не перевешивает.
const IDF_MIN: f64 = 0.25;
const IDF_MAX: f64 = 3.0;
/// Минимум франшиз, чтобы порог интереса считался по истории пользователя, а не брался по умолчанию.
const MIN_FRANCHISES_FOR_THRESHOLD: usize = 8;
const DEFAULT_THRESHOLD: f64 = 0.3;
/// Потолок порога: в очень однородной истории (все франшизы почти одинаковы) квантиль подходит к единице, и «в нише» осталась бы одна копия истории.
const THRESHOLD_CAP: f64 = 0.5;
/// Франшизы с оценкой ниже этой (шкала пользователя, −1…1) границу ниши не задают и в «похоже на …» не называются.
const DISLIKED_BELOW: f64 = -0.3;
/// Доля франшиз пользователя (от наименее типичных), которой разрешено лежать ниже порога интереса.
const THRESHOLD_QUANTILE: f64 = 0.25;
/// Сходство, ниже которого франшиза не помогает предсказывать удовлетворённость, и сжатие этого предсказания.
const SATISFACTION_FLOOR: f64 = 0.4;
const SATISFACTION_SHRINK: f64 = 3.0;
/// Оценённых франшиз, с которых вообще можно проверять модель удовлетворённости.
const MIN_RATED_FRANCHISES: usize = 8;
/// Проверка удовлетворённости: корреляция на новых франшизах ниже `VALIDATION_ZERO` — влияния нет, выше `VALIDATION_FULL` — полное.
const VALIDATION_ZERO: f64 = 0.1;
const VALIDATION_FULL: f64 = 0.4;
/// Сколько независимых франшиз нужно «в запасе», чтобы доверять оценкам вдвое.
const CONFIDENCE_HALF: f64 = 10.0;
/// Сглаживание частоты признака в истории (в «условных франшизах» с каталожной частотой).
const LIFT_TAU: f64 = 8.0;
/// Признак «характерен для истории», если встречается в ней минимум вдвое чаще, чем в каталоге, и минимум у двух франшиз.
const TYPICAL_LIFT: f64 = 0.693;
const TYPICAL_MIN_FRANCHISES: usize = 2;
/// Сколько похожих франшиз называем в объяснении и с какого сходства.
const NAMED: usize = 2;
const NAMED_MIN_SIMILARITY: f64 = 0.35;

/// Жанры источников, которые дублируют теги каталога (или друг друга): сводятся к одному признаку, иначе одно понятие весит дважды.
pub fn canonical_genre(name: &str) -> Option<&'static str> {
    Some(match name.trim().to_lowercase().as_str() {
        "исэкай" | "исекай" => "isekai",
        "гарем" => "harem",
        "видеоигры" => "game_world",
        "школа" => "school",
        "городское фэнтези" => "urban_fantasy",
        "военное" => "military",
        "тайна" => "mystery",
        "спорт" => "sports",
        "ужасы" => "horror",
        "меха" => "mecha",
        _ => return None,
    })
}

/// Признак жанра: общий с тегами ключ, если понятие дублируется, иначе `g<id>`.
pub fn genre_feature(id: i64, name: &str) -> String {
    canonical_genre(name).map_or_else(|| format!("g{id}"), str::to_string)
}

/// Вес классов признаков при кодировании: жанры источников, порядковые уровни, флаги рисовки. Нужен офлайн-оценке, чтобы проверять, помогает ли класс или мешает
/// (вес 0 убирает его из сходства). Боевой подбор берёт единицы.
#[derive(Debug, Clone, Copy)]
pub struct FeatureWeights {
    pub genres: f64,
    pub levels: f64,
    pub art: f64,
    /// Показатель семьи: признаки одной семьи из `n` активных весят `n^(-family)`; 0,5 — вклад семьи как одного признака, 0 — семьи выключены.
    pub family: f64,
}

impl Default for FeatureWeights {
    /// Боевые веса. Жанры источников вдвое сильнее остальных: по офлайн-оценке на дневнике владельца это лучше всего поднимает верх выдачи и «средние по известности»
    /// франшизы (первые 50: 38 % против 32 %, средние: 42 % против 25 %), а без жанров порядок был хуже на 0,03 по перцентилю.
    fn default() -> Self {
        FeatureWeights {
            genres: 2.0,
            levels: 1.0,
            art: 1.0,
            family: 0.5,
        }
    }
}

impl FeatureWeights {
    /// Вес класса, к которому относится признак. Жанр без тега-двойника — `g<id>`; флаги словаря — единица.
    fn of(&self, feature: &str) -> f64 {
        if vocab::split_level_feature(feature).is_some() {
            self.levels
        } else if feature.starts_with("art_") {
            self.art
        } else if feature.len() > 1
            && feature.starts_with('g')
            && feature[1..].bytes().all(|b| b.is_ascii_digit())
        {
            self.genres
        } else {
            1.0
        }
    }
}

/// Редкость и частота признаков каталога и кодирование признаков в числа. Копия нужна офлайн-оценке: каждый поток считает свои франшизы на своей копии.
#[derive(Clone)]
pub struct Space {
    /// Версия словаря, по которой заданы семьи признаков.
    vocab: &'static str,
    classes: FeatureWeights,
    idf: HashMap<String, f64>,
    freq: HashMap<String, f64>,
    index: HashMap<String, usize>,
    weight: Vec<f64>,
    names: Vec<String>,
}

/// Тайтл или франшиза в пространстве признаков: номера признаков по возрастанию, значения (редкость × доля) и длина вектора.
pub struct Item {
    ids: Vec<usize>,
    vals: Vec<f64>,
    norm: f64,
}

impl Space {
    /// По числу видимых тайтлов с признаком (`df`) и общему числу: редкость `ln((N+1)/(df+1))` в границах и сглаженная частота.
    pub fn from_df(df: HashMap<String, i64>, total: i64) -> Self {
        let n = total as f64;
        let idf = df
            .iter()
            .map(|(k, c)| {
                (
                    k.clone(),
                    (((n + 1.0) / (*c as f64 + 1.0)).ln()).clamp(IDF_MIN, IDF_MAX),
                )
            })
            .collect();
        let freq = df
            .iter()
            .map(|(k, c)| (k.clone(), (*c as f64 + 1.0) / (n + 2.0)))
            .collect();
        Space {
            vocab: VOCAB_VERSION,
            classes: FeatureWeights::default(),
            idf,
            freq,
            index: HashMap::new(),
            weight: Vec::new(),
            names: Vec::new(),
        }
    }

    /// Словарь, по которому берутся семьи признаков (по умолчанию действующий).
    pub fn with_vocab(mut self, vocab: &'static str) -> Self {
        self.vocab = vocab;
        self
    }

    fn id_of(&mut self, feature: &str) -> usize {
        if let Some(i) = self.index.get(feature) {
            return *i;
        }
        let w = self.idf.get(feature).copied().unwrap_or(IDF_MAX);
        self.weight.push(w);
        self.names.push(feature.to_string());
        self.index
            .insert(feature.to_string(), self.weight.len() - 1);
        self.weight.len() - 1
    }

    /// Вес классов признаков для следующих `encode` (уже построенные векторы не меняются).
    pub fn set_classes(&mut self, classes: FeatureWeights) {
        self.classes = classes;
    }

    /// Вектор из признаков с долей (доля франшизы с признаком; у тайтла кандидата — единица). Повторы берутся по максимуму.
    ///
    /// Корзины уровней (`darkness:high`) в вектор не входят: их заменяют порядковые признаки (`darkness#2`), и каждый размывается на соседние уровни
    /// (вдвое слабее), поэтому уровни 2 и 3 ближе, чем 0 и 3. Связанные признаки одной семьи (`vocab::family`) делят вклад: у тайтла с тремя признаками семьи
    /// каждый весит `1/√3`, так что вместе они дают вклад одного.
    pub fn encode(&mut self, features: impl IntoIterator<Item = (String, f64)>) -> Item {
        let kept: Vec<(String, f64)> = features
            .into_iter()
            .filter(|(f, _)| !vocab::is_level_bucket(f))
            .collect();
        let mut family_keys: HashMap<&'static str, HashSet<&str>> = HashMap::new();
        for (f, _) in &kept {
            if let Some(fam) = vocab::family_in(self.vocab, f) {
                let key = f.split_once([':', '#']).map_or(f.as_str(), |(tag, _)| tag);
                family_keys.entry(fam).or_default().insert(key);
            }
        }
        let mut by_id: HashMap<usize, f64> = HashMap::new();
        for (f, share) in &kept {
            let class = self.classes.of(f);
            if class <= 0.0 {
                continue;
            }
            let scale = class
                * vocab::family_in(self.vocab, f).map_or(1.0, |fam| {
                    (family_keys[fam].len() as f64).powf(-self.classes.family)
                });
            let spread: Vec<(String, f64)> = match vocab::split_level_feature(f) {
                Some((tag, level)) => (0..=3_i16)
                    .filter(|l| (l - level).abs() <= 1)
                    .map(|l| {
                        (
                            vocab::level_feature(tag, l),
                            if l == level { 1.0 } else { LEVEL_SPREAD },
                        )
                    })
                    .collect(),
                None => vec![(f.clone(), 1.0)],
            };
            for (feature, k) in spread {
                let id = self.id_of(&feature);
                let slot = by_id.entry(id).or_insert(0.0);
                *slot = slot.max(share * scale * k);
            }
        }
        let mut pairs: Vec<(usize, f64)> = by_id
            .into_iter()
            .map(|(i, s)| (i, s * self.weight[i]))
            .collect();
        pairs.sort_by_key(|(i, _)| *i);
        let norm = pairs.iter().map(|(_, v)| v * v).sum::<f64>().sqrt();
        Item {
            ids: pairs.iter().map(|(i, _)| *i).collect(),
            vals: pairs.into_iter().map(|(_, v)| v).collect(),
            norm,
        }
    }

    /// Тайтл-кандидат: все его признаки с долей единица.
    pub fn candidate(&mut self, features: impl IntoIterator<Item = String>) -> Item {
        self.encode(features.into_iter().map(|f| (f, 1.0)))
    }

    /// Косинус; у пустого вектора сходства нет.
    fn cosine(a: &Item, b: &Item) -> f64 {
        if a.norm == 0.0 || b.norm == 0.0 {
            return 0.0;
        }
        let (mut i, mut j, mut dot) = (0, 0, 0.0);
        while i < a.ids.len() && j < b.ids.len() {
            match a.ids[i].cmp(&b.ids[j]) {
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => {
                    dot += a.vals[i] * b.vals[j];
                    i += 1;
                    j += 1;
                }
            }
        }
        dot / (a.norm * b.norm)
    }

    /// Сходство двух тайтлов (для разнообразия выдачи).
    pub fn similarity(a: &Item, b: &Item) -> f64 {
        Self::cosine(a, b)
    }

    fn catalog_freq(&self, feature: &str) -> f64 {
        self.freq.get(feature).copied().unwrap_or(1.0 / 10_000.0)
    }
}

/// Франшиза дневника как единица наблюдения.
struct Franchise {
    key: i64,
    item: Item,
    /// Сила интереса: вес франшизы (много сезонов) на самый сильный статус внутри неё.
    activity: f64,
    /// Вес без скидки за низкую оценку: знаменатель интереса, чтобы явно нелюбимая франшиза давала меньше, а не просто меньше весила среди соседей.
    base: f64,
    name: String,
    /// Удовлетворённость франшизой (среднее по оценённым сезонам, −1…1) и достоверность этого числа.
    satisfaction: Option<(f64, f64)>,
}

/// Сила интереса к франшизе: растёт логарифмом от числа сезонов (до `MAX_FRANCHISE_WEIGHT`) и умножается на самый сильный статус внутри неё.
/// Общая для сходства по признакам и для «с этим смотрят».
pub fn franchise_activity(ts: &[&TitleSignal]) -> f64 {
    let n = ts.len().max(1) as f64;
    (1.0 + 0.2 * n.ln()).min(MAX_FRANCHISE_WEIGHT)
        * ts.iter()
            .map(|t| status_weight(t.status))
            .fold(0.0, f64::max)
}

/// Вес статуса как свидетельства интереса: брошенное тоже выбрано, но слабее досмотренного.
fn status_weight(s: Status) -> f64 {
    match s {
        Status::Completed => 1.0,
        Status::Watching => 0.8,
        Status::Dropped => 0.65,
        Status::OnHold => 0.6,
        Status::Planned => 0.3,
    }
}

/// Оценка кандидата моделью.
pub struct Assessment {
    /// Сходство с франшизами истории, 0…1: попадает ли тайтл в то, что пользователь смотрит.
    pub interest: f64,
    /// На сколько интерес ниже порога «в нише» (0, если не ниже).
    pub below_niche: f64,
    /// Надбавка за оценки похожих франшиз с учётом доверия (при непроверенной модели — ноль).
    pub satisfaction: f64,
    /// Похожие франшизы истории для объяснения («похоже на …»).
    pub similar_to: Vec<String>,
}

/// Признак, характерный для истории: насколько чаще он встречается в ней, чем в каталоге.
pub struct Typical {
    pub feature: String,
    /// `ln(частота в истории / частота в каталоге)` с сглаживанием.
    pub lift: f64,
    /// Сколько франшиз несут признак.
    pub franchises: usize,
    /// Сила свидетельства: больше при большем числе франшиз.
    pub score: f64,
}

/// Настраиваемые части модели; нужны офлайн-оценке, чтобы сравнивать варианты. Боевой подбор берёт значения по умолчанию.
#[derive(Debug, Clone, Copy)]
pub struct Params {
    /// Сколько ближайших франшиз истории участвует в интересе.
    pub neighbors: usize,
    /// Степень, в которой вес соседа растёт со сходством: 0 — все соседи поровну (среднее сходство), больше — ближе к «ближайшему соседу».
    pub power: f64,
    /// Доля «пика» в интересе, 0…1: интерес = (1 − пик) × среднее по соседям + пик × среднее по [`PEAK_NEIGHBORS`] ближайшим. Среднее по всей истории наказывает тайтл,
    /// близкий к одной небольшой группе франшиз и далёкий от остальных; пик возвращает его вверх.
    pub peak: f64,
}

/// Сколько ближайших франшиз даёт «пик» интереса.
const PEAK_NEIGHBORS: usize = 3;

impl Default for Params {
    fn default() -> Self {
        Params {
            neighbors: NEIGHBORS,
            power: 0.0,
            peak: 0.0,
        }
    }
}

pub struct Model {
    neighbors: usize,
    power: f64,
    peak: f64,
    franchises: Vec<Franchise>,
    mean_satisfaction: f64,
    threshold: f64,
    gate: f64,
    validation: Option<f64>,
    typical: HashMap<String, Typical>,
    rated: usize,
}

impl Model {
    /// Строит модель по тайтлам профиля: группирует их во франшизы, считает интерес, порог ниши, доверие к удовлетворённости и характерные признаки.
    pub fn build(space: &mut Space, titles: &[TitleSignal]) -> Model {
        Self::build_with(space, titles, Params::default())
    }

    /// То же с явными параметрами (офлайн-оценка).
    pub fn build_with(space: &mut Space, titles: &[TitleSignal], params: Params) -> Model {
        let mut groups: Vec<(i64, Vec<&TitleSignal>)> = Vec::new();
        let mut at: HashMap<i64, usize> = HashMap::new();
        for t in titles {
            let key = t.franchise.unwrap_or(-t.title_id);
            let i = *at.entry(key).or_insert_with(|| {
                groups.push((key, Vec::new()));
                groups.len() - 1
            });
            groups[i].1.push(t);
        }
        let mut franchises = Vec::new();
        let mut shares: Vec<Vec<(String, f64)>> = Vec::new();
        for (key, ts) in &groups {
            let n = ts.len() as f64;
            let mut count: HashMap<&str, f64> = HashMap::new();
            for t in ts {
                for f in &t.features {
                    *count.entry(f.as_str()).or_default() += 1.0;
                }
            }
            let fractions: Vec<(String, f64)> = count
                .into_iter()
                .map(|(f, c)| (f.to_string(), c / n))
                .collect();
            let activity = franchise_activity(ts);
            let name = ts
                .iter()
                .map(|t| t.name.as_str())
                .min_by_key(|s| s.chars().count())
                .unwrap_or("")
                .to_string();
            let judged: Vec<(f64, f64)> = ts
                .iter()
                .filter(|t| t.rating.is_some() || t.status == Status::Dropped)
                .map(|t| (t.signal, if t.rating.is_some() { 1.0 } else { 0.6 }))
                .collect();
            let satisfaction = (!judged.is_empty()).then(|| {
                let w: f64 = judged.iter().map(|(_, c)| c).sum();
                let y = judged.iter().map(|(s, c)| s * c).sum::<f64>() / w;
                let var = judged.iter().map(|(s, c)| c * (s - y).powi(2)).sum::<f64>() / w;
                (y, (w / judged.len() as f64) / (1.0 + 2.0 * var))
            });
            let base = activity;
            let activity = activity
                * satisfaction.map_or(1.0, |(y, _)| 1.0 + DISLIKE_DISCOUNT * y.clamp(-1.0, 0.0));
            franchises.push(Franchise {
                key: *key,
                item: space.encode(fractions.iter().cloned()),
                activity,
                base,
                name,
                satisfaction,
            });
            shares.push(fractions);
        }
        let sat: Vec<(f64, f64)> = franchises.iter().filter_map(|f| f.satisfaction).collect();
        let total_conf: f64 = sat.iter().map(|(_, c)| c).sum();
        let mean_satisfaction = if total_conf > 0.0 {
            sat.iter().map(|(y, c)| y * c).sum::<f64>() / total_conf
        } else {
            0.0
        };
        let mut model = Model {
            neighbors: params.neighbors.max(1),
            power: params.power.max(0.0),
            peak: params.peak.clamp(0.0, 1.0),
            franchises,
            mean_satisfaction,
            threshold: DEFAULT_THRESHOLD,
            gate: 0.0,
            validation: None,
            typical: HashMap::new(),
            rated: sat.len(),
        };
        model.calibrate();
        model.typical = model.typical_features(space, &shares);
        model
    }

    /// Порог ниши — по самой истории: интерес каждой франшизы к остальным; ниже порога допускается четверть наименее типичных. Затем проверка модели
    /// удовлетворённости на новых франшизах и доверие к ней.
    fn calibrate(&mut self) {
        let mut own: Vec<f64> = (0..self.franchises.len())
            .filter(|i| {
                self.franchises[*i]
                    .satisfaction
                    .is_none_or(|(y, _)| y >= DISLIKED_BELOW)
            })
            .map(|i| {
                self.interest_of(&self.franchises[i].item, Some(self.franchises[i].key))
                    .0
            })
            .collect();
        if own.len() >= MIN_FRANCHISES_FOR_THRESHOLD {
            own.sort_by(f64::total_cmp);
            self.threshold = own[((own.len() as f64 - 1.0) * THRESHOLD_QUANTILE).round() as usize]
                .min(THRESHOLD_CAP);
        }
        let rated: Vec<usize> = (0..self.franchises.len())
            .filter(|i| self.franchises[*i].satisfaction.is_some())
            .collect();
        if rated.len() < MIN_RATED_FRANCHISES {
            return;
        }
        let (mut predicted, mut actual) = (Vec::new(), Vec::new());
        for &i in &rated {
            let f = &self.franchises[i];
            let mean = self.mean_excluding(f.key);
            predicted.push(self.satisfaction_raw(&f.item, Some(f.key), mean));
            actual.push(f.satisfaction.map_or(0.0, |(y, _)| y) - mean);
        }
        self.validation = pearson(&predicted, &actual);
        let valid = self.validation.map_or(0.0, |r| {
            ((r - VALIDATION_ZERO) / (VALIDATION_FULL - VALIDATION_ZERO)).clamp(0.0, 1.0)
        });
        let confidences: Vec<f64> = rated
            .iter()
            .filter_map(|i| self.franchises[*i].satisfaction.map(|(_, c)| c))
            .collect();
        let n_eff = confidences.iter().sum::<f64>().powi(2)
            / confidences.iter().map(|c| c * c).sum::<f64>();
        self.gate = valid * n_eff / (n_eff + CONFIDENCE_HALF);
    }

    fn mean_excluding(&self, skip: i64) -> f64 {
        let (mut num, mut den) = (0.0, 0.0);
        for f in self.franchises.iter().filter(|f| f.key != skip) {
            if let Some((y, c)) = f.satisfaction {
                num += y * c;
                den += c;
            }
        }
        if den > 0.0 { num / den } else { 0.0 }
    }

    /// Ближайшие франшизы истории (кроме `skip`): (сходство, индекс), самые похожие первыми.
    fn nearest(&self, item: &Item, skip: Option<i64>) -> Vec<(f64, usize)> {
        let mut near: Vec<(f64, usize)> = self
            .franchises
            .iter()
            .enumerate()
            .filter(|(_, f)| Some(f.key) != skip)
            .map(|(i, f)| (Space::cosine(item, &f.item), i))
            .collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        near.truncate(self.neighbors);
        near
    }

    fn interest_of(&self, item: &Item, skip: Option<i64>) -> (f64, Vec<(f64, usize)>) {
        let near = self.nearest(item, skip);
        // вес соседа — сходство в степени `power` (0 — поровну); при нуле формула та же, что и без степени
        let kernel = |s: f64| {
            if self.power == 0.0 {
                1.0
            } else {
                s.powf(self.power)
            }
        };
        let mean = |group: &[(f64, usize)]| {
            let total: f64 = group
                .iter()
                .map(|(s, i)| self.franchises[*i].base * kernel(*s))
                .sum();
            if total > 0.0 {
                group
                    .iter()
                    .map(|(s, i)| s * self.franchises[*i].activity * kernel(*s))
                    .sum::<f64>()
                    / total
            } else {
                0.0
            }
        };
        let mut interest = mean(&near);
        if self.peak > 0.0 && near.len() > PEAK_NEIGHBORS {
            interest = (1.0 - self.peak) * interest + self.peak * mean(&near[..PEAK_NEIGHBORS]);
        }
        (interest, near)
    }

    /// Предсказание отклонения оценки от среднего по оценённым франшизам-соседям (до учёта доверия).
    fn satisfaction_raw(&self, item: &Item, skip: Option<i64>, mean: f64) -> f64 {
        let mut near: Vec<(f64, usize)> = self
            .franchises
            .iter()
            .enumerate()
            .filter(|(_, f)| f.satisfaction.is_some() && Some(f.key) != skip)
            .map(|(i, f)| (Space::cosine(item, &f.item), i))
            .collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        near.truncate(SATISFACTION_NEIGHBORS);
        let (mut num, mut den) = (0.0, 0.0);
        for (s, i) in near {
            let (y, c) = self.franchises[i].satisfaction.unwrap_or((0.0, 0.0));
            let w = c
                * ((s - SATISFACTION_FLOOR) / (1.0 - SATISFACTION_FLOOR))
                    .max(0.0)
                    .powi(2);
            num += w * (y - mean);
            den += w;
        }
        num / (SATISFACTION_SHRINK + den)
    }

    /// Ближайшие франшизы истории к тайтлу: название и сходство 0…1, самые похожие первыми (для разбора ошибок офлайн-оценки).
    pub fn neighbors(&self, item: &Item, n: usize) -> Vec<(String, f64)> {
        let mut near = self.nearest(item, None);
        near.truncate(n);
        near.into_iter()
            .map(|(sim, i)| (self.franchises[i].name.clone(), sim))
            .collect()
    }

    /// Оценка кандидата; `skip` — его франшиза, если она уже есть в истории (сама на себя не похожа).
    pub fn assess(&self, item: &Item, skip: Option<i64>) -> Assessment {
        let (interest, near) = self.interest_of(item, skip);
        let satisfaction = if self.gate > 0.0 {
            self.gate * self.satisfaction_raw(item, skip, self.mean_satisfaction)
        } else {
            0.0
        };
        Assessment {
            interest,
            below_niche: (self.threshold - interest).max(0.0),
            satisfaction,
            similar_to: near
                .iter()
                .filter(|(s, i)| {
                    *s >= NAMED_MIN_SIMILARITY
                        && self.franchises[*i]
                            .satisfaction
                            .is_none_or(|(y, _)| y >= DISLIKED_BELOW)
                })
                .take(NAMED)
                .map(|(_, i)| self.franchises[*i].name.clone())
                .collect(),
        }
    }

    /// Признаки, которые в истории встречаются заметно чаще, чем в каталоге.
    fn typical_features(
        &self,
        space: &Space,
        shares: &[Vec<(String, f64)>],
    ) -> HashMap<String, Typical> {
        let total: f64 = self.franchises.iter().map(|f| f.activity).sum();
        let mut mass: HashMap<&str, (f64, usize)> = HashMap::new();
        for (f, share) in self.franchises.iter().zip(shares) {
            // порядковые признаки нужны только сходству; «характерное» считается по понятным признакам (корзины уровней, флаги, жанры)
            for (feature, s) in share
                .iter()
                .filter(|(f, _)| vocab::split_level_feature(f).is_none())
            {
                let slot = mass.entry(feature.as_str()).or_default();
                slot.0 += f.activity * s;
                if *s >= 0.5 {
                    slot.1 += 1;
                }
            }
        }
        mass.into_iter()
            .map(|(feature, (n, franchises))| {
                let p = space.catalog_freq(feature);
                let observed = (n + LIFT_TAU * p) / (total + LIFT_TAU);
                let lift = (observed / p).ln();
                let score = n / (n + 3.0) * lift.clamp(0.0, 3.0);
                (
                    feature.to_string(),
                    Typical {
                        feature: feature.to_string(),
                        lift,
                        franchises,
                        score,
                    },
                )
            })
            .collect()
    }

    /// Характерен ли признак для истории (для объяснения: «у вас такое встречается заметно чаще, чем в каталоге»).
    pub fn is_typical(&self, feature: &str) -> bool {
        self.typical
            .get(feature)
            .is_some_and(|t| t.lift >= TYPICAL_LIFT && t.franchises >= TYPICAL_MIN_FRANCHISES)
    }

    /// Сила признака в истории (для порядка названий в объяснении); ноль, если признак не характерен.
    pub fn typical_score(&self, feature: &str) -> f64 {
        if self.is_typical(feature) {
            self.typical.get(feature).map_or(0.0, |t| t.score)
        } else {
            0.0
        }
    }

    /// Самые характерные признаки истории, сильнейшие первыми.
    pub fn top_typical(&self, n: usize) -> Vec<&Typical> {
        let mut all: Vec<&Typical> = self
            .typical
            .values()
            .filter(|t| t.lift >= TYPICAL_LIFT && t.franchises >= TYPICAL_MIN_FRANCHISES)
            .collect();
        all.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.feature.cmp(&b.feature)));
        all.truncate(n);
        all
    }

    pub fn franchises(&self) -> usize {
        self.franchises.len()
    }

    /// Оценённых франшиз (с оценкой или брошенных).
    pub fn rated_franchises(&self) -> usize {
        self.rated
    }

    /// Корреляция предсказания удовлетворённости с настоящей на новых франшизах (`None` — оценённых мало).
    pub fn validation(&self) -> Option<f64> {
        self.validation
    }

    /// Доверие к модели удовлетворённости, 0…1.
    pub fn trust(&self) -> f64 {
        self.gate
    }

    pub fn threshold(&self) -> f64 {
        self.threshold
    }
}

/// Сколько видимых тайтлов каталога несёт каждый признак и сколько видимых тайтлов всего. Жанр и тег об одном понятии (см. `canonical_genre`) считаются одним
/// признаком; число берётся наибольшее из двух (точное объединение неизвестно).
pub async fn load_df(db: &PgPool) -> Result<(HashMap<String, i64>, i64), ApiError> {
    load_df_in(db, MediaType::Anime, VOCAB_VERSION, None).await
}

/// То же для словаря заданной версии; `only_tagged_in` сужает каталог до тайтлов, размеченных боевым прогоном этой версии (пилот на выборке: частоты считаются по ней,
/// иначе редкость признаков завышена).
pub async fn load_df_in(
    db: &PgPool,
    media: MediaType,
    vocab: &str,
    only_tagged_in: Option<&str>,
) -> Result<(HashMap<String, i64>, i64), ApiError> {
    let total: i64 = sqlx::query_scalar(concat!(
        "select count(*) from catalog.titles t where ",
        visible_media!("t", "$2"),
        " and ($1::text is null or ",
        tagged_in!("t", "$1"),
        ")"
    ))
    .bind(only_tagged_in)
    .bind(media.as_str())
    .fetch_one(db)
    .await?;
    let genres: Vec<(i64, String, i64)> = sqlx::query_as(concat!(
        "select tg.genre_id, g.name_ru, count(*) from catalog.title_genres tg join catalog.genres g on g.id = tg.genre_id and not g.is_adult
         join catalog.titles t on t.id = tg.title_id where ",
        visible_media!("t", "$2"),
        " and ($1::text is null or ",
        tagged_in!("t", "$1"),
        ") group by tg.genre_id, g.name_ru"
    ))
    .bind(only_tagged_in)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let tags: Vec<(String, Option<i16>, i64)> = sqlx::query_as(concat!(
        "select c.tag, c.level, count(*) from catalog.current_title_tags c join catalog.titles t on t.id = c.title_id
         where c.vocab_version = $1 and ",
        visible_media!("t", "$3"),
        " and ($2::text is null or ",
        tagged_in!("t", "$2"),
        ") group by c.tag, c.level"
    ))
    .bind(vocab)
    .bind(only_tagged_in)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let mut df: HashMap<String, i64> = HashMap::new();
    for (id, name, n) in genres {
        let slot = df.entry(genre_feature(id, &name)).or_default();
        *slot = (*slot).max(n);
    }
    for (tag, level, n) in tags {
        let slot = df.entry(feature_key(&tag, level)).or_default();
        *slot = (*slot).max(n);
        // порядковый признак: сколько тайтлов с этим точным уровнем (по нему считается редкость уровня в векторе сходства)
        if let Some(l) = level {
            *df.entry(vocab::level_feature(&tag, l)).or_default() += n;
        }
    }
    Ok((df, total))
}

/// Пространство признаков по текущему каталогу раздела.
pub async fn load_space(db: &PgPool, media: MediaType) -> Result<Space, ApiError> {
    let (df, total) = load_df_in(db, media, VOCAB_VERSION, None).await?;
    Ok(Space::from_df(df, total))
}

/// Пространство признаков для словаря заданной версии (см. [`load_df_in`]).
pub async fn load_space_in(
    db: &PgPool,
    vocab: &'static str,
    only_tagged_in: Option<&str>,
) -> Result<Space, ApiError> {
    let (df, total) = load_df_in(db, MediaType::Anime, vocab, only_tagged_in).await?;
    Ok(Space::from_df(df, total).with_vocab(vocab))
}

#[cfg(test)]
mod tests {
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
}
