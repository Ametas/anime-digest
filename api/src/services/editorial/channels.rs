//! Каналы редакции. Очередь, модерация и маскоты общие, а у каждой рубрики свой канал: аниме или манга (`docs/manga/channel.md`).
use super::EditorialRubric;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(
    Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum EditorialChannel {
    #[default]
    Anime,
    Manga,
}

impl EditorialChannel {
    /// Задание модели словами этого канала. Задания написаны для канала об аниме.
    pub(super) fn task(self, text: &str) -> String {
        match self {
            Self::Anime => text.to_owned(),
            Self::Manga => text.replace("об аниме", "о манге"),
        }
    }

    /// Рубрика «Свой пост» этого канала.
    pub fn note(self) -> EditorialRubric {
        match self {
            Self::Anime => EditorialRubric::Note,
            Self::Manga => EditorialRubric::MangaNote,
        }
    }

    /// Коды рубрик канала.
    pub(in crate::services) fn rubrics(self) -> Vec<&'static str> {
        EditorialRubric::ALL
            .iter()
            .filter(|r| r.channel() == self)
            .map(|r| r.code())
            .collect()
    }
}

/// Адреса каналов в Telegram; пусто — канала нет, рубрики доступны только в тестах.
#[derive(Debug, Default, Clone, Copy)]
pub struct Channels {
    pub anime: Option<i64>,
    pub manga: Option<i64>,
}

impl Channels {
    pub fn of(self, channel: EditorialChannel) -> Option<i64> {
        match channel {
            EditorialChannel::Anime => self.anime,
            EditorialChannel::Manga => self.manga,
        }
    }

    /// Свой ли это канал. Ноль бот присылает, когда канала аниме нет: тогда он забирает только тесты.
    pub fn owns(self, id: i64) -> bool {
        id == self.anime.unwrap_or(0) || Some(id) == self.manga
    }
}

/// Канал аниме: там же выходит утренний дайджест, его ленту показывает сайт.
pub fn channel(config: &crate::config::Config) -> Option<i64> {
    channels(config).anime
}

pub fn channels(config: &crate::config::Config) -> Channels {
    let Some(chat) = config.web.moderation_chat_id.filter(|id| *id < 0) else {
        return Channels::default();
    };
    let anime = config.digest_channel_id.filter(|v| *v != chat);
    Channels {
        anime,
        manga: config
            .manga_channel_id
            .filter(|v| *v != chat && Some(*v) != anime),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_has_its_own_rubrics_and_words() {
        let manga = EditorialChannel::Manga.rubrics();
        assert!(manga.contains(&"manga_chapters") && !manga.contains(&"binge"));
        assert!(
            EditorialChannel::Anime
                .rubrics()
                .iter()
                .all(|c| !manga.contains(c))
        );
        assert_eq!(
            EditorialChannel::Manga.task("канал об аниме"),
            "канал о манге"
        );
    }

    #[test]
    fn the_bot_may_speak_only_for_configured_channels() {
        let both = Channels {
            anime: Some(-1),
            manga: Some(-2),
        };
        assert!(both.owns(-1) && both.owns(-2) && !both.owns(0) && !both.owns(-3));
        assert!(Channels::default().owns(0) && !Channels::default().owns(-2));
    }
}
