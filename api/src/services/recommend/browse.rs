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
    order::MatchedTag,
    ranking::{Ranked, Ranking},
    tag_filters::{self, TagBadge},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            brief::{TitleBrief, TitleBriefRow},
            language, personal,
        },
        providers::ProvidersConfig,
    },
};

/// Сколько кандидатов берём из каталога по фильтрам (лучшие по оценке); больше — выдача помечается `truncated`.
pub use super::filters::{Filters, MAX_CANDIDATES};
pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 50;
pub const MAX_OFFSET: i64 = 500;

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

#[derive(FromRow)]
struct PageRow {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    description: Option<String>,
    visible: bool,
}

/// Проверка запроса до расчёта: фильтры, `limit` 1..=[`MAX_LIMIT`], `offset` 0..=[`MAX_OFFSET`].
pub fn validate(filters: &Filters, limit: i64, offset: i64) -> Result<(), ApiError> {
    filters.validate()?;
    if !(1..=MAX_LIMIT).contains(&limit) || !(0..=MAX_OFFSET).contains(&offset) {
        return Err(ApiError::invalid(format!(
            "limit must be 1..{MAX_LIMIT} and offset 0..{MAX_OFFSET}"
        )));
    }
    Ok(())
}

/// Страница рейтинга с карточками. Второе значение — все ли её тайтлы по-прежнему видимы: рейтинг мог быть посчитан до того, как тайтл скрыли.
pub async fn page(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    ranking: &Ranking,
    limit: i64,
    offset: i64,
) -> Result<(Recommendations, bool), ApiError> {
    let places = ranking.places.iter().skip(offset as usize);
    let places: Vec<&Ranked> = places.take(limit as usize).collect();
    let (items, visible) = if places.is_empty() {
        (Vec::new(), true)
    } else {
        page_items(db, cfg, user_id, places).await?
    };
    let page = Recommendations {
        items,
        pool: ranking.pool,
        offset,
        truncated: ranking.truncated,
        profile_ready: ranking.profile_ready,
        untagged_hidden: ranking.untagged_hidden,
    };
    Ok((page, visible))
}

/// Карточки страницы: краткие карточки тайтлов (и того, что продолжают), жанры, теги, объяснение, личные данные пользователя.
async fn page_items(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    page: Vec<&Ranked>,
) -> Result<(Vec<Recommendation>, bool), ApiError> {
    let mut ids: Vec<i64> = page
        .iter()
        .flat_map(|p| std::iter::once(p.id).chain(p.after))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let rows: Vec<PageRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", t.description, ",
        visible_any!("t"),
        " as visible from catalog.titles t where t.id = any($1)"
    ))
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let visible = rows.len() == ids.len() && rows.iter().all(|r| r.visible);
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
        items.push(Recommendation {
            title,
            tag: p.tag,
            after,
            in_progress: p.in_progress,
            genres: p.genres.clone(),
            matched_genres: p.matched_genres.clone(),
            similar_to: p.similar_to.clone(),
            tags: tags.remove(&p.id).unwrap_or_default(),
            matched_tags: p.matched_tags.clone(),
            watched_with: p.watched_with.clone(),
            original_of: p.original_of.clone(),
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
    translate(db, user_id, &mut items).await?;
    Ok((items, visible))
}

/// Всё, что подбор собрал по-русски, на языке человека: сюжет, жанры и названия в объяснениях.
async fn translate(
    db: &PgPool,
    user_id: i64,
    items: &mut [Recommendation],
) -> Result<(), sqlx::Error> {
    let lang = language::of_user(db, user_id).await?;
    if lang == language::RUSSIAN {
        return Ok(());
    }
    let ids: Vec<i64> = items.iter().map(|i| i.title.id).collect();
    let texts = language::texts(db, &lang, &ids).await?;
    let (mut genres, mut names) = (Vec::new(), Vec::new());
    for i in items {
        i.synopsis = texts
            .get(&i.title.id)
            .and_then(|t| t.description.as_deref())
            .and_then(synopsis);
        genres.extend(i.genres.iter_mut().chain(&mut i.matched_genres));
        names.extend(
            i.similar_to
                .iter_mut()
                .chain(&mut i.watched_with)
                .chain(&mut i.original_of),
        );
    }
    language::genres(db, &lang, genres).await?;
    language::title_names(db, &lang, names).await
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
