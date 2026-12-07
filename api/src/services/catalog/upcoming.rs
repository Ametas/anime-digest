//! Расписание выходов тайтла для карточки: ближайшая серия и прогноз следующих.
//!
//! Shikimori отдаёт только `nextEpisodeAt` — дату и время ближайшей серии (Япония); расписания на весь сезон у него нет. Поэтому ближайшая серия
//! точная, а последующие считаются по еженедельному выходу и помечаются `estimated`: экран говорит, что это прогноз, а не данные источника.

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use utoipa::ToSchema;

/// Сколько серий вперёд показываем в карточке (длинные сериалы с неизвестным числом серий не растягиваем).
const MAX_LISTED: usize = 30;

/// Серия, которая ещё не вышла.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct UpcomingEpisode {
    /// Номер серии.
    pub episode: i32,
    /// Когда выйдет (UTC). Для ближайшей серии — дата источника, для остальных — прогноз.
    pub at: DateTime<Utc>,
    /// `true` — прогноз по еженедельному выходу, `false` — дата от источника.
    pub estimated: bool,
}

/// Расписание вперёд. Нужна дата ближайшей серии (идущий тайтл или анонс); без неё расписания нет. Остальные серии — через неделю каждая
/// до последней, если число серий известно; если нет — только ближайшая.
pub fn upcoming(
    release_status: &str,
    episodes_aired: i32,
    episodes_total: Option<i32>,
    next_episode_at: Option<DateTime<Utc>>,
) -> Vec<UpcomingEpisode> {
    let Some(first_at) = next_episode_at else {
        return Vec::new();
    };
    if !matches!(release_status, "ongoing" | "anons") {
        return Vec::new();
    }
    let first = episodes_aired.max(0) + 1;
    let total = episodes_total.filter(|t| *t > 0);
    if total.is_some_and(|t| first > t) {
        return Vec::new();
    }
    let last = total.unwrap_or(first);
    (first..=last)
        .take(MAX_LISTED)
        .enumerate()
        .map(|(i, episode)| UpcomingEpisode {
            episode,
            at: first_at + Duration::weeks(i as i64),
            estimated: i > 0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 13, 14, 30, 0).unwrap()
    }

    #[test]
    fn the_next_episode_is_exact_and_the_rest_follow_weekly_up_to_the_last() {
        let list = upcoming("ongoing", 9, Some(12), Some(at()));
        assert_eq!(
            list.iter().map(|e| e.episode).collect::<Vec<_>>(),
            [10, 11, 12]
        );
        assert_eq!(
            list.iter().map(|e| e.estimated).collect::<Vec<_>>(),
            [false, true, true]
        );
        assert_eq!(list[1].at, at() + Duration::days(7));
        assert_eq!(list[2].at, at() + Duration::days(14));
    }

    #[test]
    fn an_unknown_number_of_episodes_lists_only_the_next_one() {
        let list = upcoming("ongoing", 3, None, Some(at()));
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].episode, list[0].estimated), (4, false));
    }

    #[test]
    fn an_announcement_with_a_date_starts_from_the_first_episode() {
        let list = upcoming("anons", 0, Some(2), Some(at()));
        assert_eq!(list.iter().map(|e| e.episode).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn no_date_or_a_finished_title_means_no_schedule() {
        assert!(upcoming("ongoing", 9, Some(12), None).is_empty());
        assert!(upcoming("released", 12, Some(12), Some(at())).is_empty());
        assert!(upcoming("ongoing", 12, Some(12), Some(at())).is_empty());
    }

    #[test]
    fn a_long_series_is_cut_to_the_listing_limit() {
        assert_eq!(
            upcoming("ongoing", 0, Some(1100), Some(at())).len(),
            MAX_LISTED
        );
    }
}
