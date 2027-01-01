//! Пространство признаков: редкость, веса классов признаков, сходство.

use super::*;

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
    pub(super) fn of(&self, feature: &str) -> f64 {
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

    pub(super) fn id_of(&mut self, feature: &str) -> usize {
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
    pub(super) fn cosine(a: &Item, b: &Item) -> f64 {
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

    pub(super) fn catalog_freq(&self, feature: &str) -> f64 {
        self.freq.get(feature).copied().unwrap_or(1.0 / 10_000.0)
    }
}
