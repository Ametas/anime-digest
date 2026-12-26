//! Фильтры подбора по тегам каталога (R10): «обязательно», «исключить» и диапазон уровня (фансервис не ниже 2, мрачность не выше 1). Теги берутся из
//! представления `catalog.current_title_tags` (последний успешный боевой прогон, версия словаря кода). Тайтлы без разметки при таком фильтре
//! выпадают, поэтому ответ говорит, сколько их скрыто (`untagged_hidden`): молча терять часть каталога нельзя.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use anime_core::{
    error::ApiError,
    vocab::{self, Kind, VOCAB_VERSION},
};

/// Сколько условий каждого вида можно задать разом.
const MAX_TAGS: usize = 8;
/// Сколько тегов показываем на карточке.
const BADGES: usize = 6;
/// Уровни, которые показываем на карточке, только если они заметны (≥ 2): остальные ничего не говорят о том, чего ждать от тайтла.
const NOTABLE_LEVELS: [&str; 3] = ["fanservice", "violence", "darkness"];

/// Диапазон уровня 0–3 тега-уровня (границы включены).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelRange {
    pub tag: String,
    pub min: i16,
    pub max: i16,
}

#[derive(Debug, Clone, Default)]
pub struct TagFilters {
    /// Нужны все перечисленные флаги.
    pub with: Vec<String>,
    /// Не должно быть ни одного из перечисленных флагов.
    pub without: Vec<String>,
    pub levels: Vec<LevelRange>,
}

impl TagFilters {
    pub fn is_empty(&self) -> bool {
        self.with.is_empty() && self.without.is_empty() && self.levels.is_empty()
    }

    /// Разбор `levels=fanservice:2-3,darkness:0-1` (одно число — ровно этот уровень).
    pub fn parse_levels(raw: Option<&str>) -> Result<Vec<LevelRange>, ApiError> {
        let bad = || ApiError::invalid("levels must look like fanservice:2-3");
        raw.unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|item| {
                let (tag, range) = item.split_once(':').ok_or_else(bad)?;
                let (min, max) = match range.split_once('-') {
                    Some((a, b)) => (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?),
                    None => {
                        let n: i16 = range.parse().map_err(|_| bad())?;
                        (n, n)
                    }
                };
                Ok(LevelRange {
                    tag: tag.to_string(),
                    min,
                    max,
                })
            })
            .collect()
    }

    /// Теги и уровни должны быть из словаря: флаги — в списках флагов, уровни — в диапазонах; диапазон внутри 0–3.
    pub fn validate(&self) -> Result<(), ApiError> {
        if self.with.len() > MAX_TAGS
            || self.without.len() > MAX_TAGS
            || self.levels.len() > MAX_TAGS
        {
            return Err(ApiError::invalid("too many tag filters"));
        }
        let is_flag = |k: &String| vocab::find(k).is_some_and(|t| t.kind == Kind::Flag);
        if !self.with.iter().chain(&self.without).all(is_flag) {
            return Err(ApiError::invalid("unknown tag"));
        }
        if self.with.iter().any(|t| self.without.contains(t)) {
            return Err(ApiError::invalid(
                "a tag cannot be both required and excluded",
            ));
        }
        for l in &self.levels {
            let known = vocab::find(&l.tag).is_some_and(|t| t.kind == Kind::Level);
            if !known || l.min > l.max || l.min < 0 || l.max > 3 {
                return Err(ApiError::invalid("unknown level tag or range outside 0..3"));
            }
        }
        Ok(())
    }

    /// Параллельные массивы для условия `SQL`: теги уровней и их границы.
    pub fn level_arrays(&self) -> (Vec<String>, Vec<i16>, Vec<i16>) {
        (
            self.levels.iter().map(|l| l.tag.clone()).collect(),
            self.levels.iter().map(|l| l.min).collect(),
            self.levels.iter().map(|l| l.max).collect(),
        )
    }
}

/// Условие по тегам для запроса кандидатов (тайтл — `t`). Параметры: `$7` — обязательные флаги, `$8` — исключённые, `$9`–`$11` — теги уровней и их
/// границы (параллельные массивы), `$12` — версия словаря.
///
/// Макрос, а не константа: `sqlx::query_as` на буквальный текст запроса, а `concat!` принимает только литералы.
macro_rules! tag_sql {
    () => {
        "
           and (cardinality($7::text[]) = 0 or
                (select count(*) from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = $12 and c.tag = any($7)) = cardinality($7))
           and (cardinality($8::text[]) = 0 or
                not exists (select 1 from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = $12 and c.tag = any($8)))
           and not exists (
                select 1 from unnest($9::text[], $10::smallint[], $11::smallint[]) as f(tag, lo, hi)
                where not exists (select 1 from catalog.current_title_tags c
                                  where c.title_id = t.id and c.vocab_version = $12 and c.tag = f.tag and c.level between f.lo and f.hi))"
    };
}
pub(crate) use tag_sql;

/// Тег на карточке: ключ, название, уровень (у тегов-уровней).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TagBadge {
    pub key: String,
    pub ru: String,
    pub level: Option<i16>,
}

/// Теги карточек: флаги в порядке словаря, затем заметные уровни; не больше `BADGES` на тайтл. Пустой список — тайтл не размечен.
pub async fn badges(db: &PgPool, ids: &[i64]) -> Result<HashMap<i64, Vec<TagBadge>>, ApiError> {
    let rows: Vec<(i64, String, Option<i16>)> = sqlx::query_as(
        "select title_id, tag, level from catalog.current_title_tags where title_id = any($1) and vocab_version = $2",
    )
    .bind(ids)
    .bind(VOCAB_VERSION)
    .fetch_all(db)
    .await?;
    let order = |key: &str| {
        vocab::TAGS
            .iter()
            .position(|t| t.key == key)
            .unwrap_or(usize::MAX)
    };
    let mut out: HashMap<i64, Vec<(usize, TagBadge)>> = HashMap::new();
    for (title, tag, level) in rows {
        let Some(def) = vocab::find(&tag) else {
            continue;
        };
        let show = match def.kind {
            Kind::Flag => true,
            Kind::Level => NOTABLE_LEVELS.contains(&def.key) && level.is_some_and(|l| l >= 2),
        };
        if show {
            out.entry(title).or_default().push((
                order(def.key),
                TagBadge {
                    key: def.key.to_string(),
                    ru: def.ru.to_string(),
                    level,
                },
            ));
        }
    }
    Ok(out
        .into_iter()
        .map(|(title, mut items)| {
            // флаги раньше уровней, внутри — порядок словаря
            items.sort_by_key(|(pos, b)| (b.level.is_some(), *pos));
            (
                title,
                items.into_iter().take(BADGES).map(|(_, b)| b).collect(),
            )
        })
        .collect())
}

/// Вся разметка одного тайтла для его карточки: флаги и все уровни (0–3) в порядке словаря. Пустые списки — тайтл не размечен.
#[derive(Debug, Default, Serialize, ToSchema)]
pub struct TitleTags {
    pub tags: Vec<TagBadge>,
    pub levels: Vec<TagBadge>,
}

pub async fn of_title(db: &PgPool, id: i64) -> Result<TitleTags, ApiError> {
    let rows: Vec<(String, Option<i16>)> = sqlx::query_as(
        "select tag, level from catalog.current_title_tags where title_id = $1 and vocab_version = $2",
    )
    .bind(id)
    .bind(VOCAB_VERSION)
    .fetch_all(db)
    .await?;
    let mut found: Vec<(usize, &vocab::Tag, Option<i16>)> = rows
        .iter()
        .filter_map(|(tag, level)| {
            let pos = vocab::TAGS.iter().position(|t| t.key == tag)?;
            Some((pos, &vocab::TAGS[pos], *level))
        })
        .collect();
    found.sort_by_key(|(pos, _, _)| *pos);
    let badge = |t: &vocab::Tag, level| TagBadge {
        key: t.key.to_string(),
        ru: t.ru.to_string(),
        level,
    };
    Ok(TitleTags {
        tags: found
            .iter()
            .filter(|(_, t, _)| t.kind == Kind::Flag)
            .map(|(_, t, l)| badge(t, *l))
            .collect(),
        levels: found
            .iter()
            .filter(|(_, t, l)| t.kind == Kind::Level && l.is_some())
            .map(|(_, t, l)| badge(t, *l))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filters(with: &[&str], without: &[&str], levels: &str) -> TagFilters {
        TagFilters {
            with: with.iter().map(|s| s.to_string()).collect(),
            without: without.iter().map(|s| s.to_string()).collect(),
            levels: TagFilters::parse_levels(Some(levels)).unwrap(),
        }
    }

    #[test]
    fn levels_are_parsed_as_ranges_and_a_single_number_is_an_exact_level() {
        let l = TagFilters::parse_levels(Some("fanservice:2-3, darkness:1")).unwrap();
        assert_eq!(
            l,
            [
                LevelRange {
                    tag: "fanservice".into(),
                    min: 2,
                    max: 3
                },
                LevelRange {
                    tag: "darkness".into(),
                    min: 1,
                    max: 1
                },
            ]
        );
        assert!(TagFilters::parse_levels(Some("fanservice")).is_err());
        assert!(TagFilters::parse_levels(Some("fanservice:a-b")).is_err());
        assert!(TagFilters::parse_levels(None).unwrap().is_empty());
    }

    #[test]
    fn only_vocabulary_tags_in_the_right_role_pass_validation() {
        assert!(
            filters(&["isekai"], &["harem"], "fanservice:2-3")
                .validate()
                .is_ok()
        );
        assert!(
            filters(&["made_up"], &[], "").validate().is_err(),
            "чужой тег"
        );
        assert!(
            filters(&["fanservice"], &[], "").validate().is_err(),
            "уровень в списке флагов"
        );
        assert!(
            filters(&[], &[], "isekai:1-2").validate().is_err(),
            "флаг в уровнях"
        );
        assert!(
            filters(&[], &[], "fanservice:3-1").validate().is_err(),
            "перевёрнутый диапазон"
        );
        assert!(
            filters(&[], &[], "fanservice:0-4").validate().is_err(),
            "за пределами 0–3"
        );
        assert!(
            filters(&["isekai"], &["isekai"], "").validate().is_err(),
            "и нужен, и исключён"
        );
    }
}
