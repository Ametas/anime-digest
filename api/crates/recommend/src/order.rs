//! Порядок выдачи подбора: интерес (сходство с франшизами дневника, `similar`), малая надбавка за оценки похожих франшиз (только когда их проверка на новых
//! франшизах это позволила) и ограниченный бонус качества каталога. Здесь же «почему подходит» по характерным для истории признакам. Чистые функции без БД:
//! кандидата читает `browse`, модель строит `similar`.

use std::collections::HashSet;

use anime_providers::MediaType;
use serde::Serialize;
use sqlx::FromRow;
use utoipa::ToSchema;

use super::similar::{Assessment, Model, genre_feature};
use super::taste::TitleSignal;
use anime_core::vocab::{self, feature_key, level_feature, split_feature};

/// Вес надбавки за оценки похожих франшиз (она уже умножена на доверие, поэтому реальный вклад обычно меньше).
const SATISFACTION_WEIGHT: f64 = 0.20;
/// Вес качества каталога: выбирать между подходящими, а не определять сам круг поиска.
const QUALITY_WEIGHT: f64 = 0.12;
/// Вес популярности (перцентиль числа участников по всему каталогу): людям привычнее смотреть то, что смотрят другие, и одно сходство без этого уступало даже порядку
/// по популярности. Выбран по офлайн-оценке на дневнике владельца: 0,30 лучше всего находит средние по известности франшизы, дальше растёт только доля хитов.
pub const POPULARITY_WEIGHT: f64 = 0.30;
/// Штраф за каждую единицу интереса ниже порога ниши: тайтл вне вкусовой области уходит вниз выдачи, но не пропадает совсем.
pub const NICHE_PENALTY: f64 = 2.0;

/// Веса сигналов порядка в разделе.
#[derive(Debug, Clone, Copy)]
pub struct Weights {
    pub popularity: f64,
    pub co_watch: f64,
    /// Надбавка первоисточнику аниме из дневника (`originals`).
    pub original: f64,
    /// С какого числа историй в разделе учитывается вкус: по нескольким тайтлам без тегов он скорее мешает.
    pub min_history: usize,
}

impl Weights {
    /// Записи, по которым строится вкус: вся история или ничего, пока её мало.
    pub fn taste<'a>(&self, titles: &'a [TitleSignal]) -> &'a [TitleSignal] {
        let stories: HashSet<i64> = titles
            .iter()
            .map(|t| crate::co_watch::key_of(t.franchise, t.title_id))
            .collect();
        if stories.len() >= self.min_history {
            titles
        } else {
            &[]
        }
    }

    /// Аниме — по оценке на дневнике владельца. Манга — по спискам 60 читателей: разметки тегами у неё нет, одни жанры вкус почти не различают, поэтому
    /// популярность и «похожие» весят больше (`docs/manga/recommendations.md`).
    pub const fn of(media: MediaType) -> Self {
        match media {
            MediaType::Anime => Self {
                popularity: POPULARITY_WEIGHT,
                co_watch: crate::co_watch::WEIGHT,
                original: 0.0,
                min_history: 0,
            },
            MediaType::Manga => Self {
                popularity: 1.0,
                co_watch: 1.0,
                original: 0.25,
                min_history: 10,
            },
        }
    }
}

/// Сглаживание оценки каталога: сколько «средних голосов» добавляется к числу участников, и среднее каталога.
const QUALITY_PRIOR: f64 = 300.0;
const QUALITY_MEAN: f64 = 7.0;
/// Отторжение: чем ближе кандидат к скрытому кнопкой «Не интересно» тайтлу (косинус признаков), тем ниже он в выдаче; ниже порога сходства штрафа нет.
const DISMISS_WEIGHT: f64 = 0.3;
const DISMISS_FLOOR: f64 = 0.3;
/// Сколько совпавших характерных жанров и тегов показываем.
const MATCHED_GENRES: usize = 3;
const MATCHED_TAGS: usize = 3;

/// Характерный для истории тег кандидата. У тегов-уровней `bucket` — `low` (0–1) или `high` (2–3): клиент подписывает её сам.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MatchedTag {
    pub key: String,
    pub ru: String,
    pub bucket: Option<String>,
}

#[derive(FromRow)]
pub struct Candidate {
    pub id: i64,
    pub score: Option<f64>,
    pub members: i32,
    pub genre_ids: Vec<i64>,
    pub genre_names: Vec<String>,
    /// Теги тайтла (текущая разметка) и их уровни: параллельные массивы, у флагов уровень пуст.
    pub tag_keys: Vec<String>,
    pub tag_levels: Vec<Option<i16>>,
    /// Франшиза каталога; у тайтла без франшизы — `None`.
    pub franchise: Option<i64>,
    /// Перцентиль популярности среди всех видимых тайтлов каталога, 0…1 (заполняет `pool::Popularity`; в запрос не входит).
    #[sqlx(skip)]
    pub popularity: f64,
}

/// Признаки кандидата по тегам (`vocab::feature_key`): флаг — ключ, уровень — ключ с корзиной.
fn tag_features_of(c: &Candidate) -> impl Iterator<Item = String> + '_ {
    c.tag_keys
        .iter()
        .zip(&c.tag_levels)
        .map(|(tag, level)| feature_key(tag, *level))
}

/// Порядковые признаки точных уровней кандидата (`vocab::level_feature`): по ним сходство видит, что уровни 2 и 3 ближе, чем 0 и 3.
fn level_features_of(c: &Candidate) -> impl Iterator<Item = String> + '_ {
    c.tag_keys
        .iter()
        .zip(&c.tag_levels)
        .filter_map(|(tag, level)| level.map(|l| level_feature(tag, l)))
}

/// Все признаки кандидата для сходства: жанры (дублирующие теги сведены к ним), теги и порядковые уровни.
pub fn features_of(c: &Candidate) -> Vec<String> {
    c.genre_ids
        .iter()
        .zip(&c.genre_names)
        .map(|(id, name)| genre_feature(*id, name))
        .chain(tag_features_of(c))
        .chain(level_features_of(c))
        .collect()
}

/// Качество каталога 0…1: оценка, сглаженная числом участников (мало участников — оценка ближе к среднему каталога), в границах 6…9.
/// Число участников — приближение числа голосов: другого счётчика в каталоге нет.
pub fn quality(c: &Candidate) -> f64 {
    let raw = c.score.map_or(QUALITY_MEAN, |s| {
        (f64::from(c.members) * s + QUALITY_PRIOR * QUALITY_MEAN)
            / (f64::from(c.members) + QUALITY_PRIOR)
    });
    ((raw - 6.0) / 3.0).clamp(0.0, 1.0)
}

/// Итоговая оценка порядка. Интерес даёт основу (0…1), популярность, качество каталога и надбавка за оценки только двигают внутри уже подходящего, а ниша держит остальное внизу.
pub fn rank(a: &Assessment, c: &Candidate) -> f64 {
    rank_with(a, c, POPULARITY_WEIGHT)
}

/// То же с другим весом популярности (офлайн-оценка сравнивает веса).
pub fn rank_with(a: &Assessment, c: &Candidate, popularity_weight: f64) -> f64 {
    a.interest
        + SATISFACTION_WEIGHT * a.satisfaction
        + QUALITY_WEIGHT * (quality(c) - 0.5)
        + popularity_weight * c.popularity
        - NICHE_PENALTY * a.below_niche
}

/// Штраф за сходство `max_similarity` (0…1) с самым близким из скрытых пользователем тайтлов.
pub fn dismissed_penalty(max_similarity: f64) -> f64 {
    DISMISS_WEIGHT * ((max_similarity - DISMISS_FLOOR) / (1.0 - DISMISS_FLOOR)).clamp(0.0, 1.0)
}

/// Характерные для истории жанры кандидата для «почему подходит», самые сильные первыми.
pub fn matched_genres(m: &Model, c: &Candidate) -> Vec<String> {
    let mut found: Vec<(f64, &String)> = c
        .genre_ids
        .iter()
        .zip(&c.genre_names)
        .filter_map(|(id, name)| {
            let score = m.typical_score(&genre_feature(*id, name));
            (score > 0.0).then_some((score, name))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found
        .into_iter()
        .take(MATCHED_GENRES)
        .map(|(_, n)| n.clone())
        .collect()
}

/// Характерные для истории теги кандидата для «почему подходит», самые сильные первыми.
pub fn matched_tags(m: &Model, c: &Candidate) -> Vec<MatchedTag> {
    let mut found: Vec<(f64, String)> = tag_features_of(c)
        .filter_map(|f| {
            let score = m.typical_score(&f);
            (score > 0.0).then_some((score, f))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    found
        .into_iter()
        .take(MATCHED_TAGS)
        .filter_map(|(_, feature)| {
            let (key, bucket) = split_feature(&feature);
            let def = vocab::find(key)?;
            Some(MatchedTag {
                key: key.to_string(),
                ru: def.ru.to_string(),
                bucket: bucket.map(str::to_string),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(score: Option<f64>, members: i32) -> Candidate {
        Candidate {
            id: 1,
            score,
            members,
            genre_ids: vec![],
            genre_names: vec![],
            tag_keys: vec![],
            tag_levels: vec![],
            franchise: None,
            popularity: 0.0,
        }
    }

    fn assessment(interest: f64, below: f64, satisfaction: f64) -> Assessment {
        Assessment {
            interest,
            below_niche: below,
            satisfaction,
            similar_to: vec![],
        }
    }

    #[test]
    fn interest_leads_and_catalog_quality_only_moves_within_the_niche() {
        // чуть более близкий по интересу тайтл со средней оценкой обгоняет «легенду» дальше от истории
        let near = rank(&assessment(0.62, 0.0, 0.0), &cand(Some(7.4), 20_000));
        let legend = rank(&assessment(0.55, 0.0, 0.0), &cand(Some(9.3), 900_000));
        assert!(near > legend, "{near} <= {legend}");
        // при равном интересе решает качество
        assert!(
            rank(&assessment(0.6, 0.0, 0.0), &cand(Some(9.0), 100_000))
                > rank(&assessment(0.6, 0.0, 0.0), &cand(Some(7.0), 100_000))
        );
    }

    #[test]
    fn a_title_outside_the_niche_sinks_below_every_title_inside_it() {
        let outside = rank(&assessment(0.2, 0.15, 0.0), &cand(Some(9.5), 1_000_000));
        let inside_weak = rank(&assessment(0.45, 0.0, 0.0), &cand(Some(6.0), 1_000));
        assert!(inside_weak > outside, "{inside_weak} <= {outside}");
    }

    #[test]
    fn quality_is_smoothed_by_the_number_of_members() {
        let few = quality(&cand(Some(9.5), 20));
        let many = quality(&cand(Some(9.0), 200_000));
        assert!(
            many > few,
            "оценка 9,5 от двадцати участников не выше 9,0 от двухсот тысяч: {few} {many}"
        );
        assert_eq!(
            quality(&cand(None, 0)),
            (QUALITY_MEAN - 6.0) / 3.0,
            "без оценки — средняя"
        );
    }

    #[test]
    fn the_penalty_for_a_dismissed_lookalike_grows_with_similarity_and_is_bounded() {
        assert_eq!(
            dismissed_penalty(0.2),
            0.0,
            "далёкое скрытому не штрафуется"
        );
        assert!(dismissed_penalty(0.65) > dismissed_penalty(0.5));
        assert!((dismissed_penalty(1.0) - DISMISS_WEIGHT).abs() < 1e-9);
        assert!(
            dismissed_penalty(1.0) < NICHE_PENALTY,
            "скрытое не бьёт сильнее, чем выход из ниши"
        );
    }

    #[test]
    fn popularity_breaks_ties_between_equally_similar_titles_but_does_not_beat_a_clear_interest_lead()
     {
        let popular = Candidate {
            popularity: 0.95,
            ..cand(Some(7.0), 1000)
        };
        let quiet = Candidate {
            popularity: 0.20,
            ..cand(Some(7.0), 1000)
        };
        let a = assessment(0.5, 0.0, 0.0);
        assert!(rank(&a, &popular) > rank(&a, &quiet));
        assert!((rank(&a, &popular) - rank(&a, &quiet) - POPULARITY_WEIGHT * 0.75).abs() < 1e-9);
        // заметно более близкий по интересу тайтл остаётся выше самого популярного
        assert!(
            rank(&assessment(0.8, 0.0, 0.0), &quiet) > rank(&assessment(0.5, 0.0, 0.0), &popular)
        );
        assert!(rank_with(&a, &popular, 0.0) < rank(&a, &popular));
    }

    #[test]
    fn satisfaction_adds_a_small_signed_shift() {
        let base = rank(&assessment(0.5, 0.0, 0.0), &cand(Some(7.0), 1000));
        assert!(rank(&assessment(0.5, 0.0, 0.8), &cand(Some(7.0), 1000)) > base);
        assert!(rank(&assessment(0.5, 0.0, -0.8), &cand(Some(7.0), 1000)) < base);
        assert!(
            (rank(&assessment(0.5, 0.0, 1.0), &cand(Some(7.0), 1000)) - base - SATISFACTION_WEIGHT)
                .abs()
                < 1e-9
        );
    }
}
