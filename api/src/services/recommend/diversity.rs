//! Разнообразие выдачи: одна запись на франшизу и мягкое разведение близких по составу признаков (MMR), чтобы первые страницы не состояли из одного и того же.

use std::collections::HashSet;

/// Вес штрафа за сходство с уже выбранными (в тех же единицах, что и оценка порядка).
const MMR_LAMBDA: f64 = 0.12;
/// Сколько верхних записей переупорядочиваем: дальше хвост идёт по оценке как есть.
const MMR_POOL: usize = 200;

/// Порядок выдачи: сортировка по убыванию оценки, одна запись на франшизу (лучшая), затем MMR по верхушке.
/// `tie` разводит равные оценки (стабильный порядок), `similarity` — сходство двух записей 0…1.
pub(super) fn diversify<T>(
    mut items: Vec<T>,
    rank: impl Fn(&T) -> f64,
    franchise: impl Fn(&T) -> Option<i64>,
    tie: impl Fn(&T) -> i64,
    similarity: impl Fn(&T, &T) -> f64,
) -> Vec<T> {
    items.sort_by(|a, b| rank(b).total_cmp(&rank(a)).then(tie(a).cmp(&tie(b))));
    let mut seen: HashSet<i64> = HashSet::new();
    items.retain(|i| franchise(i).is_none_or(|f| seen.insert(f)));
    let tail = items.split_off(items.len().min(MMR_POOL));
    let mut left = items;
    let mut chosen: Vec<T> = Vec::with_capacity(left.len() + tail.len());
    while !left.is_empty() {
        let mut best = 0;
        let mut best_score = f64::NEG_INFINITY;
        for (idx, cand) in left.iter().enumerate() {
            let near = chosen
                .iter()
                .map(|c| similarity(cand, c))
                .fold(0.0, f64::max);
            let score = rank(cand) - MMR_LAMBDA * near;
            if score > best_score {
                best_score = score;
                best = idx;
            }
        }
        chosen.push(left.remove(best));
    }
    chosen.extend(tail);
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct P(i64, f64, Option<i64>, u8);

    fn run(items: Vec<P>) -> Vec<i64> {
        diversify(
            items,
            |p| p.1,
            |p| p.2,
            |p| p.0,
            |a, b| if a.3 == b.3 { 1.0 } else { 0.0 },
        )
        .iter()
        .map(|p| p.0)
        .collect()
    }

    #[test]
    fn a_franchise_appears_once_with_its_best_title() {
        let out = run(vec![
            P(1, 0.5, Some(7), 0),
            P(2, 0.9, Some(7), 0),
            P(3, 0.4, None, 1),
        ]);
        assert_eq!(out, vec![2, 3]);
    }

    #[test]
    fn near_duplicates_are_spread_out_but_a_big_lead_still_wins() {
        // 1 и 2 одинаковые по составу: третий, чуть слабее, встаёт между ними
        let out = run(vec![
            P(1, 0.80, None, 0),
            P(2, 0.79, None, 0),
            P(3, 0.75, None, 1),
        ]);
        assert_eq!(out, vec![1, 3, 2]);
        // но большой отрыв сильнее штрафа
        let out = run(vec![
            P(1, 0.80, None, 0),
            P(2, 0.79, None, 0),
            P(3, 0.40, None, 1),
        ]);
        assert_eq!(out, vec![1, 2, 3]);
    }

    #[test]
    fn titles_without_a_franchise_are_never_merged() {
        assert_eq!(run(vec![P(1, 0.5, None, 0), P(2, 0.4, None, 1)]).len(), 2);
    }
}
