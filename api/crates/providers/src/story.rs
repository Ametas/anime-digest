//! Основная история франшизы: что в ней сюжет, а что побочное (спешлы, пересказы, спин-оффы, клипы, саундтреки).
//!
//! Источники по-разному описывают связи, поэтому правило одно, на нормализованных данных: **основная история — ТВ-сериалы и полнометражные фильмы,
//! входящие в цепочку продолжений (`sequel`/`prequel`), которая начинается с основного тайтла франшизы** (первый по выходу ТВ-сериал, иначе фильм).
//! Цепочка проходит и через побочные тайтлы (если между двумя сезонами вышел спешл, сезоны остаются связанными), но сами они в основную историю не входят.
//! Связи `summary`/`full_story` (пересказ), `side_story`, `spin_off`, `alternative_*`, `parent_story`, `other`, `character` цепочку не продолжают:
//! пересказ-фильм вроде «ReAwakening» у Solo Leveling и промо-ролик «Эхо» остаются побочными. Проверено на живых данных Shikimori (Solo Leveling, Monogatari).
//! Если у источника нет связей (AniLiberty, Annict) или основной тайтл не определился, правило по одному виду: ТВ-сериал или фильм.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Тайтл франшизы для разбора сюжета: вид (как у источника, регистр не важен), соседи по связям `sequel`/`prequel` и признак подчинённого тайтла.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoryNode {
    pub id: String,
    pub kind: Option<String>,
    pub chain: Vec<String>,
    /// Источник прямо называет тайтл подчинённым другому: пересказ или дополнение (`full_story`/`parent_story` у Shikimori и MAL, `PARENT` у AniList).
    /// Такой тайтл в основную историю не входит, даже если он ТВ-сериал или фильм и стоит в цепочке продолжений (цепочка через него проходит).
    pub side: bool,
}

/// Вид тайтла, который может быть основной историей: ТВ-сериал или полнометражный фильм (`tv`, `movie`; у AniList `TV`, `MOVIE`).
pub fn is_main_kind(kind: Option<&str>) -> bool {
    kind.is_some_and(|k| k.eq_ignore_ascii_case("tv") || k.eq_ignore_ascii_case("movie"))
}

/// Побочный ли тайтл франшизы: признак из каталога (`catalog.franchise_titles.side_story`), а когда его нет (источник со связями ещё не отвечал) —
/// запасное правило по виду: не ТВ-сериал и не фильм. Единое место запасного правила для списков, экрана франшизы и рекомендаций.
pub fn is_side(side: Option<bool>, kind: Option<&str>) -> bool {
    side.unwrap_or_else(|| !is_main_kind(kind))
}

/// Идентификаторы основной истории в порядке выхода (`order`: все участники в порядке выхода). `None` — основной тайтл не определился
/// (нет ни ТВ-сериала, ни фильма среди известных), тогда вызывающий применяет правило по виду.
pub fn main_story(nodes: &[StoryNode], order: &[String]) -> Option<Vec<String>> {
    let by_id: BTreeMap<&str, &StoryNode> = nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let kind_of = |id: &str| by_id.get(id).and_then(|n| n.kind.as_deref());
    let start = order
        .iter()
        .find(|id| kind_of(id).is_some_and(|k| k.eq_ignore_ascii_case("tv")))
        .or_else(|| {
            order
                .iter()
                .find(|id| kind_of(id).is_some_and(|k| k.eq_ignore_ascii_case("movie")))
        })?;
    // связи считаем ненаправленными: достаточно, чтобы одна из сторон назвала другую продолжением
    let mut adj: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for n in nodes {
        for to in &n.chain {
            adj.entry(n.id.as_str()).or_default().insert(to.as_str());
            adj.entry(to.as_str()).or_default().insert(n.id.as_str());
        }
    }
    let mut seen: BTreeSet<&str> = BTreeSet::from([start.as_str()]);
    let mut queue: VecDeque<&str> = VecDeque::from([start.as_str()]);
    while let Some(id) = queue.pop_front() {
        for next in adj.get(id).into_iter().flatten() {
            if by_id.contains_key(next) && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    Some(
        order
            .iter()
            .filter(|id| {
                seen.contains(id.as_str())
                    && is_main_kind(kind_of(id))
                    && !by_id.get(id.as_str()).is_some_and(|n| n.side)
            })
            .cloned()
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, kind: &str, chain: &[&str]) -> StoryNode {
        StoryNode {
            id: id.into(),
            kind: Some(kind.into()),
            chain: chain.iter().map(|s| s.to_string()).collect(),
            side: false,
        }
    }

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn solo_leveling_shape_keeps_the_sequel_chain_and_drops_recap_special_and_promo() {
        // 51321 промо «Эхо» (other), 52299 сезон 1, 58224 спешл-пересказ, 59841 фильм-пересказ, 58567 сезон 2, 64546 фильм-продолжение
        let nodes = vec![
            node("51321", "pv", &[]),
            node("52299", "tv", &["58567"]),
            node("58224", "tv_special", &[]),
            node("59841", "movie", &[]),
            node("58567", "tv", &["52299", "64546"]),
            node("64546", "movie", &["58567"]),
        ];
        let order = ids(&["51321", "52299", "58224", "59841", "58567", "64546"]);
        assert_eq!(
            main_story(&nodes, &order),
            Some(ids(&["52299", "58567", "64546"]))
        );
    }

    #[test]
    fn the_chain_runs_through_a_special_between_seasons_but_the_special_stays_aside() {
        let nodes = vec![
            node("1", "tv", &["2"]),
            node("2", "tv_special", &["3"]),
            node("3", "tv", &[]),
            node("4", "ova", &[]),
        ];
        assert_eq!(
            main_story(&nodes, &ids(&["1", "2", "3", "4"])),
            Some(ids(&["1", "3"]))
        );
        // связь названа только с одной стороны: цепочка всё равно соединяется
        let one_sided = vec![node("1", "tv", &[]), node("3", "tv", &["1"])];
        assert_eq!(
            main_story(&one_sided, &ids(&["1", "3"])),
            Some(ids(&["1", "3"]))
        );
    }

    #[test]
    fn a_node_that_the_source_calls_subordinate_is_not_main_even_inside_the_chain() {
        // AniList: фильм-пересказ назван предысторией второго сезона (в цепочке), но сам помечен `PARENT` — он дочерний к первому сезону
        let mut recap = node("184694", "MOVIE", &["176496"]);
        recap.side = true;
        let nodes = vec![
            node("151807", "TV", &["176496"]),
            recap,
            node("176496", "TV", &["151807", "184694"]),
        ];
        assert_eq!(
            main_story(&nodes, &ids(&["151807", "184694", "176496"])),
            Some(ids(&["151807", "176496"]))
        );
    }

    #[test]
    fn a_franchise_of_movies_starts_from_the_first_movie_and_none_means_unknown() {
        let movies = vec![
            node("1", "movie", &["2"]),
            node("2", "MOVIE", &[]),
            node("3", "special", &[]),
        ];
        assert_eq!(
            main_story(&movies, &ids(&["1", "2", "3"])),
            Some(ids(&["1", "2"]))
        );
        // ни сериала, ни фильма: основная история не определилась
        let none = vec![node("1", "ova", &[]), node("2", "special", &[])];
        assert_eq!(main_story(&none, &ids(&["1", "2"])), None);
        assert_eq!(main_story(&[], &[]), None);
    }

    #[test]
    fn kind_rule_accepts_tv_and_movie_in_any_case_only() {
        for k in ["tv", "TV", "movie", "MOVIE"] {
            assert!(is_main_kind(Some(k)), "{k}");
        }
        for k in [
            "tv_special",
            "TV_SHORT",
            "ova",
            "ona",
            "special",
            "music",
            "pv",
            "cm",
        ] {
            assert!(!is_main_kind(Some(k)), "{k}");
        }
        assert!(!is_main_kind(None));
    }
}
