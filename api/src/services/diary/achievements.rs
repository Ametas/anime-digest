//! Достижения. Прогресс считается из дневника и событий, выданное не пропадает (`diary.achievement_unlocks`),
//! решение администратора важнее (`diary.achievement_overrides`). Два семейства наград:
//! привычка (дни подряд и по месяцам, за год или за всё время; серии аниме и главы манги вместе) и правила из БД (`custom`): конкретные тайтлы, жанры, поведение,
//! «Любимец маскота» (досмотрено по его совету) и собранные награды. Секретность — настройка правила.
//! Простых «посмотрел N серий» нет: решение владельца от 14.12.2026 (`docs/achievements.md`).
mod art;
pub mod custom;
pub mod icons;
pub mod management;
pub mod picker;
pub mod portraits;
pub mod rules_admin;
pub mod shelf;
mod wings;
use super::activity;
use crate::{error::ApiError, services::mascot_picks};
use anime_mascots::Mascot;
pub(crate) use art::custom_svg;
pub use art::{AchievementRarity, frames};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Clone, Copy, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AchievementQuery {
    /// Календарный год с 1900 по текущий. Без параметра — за всё время.
    pub year: Option<i32>,
}

#[derive(Clone, Copy, Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AchievementMetric {
    ActiveDays,
    BestStreak,
    ActiveMonths,
    CompletedEcchi,
    CompletedSeasons,
    DroppedEarly,
    Returned,
    PlannedPile,
    CompletedFranchise,
    FollowedAdvice,
    CollectedAwards,
    Hidden,
}

#[derive(Serialize, ToSchema)]
pub struct Achievement {
    /// Для закрытого секрета — нейтральный ключ `secret_<n>`.
    pub code: String,
    pub metric: AchievementMetric,
    pub goal: i64,
    pub progress: i64,
    pub unlocked: bool,
    pub rarity: AchievementRarity,
    pub secret: bool,
    /// Пока true, название, условие, прогресс и иллюстрация скрыты.
    pub hidden: bool,
    /// SVG в base64 без префикса. У скрытой награды только рамка; у награды с загруженной иконкой тоже только рамка, а сама картинка по `artwork_url`.
    pub artwork: &'static str,
    /// Картинка награды с загруженной иконкой: допишите `&size=` (128, 256, 512 или 1024). Кешируется надолго, ссылка меняется вместе с иконкой.
    pub artwork_url: Option<String>,
    /// Намёк на награду, пока она закрыта (необязательный; после получения null).
    pub hint: Option<String>,
    /// Только для админки. null — автоматический расчёт.
    pub granted: Option<bool>,
    /// Чья это награда: её реплика звучит голосом этого маскота. `null` — голосом маскота дня.
    pub mascot: Option<Mascot>,
    /// Название и условие награды из правила: у секретной после получения или администратору, у открытой сразу.
    pub reveal: Option<SecretDetails>,
    /// Когда расчёт впервые увидел условие выполненным; награда после этого не пропадает. У ручной выдачи — null.
    pub unlocked_at: Option<DateTime<Utc>>,
}

#[derive(Serialize, ToSchema)]
pub struct SecretDetails {
    pub title: String,
    pub condition: String,
    /// Реплики маскота для этой награды, после получения; null — общие.
    pub replies: Option<custom::Replies>,
}

#[derive(Serialize, ToSchema)]
pub struct Achievements {
    pub year: Option<i32>,
    pub timezone: String,
    pub items: Vec<Achievement>,
    /// Маскот дня: его голосом звучат реплики наград (тот же, что ведёт утренний выпуск в канале).
    pub mascot: anime_mascots::Mascot,
}

pub(crate) struct Rule {
    code: String,
    metric: AchievementMetric,
    goal: i64,
    progress: i64,
    rarity: AchievementRarity,
    icon: String,
    icon_id: Option<Uuid>,
    hint: Option<String>,
    /// Ключ, под которым показана закрытая секретная награда.
    secret: Option<String>,
    details: Option<SecretDetails>,
    mascot: Option<Mascot>,
    /// Коды наград, которые надо собрать: прогресс ставит `collection`.
    needs: Vec<String>,
}

impl Rule {
    fn satisfied(&self) -> bool {
        self.progress >= self.goal
    }

    fn render(
        self,
        manual: Option<bool>,
        stored: Option<DateTime<Utc>>,
        admin: bool,
    ) -> Achievement {
        let unlocked = manual.unwrap_or(stored.is_some() || self.satisfied());
        let secret = self.secret.is_some();
        let hidden = secret && !unlocked && !admin;
        let uploaded = self.icon == "custom";
        // загруженная иконка отдаётся по ссылке; в самом ответе у неё только рамка
        let artwork = art::artwork(
            self.rarity,
            if uploaded { "star" } else { &self.icon },
            hidden || uploaded,
        );
        let artwork_url = self
            .icon_id
            .filter(|_| uploaded && !hidden)
            .map(|id| art::url("/api/v1/achievements/art", id, self.rarity));
        let mut item = Achievement {
            code: self.code,
            metric: self.metric,
            goal: self.goal,
            progress: self.progress,
            unlocked,
            rarity: self.rarity,
            secret,
            hidden,
            artwork,
            artwork_url,
            hint: self.hint.filter(|_| hidden),
            granted: if admin { manual } else { None },
            // чья награда — тоже часть секрета
            mascot: self.mascot.filter(|_| !hidden),
            reveal: None,
            unlocked_at: if manual.is_none() { stored } else { None },
        };
        if hidden {
            item.code = self.secret.unwrap_or_default();
            item.metric = AchievementMetric::Hidden;
            item.progress = 0;
            item.goal = 0;
        } else {
            item.reveal = self.details.map(|d| SecretDetails {
                replies: d.replies.filter(|_| unlocked || admin),
                ..d
            });
        }
        item
    }
}

/// Значок привычки: редкость и иконка из набора `art.rs`.
fn habit(
    code: &str,
    metric: AchievementMetric,
    goal: i64,
    progress: i64,
    rarity: AchievementRarity,
    icon: &str,
) -> Rule {
    Rule {
        code: code.into(),
        metric,
        goal,
        progress,
        rarity,
        icon: icon.into(),
        icon_id: None,
        hint: None,
        secret: None,
        details: None,
        mascot: None,
        needs: Vec::new(),
    }
}

fn milestones(days: &[(NaiveDate, i64)], today: NaiveDate, year: Option<i32>) -> Vec<Rule> {
    use AchievementMetric::*;
    use AchievementRarity::*;
    let mut dates = Vec::new();
    let mut months = [false; 12];
    for &(date, _) in days {
        if date > today || year.is_some_and(|y| date.year() != y) {
            continue;
        }
        dates.push(date);
        months[date.month0() as usize] = true;
    }
    let best = activity::streaks(&dates, today).best;
    let mut items = vec![
        habit("habit", BestStreak, 7, best, Uncommon, "calendar"),
        habit("unbroken", BestStreak, 21, best, Rare, "calendar"),
        habit("dedication", BestStreak, 100, best, Legendary, "calendar"),
        habit("rhythm", ActiveDays, 100, dates.len() as i64, Epic, "bolt"),
    ];
    if year.is_some() {
        items.push(habit(
            "all_seasons",
            ActiveMonths,
            12,
            months.into_iter().filter(|x| *x).count() as i64,
            Epic,
            "star",
        ));
    }
    items
}

/// Награды по правилам из БД; доступны только за всё время.
async fn from_rules(db: &PgPool, user_id: i64) -> Result<Vec<Rule>, ApiError> {
    let mut out = Vec::new();
    // у маскотов много правил на один и тот же подсчёт: делаем его один раз
    let mut followed = None;
    for rule in custom::load(db).await? {
        let (progress, goal) = if let custom::Kind::MascotFavorite { mascot } = rule.kind {
            let counts = match followed {
                Some(counts) => counts,
                None => *followed.insert(mascot_picks::followed(db, user_id).await?),
            };
            (counts.of(mascot), rule.goal)
        } else {
            custom::evaluate(db, user_id, &rule).await?
        };
        let replies = (!rule.replies.is_empty()).then(|| rule.replies.clone());
        out.push(Rule {
            metric: rule.kind.metric(),
            goal,
            progress,
            rarity: rule.rarity,
            icon: rule.icon,
            icon_id: rule.icon_id,
            hint: rule.hint,
            secret: rule.secret.then(|| format!("secret_{}", rule.position)),
            details: Some(SecretDetails {
                title: rule.title,
                condition: rule.condition,
                replies,
            }),
            mascot: rule.kind.mascot(),
            needs: match rule.kind {
                custom::Kind::Awards { codes } => codes,
                _ => Vec::new(),
            },
            code: rule.code,
        });
    }
    Ok(out)
}

pub(crate) async fn rules(
    db: &PgPool,
    user_id: i64,
    q: AchievementQuery,
) -> Result<(String, Vec<Rule>), ApiError> {
    let (timezone, today, days) = activity::daily(db, user_id, None).await?;
    if q.year.is_some_and(|y| !(1900..=today.year()).contains(&y)) {
        return Err(ApiError::invalid("year outside supported range"));
    }
    let mut items = milestones(&days, today, q.year);
    if q.year.is_none() {
        items.extend(from_rules(db, user_id).await?);
    }
    Ok((timezone, items))
}

/// Записывает впервые выполненные условия; уже выданное не трогает. Возвращает дату выдачи по каждому коду.
async fn remember(
    db: &PgPool,
    user_id: i64,
    year: i32,
    rules: &[Rule],
) -> Result<HashMap<String, DateTime<Utc>>, ApiError> {
    let mut stored: HashMap<String, DateTime<Utc>> = sqlx::query_as::<_, (String, DateTime<Utc>)>(
        "select code, unlocked_at from diary.achievement_unlocks where user_id = $1 and period_year = $2",
    )
    .bind(user_id)
    .bind(year)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let fresh: Vec<&str> = rules
        .iter()
        .filter(|r| r.satisfied() && !stored.contains_key(&r.code))
        .map(|r| r.code.as_str())
        .collect();
    if !fresh.is_empty() {
        let rows: Vec<(String, DateTime<Utc>)> = sqlx::query_as(
            "insert into diary.achievement_unlocks (user_id, period_year, code)
             select $1, $2, c from unnest($3::text[]) c
             on conflict (user_id, period_year, code) do update set code = excluded.code
             returning code, unlocked_at",
        )
        .bind(user_id)
        .bind(year)
        .bind(&fresh)
        .fetch_all(db)
        .await?;
        stored.extend(rows);
    }
    Ok(stored)
}

pub(crate) async fn collection(
    db: &PgPool,
    user_id: i64,
    q: AchievementQuery,
    admin: bool,
) -> Result<Achievements, ApiError> {
    let (timezone, mut rules) = rules(db, user_id, q).await?;
    let year = q.year.unwrap_or_default();
    let overrides: HashMap<String, bool> = sqlx::query_as::<_, (String, bool)>(
        "select code, granted from diary.achievement_overrides where user_id = $1 and period_year = $2",
    )
    .bind(user_id)
    .bind(year)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let mut stored = remember(db, user_id, year, &rules).await?;
    // награды за награды: считаем, когда известно, что выдано; второй проход записывает уже их
    for rule in rules.iter_mut().filter(|r| !r.needs.is_empty()) {
        let has = |code: &&String| {
            overrides
                .get(*code)
                .copied()
                .unwrap_or_else(|| stored.contains_key(*code))
        };
        rule.progress = rule.needs.iter().filter(has).count() as i64;
    }
    if rules
        .iter()
        .any(|r| !r.needs.is_empty() && r.satisfied() && !stored.contains_key(&r.code))
    {
        stored = remember(db, user_id, year, &rules).await?;
    }
    let items = rules
        .into_iter()
        .map(|rule| {
            let (manual, at) = (
                overrides.get(&rule.code).copied(),
                stored.get(&rule.code).copied(),
            );
            rule.render(manual, at, admin)
        })
        .collect();
    Ok(Achievements {
        year: q.year,
        timezone,
        items,
        mascot: anime_mascots::Mascot::today(chrono::Utc::now()),
    })
}

pub async fn get(db: &PgPool, user_id: i64, q: AchievementQuery) -> Result<Achievements, ApiError> {
    collection(db, user_id, q, false).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn annual_badges_reset_at_new_year() {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
        let mut days = vec![(d(2024, 12, 31), 100)];
        days.extend((1..=7).map(|day| (d(2025, 1, day), 12)));
        let items = milestones(&days, d(2025, 1, 7), Some(2025));
        let find = |code: &str| items.iter().find(|a| a.code == code).unwrap();
        assert!(find("habit").satisfied());
        assert_eq!(find("unbroken").progress, 7);
        assert_eq!(find("rhythm").progress, 7);
        assert_eq!(find("all_seasons").progress, 1);
        assert!(
            items
                .iter()
                .all(|a| a.code != "century" && a.code != "marathon"),
            "простых наград нет"
        );
    }
}
