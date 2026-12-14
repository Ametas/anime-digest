//! Разбор найденных сцен: группировка по тайтлу, пороги уверенности, неоднозначность и взрослый контент. Чистые функции без сети и БД.
//!
//! Пороги по проверке на кадрах плеера (`docs/identify-design.md`): верные ответы давали 0,85–0,99, неверные 0,3–0,46. На тёмных кадрах бывают высокие ложные
//! совпадения другого тайтла, поэтому близкий второй тайтл делает ответ неоднозначным.

use super::client::RawHit;

/// «Уверенно» от этого совпадения.
pub const SURE: f64 = 0.90;
/// Ниже этого совпадения тайтл не показываем.
pub const MAYBE: f64 = 0.80;
/// Лидер выше этого совпадения неоднозначным не бывает.
const CLEAR: f64 = 0.95;
/// Разница совпадений, меньше которой два разных тайтла считаются спорными.
const AMBIGUOUS_GAP: f64 = 0.02;
pub const MAX_ITEMS: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub mal_id: Option<i64>,
    pub name: String,
    pub similarity: f64,
    pub episode: Option<String>,
    pub at_seconds: Option<i64>,
    pub adult: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    Sure,
    Maybe,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub group: Group,
    pub confidence: Confidence,
}

#[derive(Debug, Default, PartialEq)]
pub struct Verdict {
    pub items: Vec<Ranked>,
    /// Два разных тайтла почти равны по совпадению: показываем как «возможно».
    pub ambiguous: bool,
}

/// Лучшая сцена каждого тайтла, по убыванию совпадения. Тайтл — это id MAL, а если его нет, название.
fn groups(hits: &[RawHit]) -> Vec<Group> {
    let mut out: Vec<(String, Group)> = Vec::new();
    for h in hits {
        let name = h
            .romaji
            .clone()
            .or_else(|| h.native.clone())
            .unwrap_or_default();
        let key = h
            .mal_id
            .map_or_else(|| format!("n:{name}"), |m| format!("m:{m}"));
        let group = Group {
            mal_id: h.mal_id,
            name,
            similarity: h.similarity,
            episode: h.episode.clone(),
            at_seconds: h.at_seconds.map(|s| s.round() as i64),
            adult: h.adult,
        };
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, g)) if g.similarity < group.similarity => *g = group,
            Some(_) => {}
            None => out.push((key, group)),
        }
    }
    let mut all: Vec<Group> = out.into_iter().map(|(_, g)| g).collect();
    all.sort_by(|a, b| b.similarity.total_cmp(&a.similarity));
    all
}

/// Итог по найденным сценам. Если лучший тайтл взрослый, не показываем ничего (и другие слабые варианты тоже: так название не раскрывается); взрослые
/// тайтлы ниже лидера отбрасываются.
pub fn rank(hits: &[RawHit]) -> Verdict {
    let all = groups(hits);
    let Some(leader) = all.first() else {
        return Verdict::default();
    };
    if leader.adult || leader.similarity < MAYBE {
        return Verdict::default();
    }
    let ambiguous = all.get(1).is_some_and(|second| {
        leader.similarity < CLEAR && leader.similarity - second.similarity < AMBIGUOUS_GAP
    });
    let items = all
        .into_iter()
        .filter(|g| !g.adult && g.similarity >= MAYBE)
        .take(MAX_ITEMS)
        .enumerate()
        .map(|(i, group)| Ranked {
            // уверенным может быть только лидер; остальные тайтлы — запасные варианты
            confidence: if i == 0 && group.similarity >= SURE && !ambiguous {
                Confidence::Sure
            } else {
                Confidence::Maybe
            },
            group,
        })
        .collect();
    Verdict { items, ambiguous }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(mal: i64, sim: f64, ep: &str, at: f64) -> RawHit {
        RawHit {
            mal_id: Some(mal),
            native: None,
            romaji: Some(format!("T{mal}")),
            adult: false,
            episode: Some(ep.into()),
            at_seconds: Some(at),
            similarity: sim,
        }
    }

    #[test]
    fn the_best_scene_of_each_title_leads_and_neighbouring_episodes_do_not_make_it_ambiguous() {
        let v = rank(&[
            hit(1, 0.976, "9", 1044.0),
            hit(1, 0.988, "10", 514.4),
            hit(2, 0.973, "2", 962.0),
        ]);
        assert_eq!(v.items.len(), 2);
        assert_eq!(v.items[0].group.mal_id, Some(1));
        assert_eq!(
            (
                v.items[0].group.episode.as_deref(),
                v.items[0].group.at_seconds
            ),
            (Some("10"), Some(514))
        );
        assert!(!v.ambiguous && v.items[0].confidence == Confidence::Sure);
        assert_eq!(
            v.items[1].confidence,
            Confidence::Maybe,
            "второй тайтл — не уверенный ответ"
        );
    }

    #[test]
    fn a_lower_but_plausible_match_is_only_maybe_and_a_weak_one_is_hidden() {
        let v = rank(&[hit(1, 0.854, "23", 100.0), hit(2, 0.355, "5", 1.0)]);
        assert_eq!(v.items.len(), 1);
        assert_eq!(v.items[0].confidence, Confidence::Maybe);
        assert_eq!(
            rank(&[hit(1, 0.46, "5", 1.0), hit(2, 0.45, "5", 1.0)]),
            Verdict::default()
        );
        assert_eq!(rank(&[]), Verdict::default());
    }

    #[test]
    fn two_different_titles_that_are_too_close_make_the_answer_ambiguous() {
        let v = rank(&[hit(1, 0.93, "1", 1.0), hit(2, 0.92, "3", 2.0)]);
        assert!(v.ambiguous);
        assert!(v.items.iter().all(|i| i.confidence == Confidence::Maybe));
        // лидер выше 0,95 неоднозначным не бывает
        let clear = rank(&[hit(1, 0.97, "1", 1.0), hit(2, 0.96, "3", 2.0)]);
        assert!(!clear.ambiguous && clear.items[0].confidence == Confidence::Sure);
    }

    #[test]
    fn an_adult_leader_hides_everything_and_adult_titles_below_are_dropped() {
        let mut adult = hit(9, 0.99, "1", 1.0);
        adult.adult = true;
        assert_eq!(
            rank(&[adult.clone(), hit(1, 0.85, "2", 3.0)]),
            Verdict::default()
        );
        adult.similarity = 0.9;
        let v = rank(&[hit(1, 0.95, "2", 3.0), adult]);
        assert_eq!(v.items.len(), 1);
        assert_eq!(v.items[0].group.mal_id, Some(1));
    }

    #[test]
    fn titles_without_an_mal_id_are_grouped_by_name() {
        let mut a = hit(0, 0.91, "1", 1.0);
        a.mal_id = None;
        let mut b = a.clone();
        b.similarity = 0.93;
        let v = rank(&[a, b]);
        assert_eq!(v.items.len(), 1);
        assert!((v.items[0].group.similarity - 0.93).abs() < 1e-9);
    }
}
