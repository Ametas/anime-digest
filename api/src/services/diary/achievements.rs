//! Достижения как проекция дневника. Серии за календарный год считаются по локальным дням,
//! а полка за всё время использует также текущие статусы и оценки из статистики.
use super::{activity, stats};
use crate::error::ApiError;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AchievementQuery {
    /// Календарный год с 1900 по текущий. Без параметра — за всё время.
    pub year: Option<i32>,
}

#[derive(Serialize, ToSchema)]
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
}

#[derive(Serialize, ToSchema)]
pub struct Achievement {
    /// Стабильный ключ для локализации названия и иллюстрации.
    pub code: &'static str,
    pub metric: AchievementMetric,
    pub goal: i64,
    /// Фактическое значение, может превышать цель.
    pub progress: i64,
    pub unlocked: bool,
}

#[derive(Serialize, ToSchema)]
pub struct Achievements {
    pub year: Option<i32>,
    pub timezone: String,
    pub items: Vec<Achievement>,
}

fn badge(code: &'static str, metric: AchievementMetric, goal: i64, progress: i64) -> Achievement {
    Achievement {
        code,
        metric,
        goal,
        progress,
        unlocked: progress >= goal,
    }
}

fn milestones(days: &[(NaiveDate, i64)], today: NaiveDate, year: Option<i32>) -> Vec<Achievement> {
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

pub async fn get(db: &PgPool, user_id: i64, q: AchievementQuery) -> Result<Achievements, ApiError> {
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
            badge("personal_top", Rated, 10, a.ratings().iter().sum()),
            badge("heart", PerfectScores, 3, a.r10),
        ]);
    }
    Ok(Achievements {
        year: q.year,
        timezone,
        items,
    })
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
        assert!(find("habit").unlocked);
        assert_eq!(find("unbroken").progress, 7);
        assert!(find("marathon").unlocked);
        assert_eq!(find("all_seasons").progress, 1);
    }
}
