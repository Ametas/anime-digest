//! Модель вкуса: построение по франшизам пользователя и оценка тайтла.

use super::*;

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
pub(super) fn status_weight(s: Status) -> f64 {
    match s {
        Status::Completed => 1.0,
        Status::Watching => 0.8,
        Status::Dropped => 0.65,
        Status::OnHold => 0.6,
        Status::Planned => 0.3,
    }
}

/// Сколько ближайших франшиз даёт «пик» интереса.
pub(super) const PEAK_NEIGHBORS: usize = 3;

impl Default for Params {
    fn default() -> Self {
        Params {
            neighbors: NEIGHBORS,
            power: 0.0,
            peak: 0.0,
        }
    }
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
    pub(super) fn calibrate(&mut self) {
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

    pub(super) fn mean_excluding(&self, skip: i64) -> f64 {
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
    pub(super) fn nearest(&self, item: &Item, skip: Option<i64>) -> Vec<(f64, usize)> {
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

    pub(super) fn interest_of(&self, item: &Item, skip: Option<i64>) -> (f64, Vec<(f64, usize)>) {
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
    pub(super) fn satisfaction_raw(&self, item: &Item, skip: Option<i64>, mean: f64) -> f64 {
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
    pub(super) fn typical_features(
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
