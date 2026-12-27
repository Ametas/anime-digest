//! Рейтинг подбора: какие тайтлы и в каком порядке показать человеку в рамках фильтров, без карточек. Считается дорого (две тысячи кандидатов и признаки
//! всего каталога), поэтому живёт в `cache`, а страницы любого размера нарезает из него `browse::page`.

use std::collections::HashMap;

use sqlx::PgPool;

use anime_core::vocab::VOCAB_VERSION;

use super::{
    browse::{MAX_LIMIT, MAX_OFFSET, Tag},
    co_watch::{self, CoWatch, Signal, key_of},
    diversity::diversify,
    filters::{Filters, MAX_CANDIDATES},
    mood::{self, Mood},
    order::{
        Candidate, MatchedTag, Weights, dismissed_penalty, features_of, matched_genres,
        matched_tags, rank_with,
    },
    originals::Originals,
    pool::{Popularity, candidates, dismissed, untagged_hidden},
    rules::{self, Decision, HideReason, Label, Options, Verdict},
    similar::{self, Item, Model, Space},
    taste::{self, TasteProfile},
};
use crate::{error::ApiError, services::providers::MediaType};

/// Сколько кандидатов проверяем правилами за один запрос к БД.
const EVAL_CHUNK: usize = 500;
/// Бонус продолжения в итоговом порядке (веса вкуса и качества — в `order`).
const SEQUEL_BONUS: f64 = 0.5;
/// С какого нормированного сигнала «с этим смотрят» (0…1) карточка объясняется им: слабый сигнал почти не двигает порядок.
const EXPLAIN_CO_WATCH: f64 = 0.25;

/// Сколько верхних мест рейтинга хранить. Почти всем хватает первых страниц; глубже листают редко, и память под это держим только тогда.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    Top,
    Full,
}

impl Depth {
    /// Глубина, в которую помещается страница.
    pub fn of(limit: i64, offset: i64) -> Self {
        if limit + offset <= Self::Top.places() as i64 {
            Self::Top
        } else {
            Self::Full
        }
    }

    pub const fn places(self) -> usize {
        match self {
            Self::Top => 60,
            Self::Full => (MAX_OFFSET + MAX_LIMIT) as usize,
        }
    }
}

/// Место в рейтинге: тайтл, пометка и объяснение, которое не меняется, пока не изменились дневник и фильтры.
#[derive(Debug, Clone)]
pub struct Ranked {
    pub id: i64,
    pub tag: Tag,
    pub after: Option<i64>,
    pub in_progress: bool,
    pub approximate: bool,
    pub genres: Vec<String>,
    pub matched_genres: Vec<String>,
    pub matched_tags: Vec<MatchedTag>,
    pub similar_to: Vec<String>,
    pub watched_with: Option<String>,
    pub original_of: Option<String>,
}

/// Верх рейтинга и сведения о пуле (смысл полей — в `browse::Recommendations`).
#[derive(Debug)]
pub struct Ranking {
    pub places: Vec<Ranked>,
    pub pool: i64,
    pub truncated: bool,
    pub profile_ready: bool,
    pub untagged_hidden: Option<i64>,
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

/// Рейтинг по дневнику и фильтрам (уже проверенным `Filters::validate`), верхние `depth` мест.
pub async fn rank(
    db: &PgPool,
    user_id: i64,
    filters: &Filters,
    opts: &Options,
    depth: Depth,
) -> Result<Ranking, ApiError> {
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
    let places = picks
        .into_iter()
        .take(depth.places())
        .map(|p| ranked(p, &by_id, &model))
        .collect();
    Ok(Ranking {
        places,
        pool,
        truncated,
        profile_ready: !known.is_empty() && !profile.genres.is_empty(),
        untagged_hidden: hidden,
    })
}

fn ranked(p: Pick, by_id: &HashMap<i64, &Candidate>, model: &Model) -> Ranked {
    let c = by_id.get(&p.id);
    Ranked {
        id: p.id,
        tag: p.tag,
        after: p.after,
        in_progress: p.in_progress,
        approximate: p.approximate,
        genres: c.map_or_else(Vec::new, |c| c.genre_names.clone()),
        matched_genres: c.map_or_else(Vec::new, |c| matched_genres(model, c)),
        matched_tags: c.map_or_else(Vec::new, |c| matched_tags(model, c)),
        similar_to: p.similar_to,
        watched_with: p.watched_with,
        original_of: p.original_of,
    }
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
