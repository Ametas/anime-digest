//! Достижения за локальный календарный год или за всё время.
mod art;
pub mod management;
use super::{activity, stats};
use crate::error::ApiError;
pub use art::AchievementRarity;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};

#[derive(Clone, Copy, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AchievementQuery {
    /// Календарный год с 1900 по текущий. Без параметра — за всё время.
    pub year: Option<i32>,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AchievementMetric {
    CompletedTitles,
    Rated,
    PerfectScores,
    Episodes,
    ActiveDays,
    BestStreak,
    DailyRecord,
    ActiveMonths,
    CompletedEcchi,
    CompletedSeasons,
    Hidden,
}

#[derive(Serialize, ToSchema)]
pub struct Achievement {
    /// Для закрытого секрета — нейтральный ключ.
    pub code: &'static str,
    pub metric: AchievementMetric,
    pub goal: i64,
    pub progress: i64,
    pub unlocked: bool,
    pub rarity: AchievementRarity,
    pub secret: bool,
    /// Пока true, название, условие, прогресс и иллюстрация скрыты.
    pub hidden: bool,
    /// SVG в base64 без префикса. У скрытой награды только рамка.
    pub artwork: &'static str,
    /// Только для админки. null — автоматический расчёт.
    pub granted: Option<bool>,
    /// Название и условие секретной награды доступны после открытия или администратору.
    pub reveal: Option<SecretDetails>,
}

#[derive(Serialize, ToSchema)]
pub struct SecretDetails {
    pub title: &'static str,
    pub condition: &'static str,
}

#[derive(Serialize, ToSchema)]
pub struct Achievements {
    pub year: Option<i32>,
    pub timezone: String,
    pub items: Vec<Achievement>,
}

struct Rule {
    code: &'static str,
    metric: AchievementMetric,
    goal: i64,
    progress: i64,
    secret: Option<(&'static str, SecretDetails)>,
}

fn badge(code: &'static str, metric: AchievementMetric, goal: i64, progress: i64) -> Rule {
    Rule {
        code,
        metric,
        goal,
        progress,
        secret: None,
    }
}

impl Rule {
    fn secret(mut self, key: &'static str, title: &'static str, condition: &'static str) -> Self {
        self.secret = Some((key, SecretDetails { title, condition }));
        self
    }
    fn render(self, manual: Option<bool>, admin: bool) -> Achievement {
        let unlocked = manual.unwrap_or(self.progress >= self.goal);
        let secret = self.secret.is_some();
        let hidden = secret && !unlocked && !admin;
        let (rarity, artwork) = art::artwork(self.code, hidden);
        let mut item = Achievement {
            code: self.code,
            metric: self.metric,
            goal: self.goal,
            progress: self.progress,
            unlocked,
            rarity,
            secret,
            hidden,
            artwork,
            granted: if admin { manual } else { None },
            reveal: None,
        };
        if let Some((key, details)) = self.secret {
            if hidden {
                item.code = key;
                item.metric = AchievementMetric::Hidden;
                item.progress = 0;
                item.goal = 0;
            } else {
                item.reveal = Some(details)
            }
        }
        item
    }
}

fn milestones(days: &[(NaiveDate, i64)], today: NaiveDate, year: Option<i32>) -> Vec<Rule> {
    use AchievementMetric::*;
    let mut dates = Vec::new();
    let mut months = [false; 12];
    let mut total = 0;
    let mut peak = 0;
    for &(date, n) in days {
        if date > today || year.is_some_and(|y| date.year() != y) {
            continue;
        }
        dates.push(date);
        months[date.month0() as usize] = true;
        total += n;
        peak = peak.max(n);
    }
    let best = activity::streaks(&dates, today).best;
    let mut items = vec![
        badge("century", Episodes, 100, total),
        badge("marathon", DailyRecord, 12, peak),
        badge("habit", BestStreak, 7, best),
        badge("unbroken", BestStreak, 21, best),
        badge("dedication", BestStreak, 100, best),
        badge("rhythm", ActiveDays, 100, dates.len() as i64),
    ];
    if year.is_some() {
        items.push(badge(
            "all_seasons",
            ActiveMonths,
            12,
            months.into_iter().filter(|x| *x).count() as i64,
        ));
    }
    items
}

// Учитываем только видимые завершённые аниме. Два источника одного сезона не дают двойной зачёт.
async fn secrets(db: &PgPool, user_id: i64) -> Result<Vec<Rule>, ApiError> {
    use AchievementMetric::*;
    let (ecchi, seasons): (i64, i64) = sqlx::query_as(concat!(
        "with finished as (select t.id, e.progress, t.episodes_total
         from diary.entries e join catalog.titles t on t.id=e.title_id
         where e.user_id=$1 and e.status='completed' and t.media_type='anime' and ", visible!("t"), ")
         select (select count(*) from finished f where exists (
             select 1 from catalog.title_genres tg join catalog.genres g on g.id=tg.genre_id
             where tg.title_id=f.id and not g.is_adult and
             (g.shikimori_id=9 or lower(g.name_en)='ecchi' or lower(g.name_ru)='этти'))),
         (select least(count(distinct x.external_id), count(distinct f.id)) from finished f join catalog.title_external_ids x on x.title_id=f.id
          where f.episodes_total>0 and f.progress>=f.episodes_total and x.media_type='anime'
          and x.provider in ('shikimori','mal') and x.external_id in ('50392','58505'))"
    )).bind(user_id).fetch_one(db).await?;
    Ok(vec![
        badge("for_the_plot", CompletedEcchi, 10, ecchi).secret(
            "secret_1",
            "Ради сюжета",
            "Завершить 10 тайтлов жанра этти",
        ),
        badge("loyal_dog", CompletedSeasons, 2, seasons).secret(
            "secret_2",
            "Верный пёс",
            "Полностью посмотреть первые два сезона «Раба спецотряда демонического города»",
        ),
        badge("professor", CompletedEcchi, 50, ecchi).secret(
            "secret_3",
            "Академик сюжетоведения",
            "Завершить 50 тайтлов жанра этти",
        ),
    ])
}

async fn rules(
    db: &PgPool,
    user_id: i64,
    q: AchievementQuery,
) -> Result<(String, Vec<Rule>), ApiError> {
    use AchievementMetric::*;
    let (timezone, today, days) = activity::daily(db, user_id).await?;
    if q.year.is_some_and(|y| !(1900..=today.year()).contains(&y)) {
        return Err(ApiError::invalid("year outside supported range"));
    }
    let mut items = milestones(&days, today, q.year);
    if q.year.is_none() {
        let a = stats::aggregate(db, user_id, None).await?;
        items.extend([
            badge("first_credits", CompletedTitles, 1, a.completed),
            badge("two_dozen", CompletedTitles, 24, a.completed),
            badge("grand_finale", CompletedTitles, 50, a.completed),
            badge("hundred_worlds", CompletedTitles, 100, a.completed),
            badge("thousand_stories", CompletedTitles, 1000, a.completed),
            badge("personal_top", Rated, 10, a.ratings().iter().sum()),
            badge("heart", PerfectScores, 3, a.r10),
        ]);
        items.extend(secrets(db, user_id).await?);
    }
    Ok((timezone, items))
}

async fn collection(
    db: &PgPool,
    user_id: i64,
    q: AchievementQuery,
    admin: bool,
) -> Result<Achievements, ApiError> {
    let (timezone, rules) = rules(db, user_id, q).await?;
    let overrides: Vec<(String, bool)> = sqlx::query_as(
        "select code, granted from diary.achievement_overrides where user_id=$1 and period_year=$2",
    )
    .bind(user_id)
    .bind(q.year.unwrap_or_default())
    .fetch_all(db)
    .await?;
    let items = rules
        .into_iter()
        .map(|rule| {
            let manual = overrides
                .iter()
                .find(|(code, _)| code == rule.code)
                .map(|(_, value)| *value);
            rule.render(manual, admin)
        })
        .collect();
    Ok(Achievements {
        year: q.year,
        timezone,
        items,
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
        assert_eq!(find("century").progress, 84);
        assert!(find("habit").progress >= find("habit").goal);
        assert_eq!(find("unbroken").progress, 7);
        assert!(find("marathon").progress >= find("marathon").goal);
        assert_eq!(find("all_seasons").progress, 1);
    }
}
