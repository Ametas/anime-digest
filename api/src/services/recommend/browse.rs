//! Подбор по каталогу без нейросети («бесплатный» вариант): кандидаты из каталога по жёстким фильтрам, порядок по профилю вкуса пользователя,
//! решение по каждому кандидату — правила `rules` (уже просмотренное, продолжения, приквелы, побочные истории, «в планах»).
//!
//! Что надёжно — фильтры по году, виду и жанрам каталога и правила по дневнику. Жанры у источников неполны и различаются, поэтому они только
//! мягкий признак порядка (вес жанра из профиля), а не доказательство «подходит»: после разметки каталога тегами (R10) порядок станет точнее.
//! Размер пула (сколько подходящего вообще есть) считается до выдачи, чтобы экран мог честно сказать «в этих рамках почти всё посмотрено».

use std::collections::HashMap;

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    rules::{self, Decision, HideReason, Label, Options, Verdict},
    tag_filters::{self, TagBadge, TagFilters},
    taste::{self, TasteProfile},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            brief::{TitleBrief, TitleBriefRow},
            personal,
        },
        providers::ProvidersConfig,
        tags::vocab::{self, VOCAB_VERSION, feature_key, split_feature},
    },
};

/// Сколько кандидатов берём из каталога по фильтрам (лучшие по оценке); больше — выдача помечается `truncated`.
pub const MAX_CANDIDATES: i64 = 2000;
/// Сколько кандидатов проверяем правилами за один запрос к БД.
const EVAL_CHUNK: usize = 500;
pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 50;
pub const MAX_OFFSET: i64 = 500;

/// Вес вкуса (среднее по жанрам тайтла), качества (оценка и популярность) и бонус продолжения в итоговом порядке.
const TASTE_WEIGHT: f64 = 1.0;
const QUALITY_WEIGHT: f64 = 0.35;
const SEQUEL_BONUS: f64 = 0.5;
/// Бонус популярности не больше этого значения (логарифм числа участников Shikimori, 100 тыс. участников — максимум).
const POPULARITY_MAX: f64 = 0.15;
/// Сколько совпавших любимых жанров показываем.
const MATCHED_GENRES: usize = 3;
/// Сколько совпавших любимых тегов показываем.
const MATCHED_TAGS: usize = 3;
/// Доля тегов во вкусе, когда у тайтла они есть (остальное — жанры). У неразмеченного тайтла вкус — только жанры, без штрафа за отсутствие тегов.
const TAG_SHARE: f64 = 0.5;
/// Длина краткого сюжета, знаков.
const SYNOPSIS_CHARS: usize = 240;

/// Жёсткие фильтры.
#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub year_from: Option<i32>,
    pub year_to: Option<i32>,
    /// Виды тайтла (`tv`, `movie`, `ova`…); пусто — любые.
    pub kinds: Vec<String>,
    /// Нужны все перечисленные жанры каталога; пусто — любые.
    pub genres: Vec<i64>,
    /// Фильтры по тегам каталога (R10).
    pub tags: TagFilters,
}

impl Filters {
    pub fn validate(&self) -> Result<(), ApiError> {
        if let (Some(a), Some(b)) = (self.year_from, self.year_to)
            && a > b
        {
            return Err(ApiError::invalid("year_from must not exceed year_to"));
        }
        let year_ok = |y: Option<i32>| y.is_none_or(|y| (1900..=2100).contains(&y));
        if !year_ok(self.year_from) || !year_ok(self.year_to) {
            return Err(ApiError::invalid("year must be 1900..2100"));
        }
        if self.kinds.len() > 12 || self.genres.len() > 8 {
            return Err(ApiError::invalid("too many kinds or genres"));
        }
        if self.kinds.iter().any(|k| {
            k.is_empty() || k.len() > 32 || !k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        }) {
            return Err(ApiError::invalid("invalid kind"));
        }
        self.tags.validate()?;
        Ok(())
    }
}

/// Пометка карточки.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    /// Новое для пользователя.
    Fresh,
    /// Уже в «планах».
    InPlans,
    /// Продолжение того, что пользователь смотрит или досмотрел.
    Sequel,
    /// Более ранняя часть основной истории («приквел»).
    Prequel,
    /// Побочная история (если включена в настройках).
    SideStory,
}

/// Рекомендованный тайтл. «Почему» отдаётся фактами (совпавшие жанры, оценка, продолжение чего), а текст собирает клиент через i18n.
#[derive(Debug, Serialize, ToSchema)]
pub struct Recommendation {
    pub title: TitleBrief,
    pub tag: Tag,
    /// Для продолжения: тайтл дневника, который он продолжает.
    pub after: Option<TitleBrief>,
    /// Для продолжения: предыдущая часть ещё смотрится или отложена.
    pub in_progress: bool,
    /// Жанры тайтла.
    pub genres: Vec<String>,
    /// Из них любимые у пользователя (по его оценкам), самые весомые первыми.
    pub matched_genres: Vec<String>,
    /// Теги каталога (R10): флаги и заметные уровни; пусто, если тайтл ещё не размечен.
    pub tags: Vec<TagBadge>,
    /// Из его тегов любимые у пользователя (по его оценкам), самые весомые первыми.
    pub matched_tags: Vec<MatchedTag>,
    /// Краткий сюжет из каталога.
    pub synopsis: Option<String>,
    /// Решение опиралось на догадку по виду тайтла (у части франшизы признак «побочная» ещё неизвестен).
    pub approximate: bool,
}

/// Любимый тег пользователя, который есть у тайтла. У тегов-уровней `bucket` — `low` (0–1) или `high` (2–3): клиент подписывает её сам.
#[derive(Debug, Serialize, ToSchema)]
pub struct MatchedTag {
    pub key: String,
    pub ru: String,
    pub bucket: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Recommendations {
    pub items: Vec<Recommendation>,
    /// Сколько подходящего вообще есть в рамках фильтров (после правил дневника): размер пула.
    pub pool: i64,
    pub offset: i64,
    /// Пул считан не весь: в каталоге по фильтрам больше `MAX_CANDIDATES` тайтлов (берутся лучшие по оценке).
    pub truncated: bool,
    /// Есть ли у пользователя профиль вкуса (оценки и жанры); без него порядок только по оценке и популярности.
    pub profile_ready: bool,
    /// Задан фильтр по тегам: сколько тайтлов в остальных рамках не показано из-за отсутствия разметки (`null` — фильтра по тегам нет).
    pub untagged_hidden: Option<i64>,
}

#[derive(FromRow)]
struct Candidate {
    id: i64,
    score: Option<f64>,
    members: i32,
    genre_ids: Vec<i64>,
    genre_names: Vec<String>,
    /// Теги тайтла (текущая разметка) и их уровни: параллельные массивы, у флагов уровень пуст.
    tag_keys: Vec<String>,
    tag_levels: Vec<Option<i16>>,
}

/// Условия кандидата, общие у выборки и у счёта неразмеченных (тайтл — `t`; параметры `$1`–`$5`): видимость, ещё не смотрел, год, вид, жанры.
macro_rules! base_filters {
    () => {
        concat!(
            visible!("t"),
            "
           and not exists (select 1 from diary.entries e where e.user_id = $1 and e.title_id = t.id and e.status <> 'planned')
           and ($2::int is null or extract(year from t.aired_on) >= $2)
           and ($3::int is null or extract(year from t.aired_on) <= $3)
           and (cardinality($4::text[]) = 0 or t.kind = any($4))
           and (cardinality($5::bigint[]) = 0 or
                (select count(distinct x.genre_id) from catalog.title_genres x where x.title_id = t.id and x.genre_id = any($5)) = cardinality($5))"
        )
    };
}

async fn candidates(db: &PgPool, user_id: i64, f: &Filters) -> Result<Vec<Candidate>, ApiError> {
    let (level_tags, level_min, level_max) = f.tags.level_arrays();
    Ok(sqlx::query_as(concat!(
        "select t.id, t.score::float8 as score, t.members,
                coalesce(array_agg(g.id order by g.id) filter (where g.id is not null), '{}') as genre_ids,
                coalesce(array_agg(g.name_ru order by g.id) filter (where g.id is not null), '{}') as genre_names,
                coalesce((select array_agg(c.tag order by c.tag) from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = $12), '{}') as tag_keys,
                coalesce((select array_agg(c.level order by c.tag) from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = $12), '{}') as tag_levels
         from catalog.titles t
         left join catalog.title_genres tg on tg.title_id = t.id
         left join catalog.genres g on g.id = tg.genre_id and not g.is_adult
         where ",
        base_filters!(),
        tag_filters::tag_sql!(),
        "
         group by t.id
         order by t.score desc nulls last, t.members desc, t.id
         limit $6"
    ))
    .bind(user_id)
    .bind(f.year_from)
    .bind(f.year_to)
    .bind(&f.kinds)
    .bind(&f.genres)
    .bind(MAX_CANDIDATES + 1)
    .bind(&f.tags.with)
    .bind(&f.tags.without)
    .bind(&level_tags)
    .bind(&level_min)
    .bind(&level_max)
    .bind(VOCAB_VERSION)
    .fetch_all(db)
    .await?)
}

/// Сколько тайтлов подошло бы под остальные фильтры, но не показано, потому что без тегов фильтр по ним не применить.
async fn untagged_hidden(db: &PgPool, user_id: i64, f: &Filters) -> Result<i64, ApiError> {
    Ok(sqlx::query_scalar(concat!(
        "select count(*) from catalog.titles t where ",
        base_filters!(),
        " and not exists (select 1 from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = $6)"
    ))
    .bind(user_id)
    .bind(f.year_from)
    .bind(f.year_to)
    .bind(&f.kinds)
    .bind(&f.genres)
    .bind(VOCAB_VERSION)
    .fetch_one(db)
    .await?)
}

/// Признаки кандидата по тегам (`vocab::feature_key`): флаг — ключ, уровень — ключ с корзиной.
fn tag_features_of(c: &Candidate) -> impl Iterator<Item = String> + '_ {
    c.tag_keys
        .iter()
        .zip(&c.tag_levels)
        .map(|(tag, level)| feature_key(tag, *level))
}

/// Среднее весов известных признаков; `None`, если ни один не известен профилю.
fn mean_weight(weights: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    let known: Vec<f64> = weights.flatten().collect();
    (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
}

/// Итоговая оценка порядка: вкус и качество (оценка и популярность). Вкус — среднее веса жанров тайтла (неизвестные жанры дают ноль), а у размеченного
/// тайтла — смесь со средним веса его тегов, которые профиль знает (`TAG_SHARE`): жанры у источников неполны, теги закрывают этот пробел. Нет известных
/// тегов — вкус только по жанрам, без штрафа за отсутствие разметки.
fn rank(weights: &HashMap<i64, f64>, tags: &HashMap<String, f64>, c: &Candidate) -> f64 {
    let genre_taste = if c.genre_ids.is_empty() {
        0.0
    } else {
        c.genre_ids
            .iter()
            .map(|g| weights.get(g).copied().unwrap_or(0.0))
            .sum::<f64>()
            / c.genre_ids.len() as f64
    };
    let taste = match mean_weight(tag_features_of(c).map(|f| tags.get(&f).copied())) {
        Some(tag_taste) => (1.0 - TAG_SHARE) * genre_taste + TAG_SHARE * tag_taste,
        None => genre_taste,
    };
    let quality = c.score.map_or(0.0, |s| ((s - 7.0) / 3.0).clamp(-1.0, 1.0));
    let popularity = ((f64::from(c.members) + 1.0).log10() / 5.0).clamp(0.0, 1.0) * POPULARITY_MAX;
    TASTE_WEIGHT * taste + QUALITY_WEIGHT * quality + popularity
}

/// Любимые теги кандидата для «почему подходит»: положительный вес профиля, самые весомые первыми.
fn matched_tags(love: &HashMap<String, f64>, c: &Candidate) -> Vec<MatchedTag> {
    let mut m: Vec<(f64, String)> = tag_features_of(c)
        .filter_map(|f| love.get(&f).map(|w| (*w, f)))
        .collect();
    m.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    m.into_iter()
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

/// Краткий сюжет: первые предложения до `SYNOPSIS_CHARS` знаков, без переводов строк. Пусто — `None`.
pub fn synopsis(text: &str) -> Option<String> {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return None;
    }
    if flat.chars().count() <= SYNOPSIS_CHARS {
        return Some(flat);
    }
    let cut: String = flat.chars().take(SYNOPSIS_CHARS).collect();
    // режем по концу предложения, если оно не слишком далеко от края, иначе по слову с многоточием
    if let Some(end) = cut.rfind(['.', '!', '?'])
        && end >= SYNOPSIS_CHARS / 2
    {
        return Some(cut[..=end].to_string());
    }
    let word_end = cut.rfind(' ').unwrap_or(cut.len());
    Some(format!(
        "{}…",
        cut[..word_end].trim_end_matches([',', ';', ':', '-', ' '])
    ))
}

fn tag_of(label: Label) -> (Tag, Option<i64>, bool) {
    match label {
        Label::Fresh => (Tag::Fresh, None, false),
        Label::Planned => (Tag::InPlans, None, false),
        Label::Sequel { after, in_progress } => (Tag::Sequel, Some(after), in_progress),
        Label::Prequel => (Tag::Prequel, None, false),
        Label::SideStory => (Tag::SideStory, None, false),
    }
}

/// Одна карточка выдачи до загрузки карточек тайтлов.
struct Pick {
    id: i64,
    rank: f64,
    tag: Tag,
    after: Option<i64>,
    in_progress: bool,
    approximate: bool,
}

#[derive(FromRow)]
struct PageRow {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    description: Option<String>,
}

/// Подбор: страница выдачи и размер пула. `limit` 1..=[`MAX_LIMIT`], `offset` 0..=[`MAX_OFFSET`].
pub async fn recommend(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    filters: &Filters,
    opts: &Options,
    limit: i64,
    offset: i64,
) -> Result<Recommendations, ApiError> {
    filters.validate()?;
    if !(1..=MAX_LIMIT).contains(&limit) || !(0..=MAX_OFFSET).contains(&offset) {
        return Err(ApiError::invalid(format!(
            "limit must be 1..{MAX_LIMIT} and offset 0..{MAX_OFFSET}"
        )));
    }
    let profile: TasteProfile = taste::load(db, user_id).await?;
    let hidden = if filters.tags.is_empty() {
        None
    } else {
        Some(untagged_hidden(db, user_id, filters).await?)
    };
    let weights: HashMap<i64, f64> = profile.genres.iter().map(|g| (g.id, g.weight)).collect();
    let tag_weights: HashMap<String, f64> = profile
        .tags
        .iter()
        .map(|t| (t.key.clone(), t.weight))
        .collect();
    let mut cands = candidates(db, user_id, filters).await?;
    let truncated = cands.len() as i64 > MAX_CANDIDATES;
    cands.truncate(MAX_CANDIDATES as usize);
    let by_id: HashMap<i64, &Candidate> = cands.iter().map(|c| (c.id, c)).collect();

    let mut picks: Vec<Pick> = Vec::new();
    for chunk in cands.chunks(EVAL_CHUNK) {
        let ids: Vec<i64> = chunk.iter().map(|c| c.id).collect();
        for (
            id,
            Decision {
                verdict,
                approximate,
            },
        ) in rules::evaluate(db, user_id, &ids, opts).await?
        {
            let Verdict::Show(label) = verdict else {
                // скрытые правилами в выдачу не идут; причины нужны только тестам и будущей статистике
                let _: Option<HideReason> = match verdict {
                    Verdict::Hide(r) => Some(r),
                    Verdict::Show(_) => None,
                };
                continue;
            };
            let (tag, after, in_progress) = tag_of(label);
            let base = by_id
                .get(&id)
                .map_or(0.0, |c| rank(&weights, &tag_weights, c));
            picks.push(Pick {
                id,
                rank: base
                    + if tag == Tag::Sequel {
                        SEQUEL_BONUS
                    } else {
                        0.0
                    },
                tag,
                after,
                in_progress,
                approximate,
            });
        }
    }
    picks.sort_by(|a, b| b.rank.total_cmp(&a.rank).then(a.id.cmp(&b.id)));
    let pool = picks.len() as i64;
    let page: Vec<Pick> = picks
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .collect();
    if page.is_empty() {
        return Ok(Recommendations {
            items: Vec::new(),
            pool,
            offset,
            truncated,
            profile_ready: !profile.genres.is_empty(),
            untagged_hidden: hidden,
        });
    }
    let mut ids: Vec<i64> = page
        .iter()
        .flat_map(|p| std::iter::once(p.id).chain(p.after))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let rows: Vec<PageRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", t.description from catalog.titles t where t.id = any($1)"
    ))
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut loaded: HashMap<i64, (TitleBrief, Option<String>)> = rows
        .into_iter()
        .map(|r| (r.title.t_id, (r.title.into(), r.description)))
        .collect();
    let love_tags: HashMap<String, f64> = tag_weights
        .iter()
        .filter(|(_, w)| **w > 0.0)
        .map(|(k, w)| (k.clone(), *w))
        .collect();
    let love: HashMap<i64, f64> = weights
        .iter()
        .filter(|(_, w)| **w > 0.0)
        .map(|(g, w)| (*g, *w))
        .collect();
    let page_ids: Vec<i64> = page.iter().map(|p| p.id).collect();
    let mut tags = tag_filters::badges(db, &page_ids).await?;
    let mut items = Vec::new();
    for p in page {
        let after = p.after.and_then(|a| loaded.get(&a).map(|t| t.0.clone()));
        let Some((title, description)) = loaded.remove(&p.id) else {
            continue;
        };
        let (genres, matched) = by_id.get(&p.id).map_or((Vec::new(), Vec::new()), |c| {
            let mut m: Vec<(f64, &String)> = c
                .genre_ids
                .iter()
                .zip(&c.genre_names)
                .filter_map(|(g, n)| love.get(g).map(|w| (*w, n)))
                .collect();
            m.sort_by(|a, b| b.0.total_cmp(&a.0));
            (
                c.genre_names.clone(),
                m.into_iter()
                    .take(MATCHED_GENRES)
                    .map(|(_, n)| n.clone())
                    .collect(),
            )
        });
        items.push(Recommendation {
            title,
            tag: p.tag,
            after,
            in_progress: p.in_progress,
            genres,
            matched_genres: matched,
            tags: tags.remove(&p.id).unwrap_or_default(),
            matched_tags: by_id
                .get(&p.id)
                .map_or_else(Vec::new, |c| matched_tags(&love_tags, c)),
            synopsis: description.as_deref().and_then(synopsis),
            approximate: p.approximate,
        });
    }
    let mut briefs: Vec<&mut TitleBrief> = Vec::new();
    for i in &mut items {
        briefs.push(&mut i.title);
        if let Some(a) = i.after.as_mut() {
            briefs.push(a);
        }
    }
    personal::decorate_briefs(db, cfg, user_id, briefs).await?;
    Ok(Recommendations {
        items,
        pool,
        offset,
        truncated,
        profile_ready: !profile.genres.is_empty(),
        untagged_hidden: hidden,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(genres: &[i64], score: Option<f64>, members: i32) -> Candidate {
        Candidate {
            id: 1,
            score,
            members,
            genre_ids: genres.to_vec(),
            genre_names: genres.iter().map(|g| format!("g{g}")).collect(),
            tag_keys: Vec::new(),
            tag_levels: Vec::new(),
        }
    }

    fn tagged(mut c: Candidate, tags: &[(&str, Option<i16>)]) -> Candidate {
        c.tag_keys = tags.iter().map(|(t, _)| (*t).to_string()).collect();
        c.tag_levels = tags.iter().map(|(_, l)| *l).collect();
        c
    }

    #[test]
    fn a_loved_genre_lifts_a_title_and_a_disliked_one_sinks_it() {
        let w = HashMap::from([(1, 0.8), (2, -0.8)]);
        let loved = rank(&w, &HashMap::new(), &cand(&[1], Some(7.0), 1000));
        let neutral = rank(&w, &HashMap::new(), &cand(&[3], Some(7.0), 1000));
        let disliked = rank(&w, &HashMap::new(), &cand(&[2], Some(7.0), 1000));
        assert!(loved > neutral && neutral > disliked);
    }

    #[test]
    fn a_loved_tag_lifts_a_tagged_title_and_an_untagged_one_is_not_punished() {
        let genres = HashMap::new();
        let tags = HashMap::from([
            ("isekai".to_string(), 0.8),
            ("school".to_string(), -0.8),
            ("fanservice:high".to_string(), 0.6),
        ]);
        let base = || cand(&[], Some(7.0), 1000);
        let loved = rank(&genres, &tags, &tagged(base(), &[("isekai", None)]));
        let disliked = rank(&genres, &tags, &tagged(base(), &[("school", None)]));
        let untagged = rank(&genres, &tags, &base());
        assert!(loved > untagged && untagged > disliked);
        // уровень читается корзиной: высокий фансервис любим, низкий профилю неизвестен
        let high = rank(&genres, &tags, &tagged(base(), &[("fanservice", Some(3))]));
        let low = rank(&genres, &tags, &tagged(base(), &[("fanservice", Some(0))]));
        assert!(high > low);
        assert!(
            (low - untagged).abs() < 1e-9,
            "неизвестные профилю теги вкус не меняют"
        );
    }

    #[test]
    fn matched_tags_are_the_loved_ones_of_the_title_strongest_first() {
        let love = HashMap::from([
            ("isekai".to_string(), 0.4),
            ("fanservice:high".to_string(), 0.9),
        ]);
        let c = tagged(
            cand(&[], Some(7.0), 1000),
            &[("isekai", None), ("harem", None), ("fanservice", Some(3))],
        );
        let m = matched_tags(&love, &c);
        let got: Vec<(&str, Option<&str>)> = m
            .iter()
            .map(|t| (t.key.as_str(), t.bucket.as_deref()))
            .collect();
        assert_eq!(got, [("fanservice", Some("high")), ("isekai", None)]);
        assert_eq!(m[1].ru, "Исекай");
    }

    #[test]
    fn quality_breaks_ties_and_a_missing_score_is_neutral() {
        let w = HashMap::new();
        assert!(
            rank(&w, &HashMap::new(), &cand(&[], Some(9.0), 1000))
                > rank(&w, &HashMap::new(), &cand(&[], Some(6.0), 1000))
        );
        let none = rank(&w, &HashMap::new(), &cand(&[], None, 1000));
        assert!(rank(&w, &HashMap::new(), &cand(&[], Some(8.0), 1000)) > none);
    }

    #[test]
    fn popularity_is_a_small_bonus_only() {
        let w = HashMap::new();
        let big = rank(&w, &HashMap::new(), &cand(&[], Some(7.0), 1_000_000));
        let small = rank(&w, &HashMap::new(), &cand(&[], Some(7.0), 10));
        assert!(big > small && big - small <= POPULARITY_MAX + 1e-9);
    }

    #[test]
    fn the_synopsis_is_cut_at_a_sentence_or_a_word() {
        assert_eq!(synopsis("  "), None);
        assert_eq!(
            synopsis("Коротко.\n\nИ ещё.").as_deref(),
            Some("Коротко. И ещё.")
        );
        let long = format!(
            "{} Конец предложения. {}",
            "слово ".repeat(25),
            "хвост ".repeat(40)
        );
        let cut = synopsis(&long).unwrap();
        assert!(cut.chars().count() <= SYNOPSIS_CHARS + 1);
        assert!(cut.ends_with('.') || cut.ends_with('…'), "{cut}");
        let no_dot = "слово ".repeat(80);
        assert!(synopsis(&no_dot).unwrap().ends_with('…'));
    }

    #[test]
    fn filters_are_validated() {
        let ok = Filters {
            year_from: Some(2020),
            year_to: Some(2022),
            kinds: vec!["tv".into()],
            genres: vec![1],
            ..Filters::default()
        };
        assert!(ok.validate().is_ok());
        let backwards = Filters {
            year_from: Some(2023),
            year_to: Some(2020),
            ..Filters::default()
        };
        assert!(backwards.validate().is_err());
        let bad_kind = Filters {
            kinds: vec!["TV; drop".into()],
            ..Filters::default()
        };
        assert!(bad_kind.validate().is_err());
        let far = Filters {
            year_from: Some(1500),
            ..Filters::default()
        };
        assert!(far.validate().is_err());
    }
}
