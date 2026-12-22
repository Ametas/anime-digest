//! Маскоты сервиса: четыре автора с именами, контурами и характерами. Один и тот же маскот ведёт утренний дайджест в канале, подбирает аниме
//! в ИИ-чате (и на арене) и комментирует достижения. Образы — оригинальные архетипы, а не копии существующих персонажей.
//! Идентификаторы совпадают с файлами контуров в `libs/go/mascots` (сайт рисует их на фоне).

pub mod chat;
pub mod digest;
pub mod relations;

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Маскот.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mascot {
    /// Ая — провокатор: игривая, кокетливая задира, дразнит за вкус, на деле заботится.
    #[default]
    Aya,
    /// Рэй — редактор: сдержанная, сухая ирония, ироничный критик.
    Rei,
    /// Юки — архивариус: эльфийка с другим чувством времени, говорит как хронист.
    Yuki,
    /// Кай — энтузиаст: энергичный фанат экшена, всё воспринимает как бой.
    Kai,
}

impl Mascot {
    /// Порядок в списках выбора (ИИ-подбор, арена).
    pub const ALL: [Mascot; 4] = [Mascot::Aya, Mascot::Rei, Mascot::Yuki, Mascot::Kai];

    /// Порядок ротации «маскот дня» (утренний дайджест и достижения): Ая, Юки, Кай, Рэй.
    const ROTATION: [Mascot; 4] = [Mascot::Aya, Mascot::Yuki, Mascot::Kai, Mascot::Rei];

    /// Идентификатор: в API, в файлах контуров и ключах переводов.
    pub fn key(self) -> &'static str {
        match self {
            Mascot::Aya => "aya",
            Mascot::Rei => "rei",
            Mascot::Yuki => "yuki",
            Mascot::Kai => "kai",
        }
    }

    /// Имя, как его видит читатель (подпись в канале, хранится у выпусков дайджеста).
    pub fn name(self) -> &'static str {
        match self {
            Mascot::Aya => "Ая",
            Mascot::Rei => "Рэй",
            Mascot::Yuki => "Юки",
            Mascot::Kai => "Кай",
        }
    }

    /// Эмодзи подписи.
    pub fn icon(self) -> &'static str {
        match self {
            Mascot::Aya => "💜",
            Mascot::Rei => "🖊️",
            Mascot::Yuki => "❄️",
            Mascot::Kai => "⚡",
        }
    }

    /// По имени (`Ая`) — для выпусков дайджеста, где автор хранится именем.
    pub fn from_name(name: &str) -> Option<Mascot> {
        Mascot::ALL.into_iter().find(|m| m.name() == name)
    }

    /// Маскот дня сейчас: день считаем по Москве, как у утреннего выпуска в канале (в Москве нет перехода на летнее время с 2014 года,
    /// поэтому смещение постоянное).
    pub fn today(now: DateTime<Utc>) -> Mascot {
        Mascot::of_day((now + Duration::hours(3)).date_naive())
    }

    /// Маскот дня: каждый день следующий по кругу. Один на канал и сайт, чтобы утренний автор и голос достижений совпадали.
    pub fn of_day(day: NaiveDate) -> Mascot {
        Mascot::ROTATION[day.num_days_from_ce().rem_euclid(4) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_keys_and_the_daily_rotation_are_stable() {
        for m in Mascot::ALL {
            assert_eq!(Mascot::from_name(m.name()), Some(m));
            assert_eq!(serde_json::to_value(m).unwrap(), m.key());
        }
        assert_eq!(Mascot::from_name("Фанатка"), None);
        // ротация та же, что была у дайджеста до общего крейта: день по `num_days_from_ce`, порядок Ая, Юки, Кай, Рэй
        let day: NaiveDate = "2026-12-19".parse().unwrap();
        let four: Vec<_> = (0..4)
            .map(|i| Mascot::of_day(day + chrono::Days::new(i)))
            .collect();
        let start = day.num_days_from_ce().rem_euclid(4) as usize;
        let expected: Vec<_> = (0..4).map(|i| Mascot::ROTATION[(start + i) % 4]).collect();
        assert_eq!(four, expected);
        // в 22:00 UTC по Москве уже следующий день
        let late: DateTime<Utc> = "2026-12-19T22:00:00Z".parse().unwrap();
        assert_eq!(
            Mascot::today(late),
            Mascot::of_day(day + chrono::Days::new(1))
        );
    }
}
