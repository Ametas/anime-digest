//! Правила наград за поведение и конкретные тайтлы: хранятся в `diary.achievement_rules`, считаются здесь.
//! Секретные: название и условие показывает только тот, кто награду получил. Виды правил фиксированы кодом,
//! а наполнение (какие тайтлы, сколько, какая иконка) — данные, которые правит админ.
use super::art::{AchievementRarity, ICONS};
use crate::{error::ApiError, services::mascot_picks};
use anime_mascots::Mascot;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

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
    /// Основная история франшизы каталога (побочные не считаются): досмотрено столько тайтлов, сколько нужно (`all` — все).
    FranchiseComplete { franchise_id: i64, all: bool },
    /// Досмотрено по совету маскота (`mascot_picks`); без маскота — по совету каждого из четырёх.
    MascotFavorite { mascot: Option<Mascot> },
    /// Получено столько наград из набора кодов. Считается в `collection`, когда известно, что уже выдано.
    Awards { codes: Vec<String> },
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
struct FranchiseParams {
    franchise_id: i64,
    #[serde(default)]
    all: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FavoriteParams {
    mascot: Option<Mascot>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AwardsParams {
    codes: Vec<String>,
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
            "franchise_complete" => {
                let p: FranchiseParams = serde_json::from_value(params.clone()).map_err(bad)?;
                if p.franchise_id <= 0 {
                    return Err("franchise_id: positive".into());
                }
                Ok(Self::FranchiseComplete {
                    franchise_id: p.franchise_id,
                    all: p.all,
                })
            }
            "mascot_favorite" => {
                let p: FavoriteParams = serde_json::from_value(params.clone()).map_err(bad)?;
                Ok(Self::MascotFavorite { mascot: p.mascot })
            }
            "awards" => {
                let p: AwardsParams = serde_json::from_value(params.clone()).map_err(bad)?;
                if p.codes.is_empty() || p.codes.len() > 50 || p.codes.iter().any(String::is_empty)
                {
                    return Err("codes: 1..50 award codes".into());
                }
                Ok(Self::Awards { codes: p.codes })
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
            Self::FranchiseComplete { .. } => CompletedFranchise,
            Self::MascotFavorite { .. } => FollowedAdvice,
            Self::Awards { .. } => CollectedAwards,
        }
    }

    /// Чья это награда: её реплики звучат его голосом, а не голосом маскота дня.
    pub fn mascot(&self) -> Option<Mascot> {
        match self {
            Self::MascotFavorite { mascot } => *mascot,
            _ => None,
        }
    }
}

/// Реплики маскотов при получении награды (ключи — маскоты из `anime_mascots`). Каждая необязательна: нет своей у маскота дня — остаётся
/// общая реплика по редкости. До миграции 0059 ключи были голосами `witty`/`warm`/`dramatic`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Replies {
    pub aya: Option<String>,
    pub rei: Option<String>,
    pub yuki: Option<String>,
    pub kai: Option<String>,
}

impl Replies {
    pub fn all(&self) -> [&Option<String>; 4] {
        [&self.aya, &self.rei, &self.yuki, &self.kai]
    }

    pub fn is_empty(&self) -> bool {
        self.all().iter().all(|r| r.is_none())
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
    pub icon_id: Option<Uuid>,
    pub hint: Option<String>,
    pub replies: Replies,
    /// Скрыты ли название, условие и прогресс до получения.
    pub secret: bool,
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
    pub icon_id: Option<Uuid>,
    pub hint: Option<String>,
    pub replies: Value,
    pub secret: bool,
}

impl RuleRow {
    pub(super) fn into_rule(self) -> Option<CustomRule> {
        let kind = Kind::parse(&self.kind, &self.params).ok()?;
        let rarity = AchievementRarity::parse(&self.rarity)?;
        (self.icon == "custom" || ICONS.contains(&self.icon.as_str())).then_some(())?;
        Some(CustomRule {
            code: self.code,
            position: self.position,
            kind,
            goal: self.goal.into(),
            rarity,
            icon: self.icon,
            title: self.title,
            condition: self.condition,
            icon_id: self.icon_id,
            hint: self.hint,
            replies: serde_json::from_value(self.replies).unwrap_or_default(),
            secret: self.secret,
        })
    }
}

/// Включённые правила по порядку. Строка с неразбираемыми параметрами пропускается (её чинит админ), а не ломает всю коллекцию.
pub async fn load(db: &PgPool) -> Result<Vec<CustomRule>, ApiError> {
    let rows: Vec<RuleRow> = sqlx::query_as(
        "select code, position, kind, params, goal, rarity, icon, title, condition, enabled, icon_id, hint, replies, secret
           from diary.achievement_rules where enabled order by position",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().filter_map(RuleRow::into_rule).collect())
}

/// Прогресс и цель правила сейчас. Цель обычно хранится в правиле, а у «франшиза целиком (`all`)» равна числу тайтлов основной истории.
pub async fn evaluate(db: &PgPool, user: i64, rule: &CustomRule) -> Result<(i64, i64), ApiError> {
    if let Kind::FranchiseComplete { franchise_id, all } = &rule.kind {
        let (done, total) = franchise_progress(db, user, *franchise_id).await?;
        return Ok((done, if *all { total.max(1) } else { rule.goal }));
    }
    Ok((progress(db, user, &rule.kind).await?, rule.goal))
}

/// Тайтлы основной истории франшизы (видимые): сколько их всего и сколько досмотрено. Побочные определяет общее правило `is_side`.
async fn franchise_progress(
    db: &PgPool,
    user: i64,
    franchise_id: i64,
) -> Result<(i64, i64), ApiError> {
    let rows: Vec<(Option<bool>, Option<String>, bool)> = sqlx::query_as(concat!(
        "select ft.side_story, t.kind,
                exists (select 1 from diary.entries e where e.user_id = $1 and e.title_id = t.id and e.status = 'completed'
                          and t.episodes_total > 0 and e.progress >= t.episodes_total)
           from catalog.franchise_titles ft
           join catalog.titles t on t.id = ft.title_id and ", visible!("t"), "
          where ft.franchise_id = $2 and t.media_type = 'anime'"
    ))
    .bind(user)
    .bind(franchise_id)
    .fetch_all(db)
    .await?;
    let main: Vec<bool> = rows
        .into_iter()
        .filter(|(side, kind, _)| {
            !crate::services::providers::story::is_side(*side, kind.as_deref())
        })
        .map(|r| r.2)
        .collect();
    Ok((
        main.iter().filter(|d| **d).count() as i64,
        main.len() as i64,
    ))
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
        Kind::FranchiseComplete { franchise_id, .. } => franchise_progress(db, user, *franchise_id).await?.0,
        Kind::MascotFavorite { mascot } => mascot_picks::followed(db, user).await?.of(*mascot),
        // зависит от остальных наград: досчитывает `collection`
        Kind::Awards { .. } => 0,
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
        let aya = Kind::parse("mascot_favorite", &json!({"mascot": "aya"})).unwrap();
        assert_eq!(aya.mascot(), Some(Mascot::Aya));
        assert!(Kind::parse("awards", &json!({"codes": ["habit"]})).is_ok());
        assert!(Kind::parse("awards", &json!({"codes": []})).is_err());
        let all = Kind::parse("mascot_favorite", &json!({"mascot": null})).unwrap();
        assert_eq!(all.mascot(), None);
        assert!(Kind::parse("mascot_favorite", &json!({"mascot": "bob"})).is_err());
        assert!(Kind::parse("nope", &json!({})).is_err());
    }
}
