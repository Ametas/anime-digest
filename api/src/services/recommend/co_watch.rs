//! «С этим смотрят»: коллаборативный сигнал из списков похожих тайтлов Shikimori (`catalog.title_similar`). Кандидат получает очки за то, что стоит в списках
//! франшиз истории: чем выше в списке, тем больше, и чем сильнее интерес к франшизе истории, тем весомее. Тег-сходство такого не видит: Шангри-Ла и Мастера Меча
//! Онлайн мало похожи по разметке, но их смотрят одни и те же люди.
//!
//! Пилот: сигнал считается в офлайн-оценке рядом с боевым порядком (варианты `co_watch`, `full_co*`), в выдачу пока не входит.

use std::collections::HashMap;

use sqlx::PgPool;

use super::{similar::franchise_activity, taste::TitleSignal};
use crate::error::ApiError;

/// Насколько быстро убывает вклад с местом в списке: на месте `RANK_SCALE` — половина вклада первого места.
const RANK_SCALE: f64 = 10.0;

/// Ключ франшизы как в оценке: id франшизы или минус id тайтла без франшизы.
pub(super) fn key_of(franchise: Option<i64>, title_id: i64) -> i64 {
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

    /// Очки ключей франшиз-кандидатов по истории `titles`. Франшиза истории даёт кандидату вклад лучшего места среди списков её тайтлов (длинная франшиза
    /// не перевешивает числом сезонов), умноженный на силу интереса к ней; вклады франшиз истории складываются. Сама франшиза истории себе очков не даёт.
    pub fn scores(&self, titles: &[TitleSignal]) -> HashMap<i64, f64> {
        let mut groups: HashMap<i64, Vec<&TitleSignal>> = HashMap::new();
        for t in titles {
            groups
                .entry(key_of(t.franchise, t.title_id))
                .or_default()
                .push(t);
        }
        let mut out: HashMap<i64, f64> = HashMap::new();
        for (own, ts) in &groups {
            let mut best: HashMap<i64, f64> = HashMap::new();
            for t in ts {
                for (key, rank) in self.lists.get(&t.title_id).into_iter().flatten() {
                    if key == own {
                        continue;
                    }
                    let v = best.entry(*key).or_default();
                    *v = v.max(decay(*rank));
                }
            }
            if best.is_empty() {
                continue;
            }
            let weight = franchise_activity(ts);
            for (key, v) in best {
                *out.entry(key).or_default() += weight * v;
            }
        }
        out
    }
}

#[cfg(test)]
impl CoWatch {
    pub(super) fn from_lists(lists: HashMap<i64, Vec<(i64, i16)>>) -> Self {
        CoWatch { lists }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{diary::Status, recommend::taste::Affinity};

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
