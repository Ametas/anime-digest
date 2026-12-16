//! «С этим смотрят»: коллаборативный сигнал из списков похожих тайтлов Shikimori (`catalog.title_similar`). Кандидат получает очки за то, что стоит в списках
//! франшиз истории: чем выше в списке, тем больше, и чем сильнее интерес к франшизе истории, тем весомее. Тег-сходство такого не видит: Шангри-Ла и Мастера Меча
//! Онлайн мало похожи по разметке, но их смотрят одни и те же люди.
//!
//! Сигнал входит в выдачу с весом [`WEIGHT`] (выбран офлайн-оценкой 16.12.2026, варианты `full_co*`): добавка [`bonus`] к боевому порядку. Списки грузит
//! воркер для тайтлов всех дневников (`co_watch_sync`); у тайтла без списка добавки нет, и подбор работает как без сигнала — источник в момент выдачи
//! не нужен.

use std::collections::HashMap;

use sqlx::PgPool;

use super::{order::NICHE_PENALTY, similar::franchise_activity, taste::TitleSignal};
use anime_core::error::ApiError;

/// Вес сигнала в боевом порядке: лучший в обеих половинах офлайн-оценки (0,3 — меньше выигрыш, 1,0 — хуже «отчёт» и сильнее тянет к хитам).
pub const WEIGHT: f64 = 0.6;

/// Очки кандидата и тайтл истории, давший самый большой вклад (им выдача объясняет карточку).
#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub score: f64,
    pub from: String,
}

/// Сигналы кандидатов `keys`, нормированные на максимум среди них (0…1): вес смеси не зависит от длины истории и числа списков.
pub fn normalized(raw: &HashMap<i64, Signal>, keys: &[i64]) -> Vec<f64> {
    let signal: Vec<f64> = keys
        .iter()
        .map(|k| raw.get(k).map_or(0.0, |s| s.score))
        .collect();
    let top = signal.iter().copied().fold(0.0, f64::max);
    signal
        .into_iter()
        .map(|v| if top > 0.0 { v / top } else { 0.0 })
        .collect()
}

/// Добавка к порядку кандидата с нормированным сигналом `signal` и штрафом ниши `below_niche`. Сигнал снимает штраф ниши пропорционально себе: франшиза
/// вне тег-кластеров истории, которую смотрят вместе с вашими, — не ниша, а именно то, чего не видят теги; иначе штраф (до двух единиц) перебивает сигнал.
pub fn bonus(signal: f64, below_niche: f64, weight: f64) -> f64 {
    weight * signal + NICHE_PENALTY * below_niche * signal
}

/// Насколько быстро убывает вклад с местом в списке: на месте `RANK_SCALE` — половина вклада первого места.
const RANK_SCALE: f64 = 10.0;

/// Ключ франшизы как в оценке: id франшизы или минус id тайтла без франшизы.
pub fn key_of(franchise: Option<i64>, title_id: i64) -> i64 {
    franchise.unwrap_or(-title_id)
}

fn decay(rank: i16) -> f64 {
    1.0 / (1.0 + f64::from(rank.max(0)) / RANK_SCALE)
}

/// Списки похожих для тайтлов истории: тайтл → (ключ франшизы похожего, место в списке Shikimori).
#[derive(Debug, Default, Clone)]
pub struct CoWatch {
    lists: HashMap<i64, Vec<(i64, i16)>>,
}

impl CoWatch {
    /// Списки для тайтлов `title_ids` (обычно вся история пользователя).
    pub async fn load(db: &PgPool, title_ids: &[i64]) -> Result<Self, ApiError> {
        let rows: Vec<(i64, i64, i16, Option<i64>)> = sqlx::query_as(
            "select s.title_id, s.similar_id, s.rank, f.franchise_id
             from catalog.title_similar s
             left join catalog.franchise_titles f on f.title_id = s.similar_id
             where s.title_id = any($1)",
        )
        .bind(title_ids)
        .fetch_all(db)
        .await?;
        let mut lists: HashMap<i64, Vec<(i64, i16)>> = HashMap::new();
        for (title, similar, rank, franchise) in rows {
            lists
                .entry(title)
                .or_default()
                .push((key_of(franchise, similar), rank));
        }
        Ok(CoWatch { lists })
    }

    /// Из скольких тайтлов `titles` списки загружены.
    pub fn covered(&self, titles: &[TitleSignal]) -> usize {
        titles
            .iter()
            .filter(|t| self.lists.contains_key(&t.title_id))
            .count()
    }

    /// Очки ключей франшиз-кандидатов по истории `titles` (без источника вклада).
    pub fn scores(&self, titles: &[TitleSignal]) -> HashMap<i64, f64> {
        self.signals(titles)
            .into_iter()
            .map(|(k, s)| (k, s.score))
            .collect()
    }

    /// Очки ключей франшиз-кандидатов по истории `titles` и тайтл истории с самым большим вкладом. Франшиза истории даёт кандидату вклад лучшего места среди
    /// списков её тайтлов (длинная франшиза не перевешивает числом сезонов), умноженный на силу интереса к ней; вклады франшиз истории складываются.
    /// Сама франшиза истории себе очков не даёт.
    pub fn signals(&self, titles: &[TitleSignal]) -> HashMap<i64, Signal> {
        let mut groups: HashMap<i64, Vec<&TitleSignal>> = HashMap::new();
        for t in titles {
            groups
                .entry(key_of(t.franchise, t.title_id))
                .or_default()
                .push(t);
        }
        let mut out: HashMap<i64, (f64, f64, &str)> = HashMap::new();
        for (own, ts) in &groups {
            let mut best: HashMap<i64, (f64, &str)> = HashMap::new();
            for t in ts {
                for (key, rank) in self.lists.get(&t.title_id).into_iter().flatten() {
                    if key == own {
                        continue;
                    }
                    let v = best.entry(*key).or_insert((0.0, t.name.as_str()));
                    if decay(*rank) > v.0 {
                        *v = (decay(*rank), t.name.as_str());
                    }
                }
            }
            if best.is_empty() {
                continue;
            }
            let weight = franchise_activity(ts);
            for (key, (v, name)) in best {
                let e = out.entry(key).or_insert((0.0, 0.0, name));
                e.0 += weight * v;
                if weight * v > e.1 {
                    (e.1, e.2) = (weight * v, name);
                }
            }
        }
        out.into_iter()
            .map(|(k, (score, _, from))| {
                (
                    k,
                    Signal {
                        score,
                        from: from.to_string(),
                    },
                )
            })
            .collect()
    }
}

#[cfg(test)]
impl CoWatch {
    pub fn from_lists(lists: HashMap<i64, Vec<(i64, i16)>>) -> Self {
        CoWatch { lists }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::taste::Affinity;
    use anime_core::diary::Status;

    fn title(id: i64, franchise: Option<i64>, status: Status) -> TitleSignal {
        TitleSignal {
            title_id: id,
            signal: 0.5,
            affinity: Affinity::Liked,
            name: format!("t{id}"),
            status,
            rating: None,
            franchise,
            features: Vec::new(),
        }
    }

    #[test]
    fn higher_places_and_stronger_interest_give_more_and_a_franchise_counts_once() {
        // франшиза 1 (два сезона, оба указывают на 10) и франшиза 2 (брошена) указывают на кандидатов 10 и 20
        let cw = CoWatch::from_lists(HashMap::from([
            (101, vec![(10, 0), (20, 9), (1, 0)]),
            (102, vec![(10, 4)]),
            (201, vec![(20, 0)]),
        ]));
        let titles = [
            title(101, Some(1), Status::Completed),
            title(102, Some(1), Status::Completed),
            title(201, Some(2), Status::Dropped),
        ];
        let s = cw.scores(&titles);
        assert!(!s.contains_key(&1), "своя франшиза себе очков не даёт");
        // 10: только франшиза 1, лучшее место 0 → вклад 1 × сила франшизы 1 (не 2 × за два сезона)
        let strong = franchise_activity(&[&titles[0], &titles[1]]);
        assert!((s[&10] - strong).abs() < 1e-9, "{s:?}");
        // 20: место 9 у франшизы 1 и место 0 у брошенной франшизы 2
        let weak = franchise_activity(&[&titles[2]]);
        assert!((s[&20] - (strong * decay(9) + weak)).abs() < 1e-9, "{s:?}");
        assert_eq!(cw.covered(&titles), 3);
    }

    /// Источник вклада — тайтл истории с самым большим вкладом; нормировка — на лучший кандидат; добавка снимает штраф ниши пропорционально сигналу.
    #[test]
    fn the_strongest_title_explains_the_signal_and_the_bonus_lifts_the_niche_penalty() {
        let cw = CoWatch::from_lists(HashMap::from([(101, vec![(20, 9)]), (201, vec![(20, 0)])]));
        let titles = [
            title(101, Some(1), Status::Completed),
            title(201, Some(2), Status::Completed),
        ];
        let s = cw.signals(&titles);
        assert_eq!(s[&20].from, "t201", "место 0 весит больше места 9");
        let norm = normalized(&s, &[20, 30]);
        assert_eq!(norm, vec![1.0, 0.0], "у кандидата без списков сигнала нет");
        assert!((bonus(1.0, 0.0, WEIGHT) - WEIGHT).abs() < 1e-12);
        assert!((bonus(0.5, 1.0, WEIGHT) - (0.5 * WEIGHT + NICHE_PENALTY * 0.5)).abs() < 1e-12);
        assert_eq!(
            bonus(0.0, 1.0, WEIGHT),
            0.0,
            "без сигнала штраф ниши остаётся"
        );
        assert!(
            normalized(&HashMap::new(), &[1, 2])
                .iter()
                .all(|v| *v == 0.0)
        );
    }

    #[test]
    fn a_title_without_a_franchise_is_keyed_by_its_id() {
        assert_eq!(key_of(None, 7), -7);
        assert_eq!(key_of(Some(3), 7), 3);
        let cw = CoWatch::from_lists(HashMap::from([(5, vec![(-9, 0)])]));
        assert!(
            cw.scores(&[title(5, None, Status::Completed)])
                .contains_key(&-9)
        );
    }
}
