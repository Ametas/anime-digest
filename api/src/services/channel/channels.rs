//! Каналы редакции: аниме или манга (`docs/manga/channel.md`) и их адреса в Telegram.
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
    /// Коды рубрик канала.
    pub fn rubrics(self) -> Vec<&'static str> {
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
