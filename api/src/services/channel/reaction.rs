//! Реакция маскота под постом: то, что читает лента сайта. Как она рождается — в сервисе публикаций.
use crate::services::catalog::public::page::esc;
use anime_mascots::Mascot;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Reaction {
    pub author: Mascot,
    pub text: String,
}

impl Reaction {
    /// Цитата с автором. Место подписи выбирает приложение Telegram.
    pub fn markdown(&self) -> String {
        format!(
            "<blockquote>{}<cite>— {}</cite></blockquote>",
            esc(&self.text),
            self.author.name()
        )
    }
}
