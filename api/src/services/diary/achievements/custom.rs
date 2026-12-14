//! Правила наград за поведение и конкретные тайтлы: хранятся в `diary.achievement_rules`, считаются здесь.
//! Секретные: название и условие показывает только тот, кто награду получил. Виды правил фиксированы кодом,
//! а наполнение (какие тайтлы, сколько, какая иконка) — данные, которые правит админ.
use super::art::{AchievementRarity, ICONS};
use crate::error::ApiError;
use serde::Deserialize;
use serde_json::Value;
use sqlx::{FromRow, PgPool};

/// Вид правила с разобранными параметрами.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Полностью посмотрено столько тайтлов из набора внешних id Shikimori/MAL, сколько указано в цели.
    Titles { ids: Vec<String> },
    /// Завершённых видимых тайтлов с жанром (id жанра Shikimori или имя; жанры 18+ не считаются).
    GenreCompleted {
        shikimori_id: i32,
        names: Vec<String>,
    },
    /// Брошенных тайтлов, у которых отмечено не больше `max_progress` серий.
    DroppedEarly { max_progress: i32 },
    /// Досмотренных тайтлов, которые раньше были брошены.
    Returned,
    /// Тайтлов в планах.
    PlannedPile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TitlesParams {
    ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GenreParams {
    shikimori_id: i32,
    #[serde(default)]
    names: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EarlyParams {
    max_progress: i32,
}

impl Kind {
    /// Разбор вида и параметров; ошибка — текст для администратора.
    pub fn parse(kind: &str, params: &Value) -> Result<Self, String> {
        let bad = |e: serde_json::Error| format!("params for {kind}: {e}");
        match kind {
            "titles" => {
                let p: TitlesParams = serde_json::from_value(params.clone()).map_err(bad)?;
                if p.ids.is_empty()
                    || p.ids.len() > 50
                    || p.ids
                        .iter()
                        .any(|i| i.is_empty() || !i.chars().all(|c| c.is_ascii_digit()))
                {
                    return Err("ids: 1..50 numeric external ids".into());
                }
                Ok(Self::Titles { ids: p.ids })
            }
            "genre_completed" => {
                let p: GenreParams = serde_json::from_value(params.clone()).map_err(bad)?;
                Ok(Self::GenreCompleted {
                    shikimori_id: p.shikimori_id,
                    names: p.names.iter().map(|n| n.to_lowercase()).collect(),
                })
            }
            "dropped_early" => {
                let p: EarlyParams = serde_json::from_value(params.clone()).map_err(bad)?;
                if !(0..=1000).contains(&p.max_progress) {
                    return Err("max_progress: 0..1000".into());
                }
                Ok(Self::DroppedEarly {
                    max_progress: p.max_progress,
                })
            }
            "returned" | "planned_pile" => match params.as_object() {
                Some(o) if o.is_empty() => Ok(if kind == "returned" {
                    Self::Returned
                } else {
                    Self::PlannedPile
                }),
                _ => Err(format!("params for {kind} must be an empty object")),
            },
            _ => Err(format!("unknown kind {kind}")),
        }
    }

    /// Какая метрика у клиента подписывает прогресс.
    pub fn metric(&self) -> super::AchievementMetric {
        use super::AchievementMetric::*;
        match self {
            Self::Titles { .. } => CompletedSeasons,
            Self::GenreCompleted { .. } => CompletedEcchi,
            Self::DroppedEarly { .. } => DroppedEarly,
            Self::Returned => Returned,
            Self::PlannedPile => PlannedPile,
        }
    }
}

/// Правило из БД.
#[derive(Clone, Debug)]
pub struct CustomRule {
    pub code: String,
    pub position: i32,
    pub kind: Kind,
    pub goal: i64,
    pub rarity: AchievementRarity,
    pub icon: String,
    pub title: String,
    pub condition: String,
}

#[derive(FromRow)]
pub(super) struct RuleRow {
    pub code: String,
    pub position: i32,
    pub kind: String,
    pub params: Value,
    pub goal: i32,
    pub rarity: String,
    pub icon: String,
    pub title: String,
    pub condition: String,
    pub enabled: bool,
}

impl RuleRow {
    pub(super) fn into_rule(self) -> Option<CustomRule> {
        let kind = Kind::parse(&self.kind, &self.params).ok()?;
        let rarity = AchievementRarity::parse(&self.rarity)?;
        ICONS.contains(&self.icon.as_str()).then_some(())?;
        Some(CustomRule {
            code: self.code,
            position: self.position,
            kind,
            goal: self.goal.into(),
            rarity,
            icon: self.icon,
            title: self.title,
            condition: self.condition,
        })
    }
}

/// Включённые правила по порядку. Строка с неразбираемыми параметрами пропускается (её чинит админ), а не ломает всю коллекцию.
pub async fn load(db: &PgPool) -> Result<Vec<CustomRule>, ApiError> {
    let rows: Vec<RuleRow> = sqlx::query_as(
        "select code, position, kind, params, goal, rarity, icon, title, condition, enabled
           from diary.achievement_rules where enabled order by position",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().filter_map(RuleRow::into_rule).collect())
}

/// Сколько единиц условия выполнено сейчас. Считаются только видимые аниме (хентай и скрытые не в счёт).
pub async fn progress(db: &PgPool, user: i64, kind: &Kind) -> Result<i64, ApiError> {
    Ok(match kind {
        Kind::Titles { ids } => sqlx::query_scalar(concat!(
            "select least(count(distinct x.external_id), count(distinct t.id))
               from diary.entries e
               join catalog.titles t on t.id = e.title_id and ", visible!("t"), "
               join catalog.title_external_ids x on x.title_id = t.id
              where e.user_id = $1 and e.status = 'completed' and t.media_type = 'anime'
                and t.episodes_total > 0 and e.progress >= t.episodes_total
                and x.media_type = 'anime' and x.provider in ('shikimori', 'mal') and x.external_id = any($2)"
        ))
        .bind(user)
        .bind(ids)
        .fetch_one(db)
        .await?,
        Kind::GenreCompleted { shikimori_id, names } => sqlx::query_scalar(concat!(
            "select count(*) from diary.entries e
               join catalog.titles t on t.id = e.title_id and ", visible!("t"), "
              where e.user_id = $1 and e.status = 'completed' and t.media_type = 'anime'
                and exists (select 1 from catalog.title_genres tg join catalog.genres g on g.id = tg.genre_id
                             where tg.title_id = t.id and not g.is_adult
                               and (g.shikimori_id = $2 or lower(g.name_en) = any($3) or lower(g.name_ru) = any($3)))"
        ))
        .bind(user)
        .bind(shikimori_id)
        .bind(names)
        .fetch_one(db)
        .await?,
        Kind::DroppedEarly { max_progress } => sqlx::query_scalar(concat!(
            "select count(*) from diary.entries e
               join catalog.titles t on t.id = e.title_id and ", visible!("t"), "
              where e.user_id = $1 and e.status = 'dropped' and t.media_type = 'anime' and e.progress <= $2"
        ))
        .bind(user)
        .bind(max_progress)
        .fetch_one(db)
        .await?,
        Kind::Returned => sqlx::query_scalar(concat!(
            "select count(*) from diary.entries e
               join catalog.titles t on t.id = e.title_id and ", visible!("t"), "
              where e.user_id = $1 and e.status = 'completed' and t.media_type = 'anime'
                and exists (select 1 from diary.events ev where ev.user_id = e.user_id and ev.title_id = e.title_id
                             and ev.kind = 'status' and ev.payload->>'to' = 'dropped')"
        ))
        .bind(user)
        .fetch_one(db)
        .await?,
        Kind::PlannedPile => sqlx::query_scalar(concat!(
            "select count(*) from diary.entries e
               join catalog.titles t on t.id = e.title_id and ", visible!("t"), "
              where e.user_id = $1 and e.status = 'planned' and t.media_type = 'anime'"
        ))
        .bind(user)
        .fetch_one(db)
        .await?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn params_are_validated_per_kind() {
        assert!(Kind::parse("titles", &json!({"ids": ["50392"]})).is_ok());
        assert!(Kind::parse("titles", &json!({"ids": []})).is_err());
        assert!(Kind::parse("titles", &json!({"ids": ["x1"]})).is_err());
        assert!(Kind::parse("titles", &json!({"ids": ["1"], "extra": 1})).is_err());
        assert_eq!(
            Kind::parse(
                "genre_completed",
                &json!({"shikimori_id": 9, "names": ["Ecchi"]})
            ),
            Ok(Kind::GenreCompleted {
                shikimori_id: 9,
                names: vec!["ecchi".into()]
            })
        );
        assert!(Kind::parse("dropped_early", &json!({"max_progress": 3})).is_ok());
        assert!(Kind::parse("dropped_early", &json!({"max_progress": -1})).is_err());
        assert_eq!(Kind::parse("returned", &json!({})), Ok(Kind::Returned));
        assert!(Kind::parse("returned", &json!({"a": 1})).is_err());
        assert!(Kind::parse("nope", &json!({})).is_err());
    }
}
