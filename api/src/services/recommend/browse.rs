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

use anime_core::vocab::VOCAB_VERSION;

use super::{
    co_watch::{self, CoWatch, Signal, key_of},
    diversity::diversify,
    mood::{self, Mood},
    order::{
        Candidate, MatchedTag, Weights, dismissed_penalty, features_of, matched_genres,
        matched_tags, rank_with,
    },
    originals::Originals,
    pool::{Popularity, candidates, dismissed, untagged_hidden},
    rules::{self, Decision, HideReason, Label, Options, Verdict},
    similar::{self, Item, Model, Space},
    tag_filters::{self, TagBadge},
    taste::{self, TasteProfile},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            brief::{TitleBrief, TitleBriefRow},
            personal,
        },
        providers::{MediaType, ProvidersConfig},
    },
};

/// Сколько кандидатов берём из каталога по фильтрам (лучшие по оценке); больше — выдача помечается `truncated`.
pub use super::filters::{Filters, MAX_CANDIDATES};
/// Сколько кандидатов проверяем правилами за один запрос к БД.
const EVAL_CHUNK: usize = 500;
pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 50;
pub const MAX_OFFSET: i64 = 500;

/// Бонус продолжения в итоговом порядке (веса вкуса и качества — в `order`).
const SEQUEL_BONUS: f64 = 0.5;
/// С какого нормированного сигнала «с этим смотрят» (0…1) карточка объясняется им: слабый сигнал почти не двигает порядок.
const EXPLAIN_CO_WATCH: f64 = 0.25;
/// Длина краткого сюжета, знаков.
const SYNOPSIS_CHARS: usize = 240;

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
#[derive(Debug, Clone, Serialize, ToSchema)]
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
    /// Любимые тайтлы вашего дневника, на которые он больше всего похож (по жанрам и редким тегам); пусто, если похожих нет.
    pub similar_to: Vec<String>,
    /// Из его тегов любимые у пользователя (по его оценкам), самые весомые первыми.
    pub matched_tags: Vec<MatchedTag>,
    /// «С этим смотрят»: тайтл вашего дневника, вместе с которым его чаще смотрят на Shikimori (если этот сигнал заметно поднял карточку).
    pub watched_with: Option<String>,
    /// Манга: аниме вашего дневника с той же историей (обычно экранизация).
    pub original_of: Option<String>,
    /// Краткий сюжет из каталога.
    pub synopsis: Option<String>,
    /// Решение опиралось на догадку по виду тайтла (у части франшизы признак «побочная» ещё неизвестен).
    pub approximate: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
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
    similar_to: Vec<String>,
    watched_with: Option<String>,
    original_of: Option<String>,
    franchise: Option<i64>,
    item: Item,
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
    let media = filters.media;
    let weights = Weights::of(media);
    let profile: TasteProfile = taste::load_of(db, user_id, &[media], VOCAB_VERSION).await?;
    let originals = match media {
        MediaType::Anime => Originals::default(),
        MediaType::Manga => Originals::load(db, &taste::load(db, user_id).await?.titles).await?,
    };
    let hidden = if filters.tags.is_empty() {
        None
    } else {
        Some(untagged_hidden(db, user_id, filters).await?)
    };
    let mut space: Space = similar::load_space(db, media).await?;
    let known = weights.taste(&profile.titles);
    let model = Model::build(&mut space, known);
    let rejected: Vec<Item> = dismissed(db, user_id, media)
        .await?
        .iter()
        .map(|c| space.candidate(features_of(c)))
        .collect();
    let mut cands = candidates(db, user_id, filters).await?;
    Popularity::load(db, media).await?.apply(&mut cands);
    let truncated = cands.len() as i64 > MAX_CANDIDATES;
    cands.truncate(MAX_CANDIDATES as usize);
    let by_id: HashMap<i64, &Candidate> = cands.iter().map(|c| (c.id, c)).collect();

    let history: Vec<_> = profile
        .titles
        .iter()
        .chain(&originals.history)
        .cloned()
        .collect();
    let ids: Vec<i64> = history.iter().map(|t| t.title_id).collect();
    let co_watch = CoWatch::load(db, &ids).await?.signals(&history);
    let taste = Taste {
        model: &model,
        rejected: &rejected,
        co_watch: &co_watch,
        originals: &originals,
        weights,
        moods: &filters.moods,
    };
    let picks = score(db, user_id, opts, &cands, &mut space, &taste).await?;
    let picks = diversify(
        picks,
        |p| p.rank,
        // одна запись на франшизу — только среди нового; продолжения, приквелы и побочные истории франшиз дневника показываются как есть
        |p| {
            matches!(p.tag, Tag::Fresh | Tag::InPlans)
                .then_some(p.franchise)
                .flatten()
        },
        |p| p.id,
        |a, b| Space::similarity(&a.item, &b.item),
    );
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
            profile_ready: !known.is_empty() && !profile.genres.is_empty(),
            untagged_hidden: hidden,
        });
    }
    let items = page_items(db, cfg, user_id, page, &by_id, &model).await?;
    Ok(Recommendations {
        items,
        pool,
        offset,
        truncated,
        profile_ready: !known.is_empty() && !profile.genres.is_empty(),
        untagged_hidden: hidden,
    })
}

/// Вкус пользователя для порядка: модель по истории, скрытое кнопкой «Не интересно», сигналы «с этим смотрят» по ключам франшиз и выбранное настроение.
struct Taste<'a> {
    model: &'a Model,
    rejected: &'a [Item],
    co_watch: &'a HashMap<i64, Signal>,
    originals: &'a Originals,
    weights: Weights,
    moods: &'a [Mood],
}

/// Кандидаты, которых правила дневника пускают в выдачу, с порядком по вкусу (плюс «с этим смотрят» и настроение, минус отторжение от скрытого, плюс бонус продолжения).
async fn score(
    db: &PgPool,
    user_id: i64,
    opts: &Options,
    cands: &[Candidate],
    space: &mut Space,
    taste: &Taste<'_>,
) -> Result<Vec<Pick>, ApiError> {
    let by_id: HashMap<i64, &Candidate> = cands.iter().map(|c| (c.id, c)).collect();
    let keys: Vec<i64> = cands.iter().map(|c| key_of(c.franchise, c.id)).collect();
    let co: HashMap<i64, f64> = cands
        .iter()
        .map(|c| c.id)
        .zip(co_watch::normalized(taste.co_watch, &keys))
        .collect();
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
            let Some(c) = by_id.get(&id) else {
                continue;
            };
            let item = space.candidate(features_of(c));
            let a = taste.model.assess(&item, None);
            let signal = co.get(&id).copied().unwrap_or(0.0);
            let original = taste.originals.of(c.franchise);
            picks.push(Pick {
                id,
                rank: rank_with(&a, c, taste.weights.popularity)
                    + co_watch::bonus(signal, a.below_niche, taste.weights.co_watch)
                    + if original.is_some() {
                        taste.weights.original
                    } else {
                        0.0
                    }
                    + mood::bonus(c, taste.moods)
                    - dismissed_penalty(
                        taste
                            .rejected
                            .iter()
                            .map(|r| Space::similarity(&item, r))
                            .fold(0.0, f64::max),
                    )
                    + if tag == Tag::Sequel {
                        SEQUEL_BONUS
                    } else {
                        0.0
                    },
                tag,
                after,
                in_progress,
                approximate,
                similar_to: a.similar_to,
                watched_with: (signal >= EXPLAIN_CO_WATCH)
                    .then(|| taste.co_watch.get(&key_of(c.franchise, c.id)))
                    .flatten()
                    .map(|s| s.from.clone()),
                original_of: original.map(str::to_string),
                franchise: c.franchise,
                item,
            });
        }
    }
    Ok(picks)
}

/// Карточки страницы: краткие карточки тайтлов (и того, что продолжают), жанры, теги, объяснение, личные данные пользователя.
async fn page_items(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    page: Vec<Pick>,
    by_id: &HashMap<i64, &Candidate>,
    model: &Model,
) -> Result<Vec<Recommendation>, ApiError> {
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
    let page_ids: Vec<i64> = page.iter().map(|p| p.id).collect();
    let mut tags = tag_filters::badges(db, &page_ids).await?;
    let mut items = Vec::new();
    for p in page {
        let after = p.after.and_then(|a| loaded.get(&a).map(|t| t.0.clone()));
        let Some((title, description)) = loaded.remove(&p.id) else {
            continue;
        };
        let (genres, matched) = by_id.get(&p.id).map_or((Vec::new(), Vec::new()), |c| {
            (c.genre_names.clone(), matched_genres(model, c))
        });
        items.push(Recommendation {
            title,
            tag: p.tag,
            after,
            in_progress: p.in_progress,
            genres,
            matched_genres: matched,
            similar_to: p.similar_to,
            tags: tags.remove(&p.id).unwrap_or_default(),
            matched_tags: by_id
                .get(&p.id)
                .map_or_else(Vec::new, |c| matched_tags(model, c)),
            watched_with: p.watched_with,
            original_of: p.original_of,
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
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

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
