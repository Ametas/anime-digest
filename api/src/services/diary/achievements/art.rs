//! Сборка SVG из независимых слоёв при компиляции. В ответ попадает только выбранная версия.
//! На клиенте знак вопроса рисуется шрифтом интерфейса поверх пустой рамки.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use std::sync::LazyLock;
use utoipa::ToSchema;

#[derive(Clone, Copy, Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AchievementRarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythic,
}

macro_rules! svg {
    ($frame:literal,$icon:expr) => {{
        static DATA: LazyLock<String> = LazyLock::new(|| {
            STANDARD.encode(concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160">"#,
                include_str!("frames/base.svg"),
                $icon,
                include_str!(concat!("frames/", $frame, ".svg")),
                "</svg>"
            ))
        });
        DATA.as_str()
    }};
}

macro_rules! art {
    ($rarity:ident,$frame:literal,$icon:literal,$hidden:expr) => {{
        (
            AchievementRarity::$rarity,
            if $hidden {
                svg!($frame, "")
            } else {
                svg!($frame, include_str!(concat!("icons/", $icon, ".svg")))
            },
        )
    }};
}

pub(super) fn artwork(code: &str, hidden: bool) -> (AchievementRarity, &'static str) {
    match code {
        "first_credits" => art!(Common, "common", "credits", hidden),
        "habit" => art!(Uncommon, "uncommon", "calendar", hidden),
        "for_the_plot" => art!(Rare, "rare", "manga", hidden),
        "loyal_dog" => art!(Epic, "epic", "paw", hidden),
        "professor" => art!(Legendary, "legendary", "degree", hidden),
        "thousand_stories" => art!(Mythic, "mythic", "planet", hidden),
        "heart" => art!(Rare, "rare", "heart", hidden),
        "personal_top" => art!(Common, "common", "star", hidden),
        "marathon" => art!(Rare, "rare", "bolt", hidden),
        "unbroken" => art!(Rare, "rare", "calendar", hidden),
        "dedication" => art!(Legendary, "legendary", "calendar", hidden),
        "rhythm" => art!(Epic, "epic", "bolt", hidden),
        "century" => art!(Uncommon, "uncommon", "play", hidden),
        "two_dozen" => art!(Uncommon, "uncommon", "credits", hidden),
        "grand_finale" => art!(Rare, "rare", "credits", hidden),
        "hundred_worlds" => art!(Epic, "epic", "planet", hidden),
        "all_seasons" => art!(Epic, "epic", "star", hidden),
        _ => unreachable!("unknown achievement"),
    }
}
