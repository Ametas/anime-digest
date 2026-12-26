//! Сборка SVG из независимых слоёв при первом обращении: общая основа, иконка и рамка редкости (`wings`). Набор слоёв фиксирован (`ICONS`),
//! правила наград в БД выбирают из него редкость и иконку. В ответ попадает только выбранная картинка в base64.
//! На клиенте знак вопроса рисуется шрифтом интерфейса поверх пустой рамки.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};
use utoipa::ToSchema;

use super::wings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AchievementRarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythic,
}

impl AchievementRarity {
    pub const ALL: [Self; 6] = [
        Self::Common,
        Self::Uncommon,
        Self::Rare,
        Self::Epic,
        Self::Legendary,
        Self::Mythic,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Common => "common",
            Self::Uncommon => "uncommon",
            Self::Rare => "rare",
            Self::Epic => "epic",
            Self::Legendary => "legendary",
            Self::Mythic => "mythic",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "common" => Self::Common,
            "uncommon" => Self::Uncommon,
            "rare" => Self::Rare,
            "epic" => Self::Epic,
            "legendary" => Self::Legendary,
            "mythic" => Self::Mythic,
            _ => return None,
        })
    }

    /// Порядок редкости: чем выше, тем реже награда.
    pub fn rank(self) -> u8 {
        match self {
            Self::Common => 0,
            Self::Uncommon => 1,
            Self::Rare => 2,
            Self::Epic => 3,
            Self::Legendary => 4,
            Self::Mythic => 5,
        }
    }
}

/// Иконки, из которых правила выбирают значок (те же имена в проверке `achievement_rules_icon_check`).
pub const ICONS: [&str; 10] = [
    "bolt", "calendar", "credits", "degree", "heart", "manga", "paw", "planet", "play", "star",
];

fn icon(name: &str) -> Option<&'static str> {
    Some(match name {
        "bolt" => include_str!("icons/bolt.svg"),
        "calendar" => include_str!("icons/calendar.svg"),
        "credits" => include_str!("icons/credits.svg"),
        "degree" => include_str!("icons/degree.svg"),
        "heart" => include_str!("icons/heart.svg"),
        "manga" => include_str!("icons/manga.svg"),
        "paw" => include_str!("icons/paw.svg"),
        "planet" => include_str!("icons/planet.svg"),
        "play" => include_str!("icons/play.svg"),
        "star" => include_str!("icons/star.svg"),
        _ => return None,
    })
}

type Key = (AchievementRarity, &'static str, bool);
static CACHE: LazyLock<Mutex<HashMap<Key, &'static str>>> = LazyLock::new(Mutex::default);

/// Картинка награды. Скрытая — пустая рамка без иконки. Неизвестная иконка (правило в БД обошло проверку) — звезда.
/// Всего не больше 6×10×2 разных картинок, каждая собирается один раз и живёт до конца процесса.
pub(super) fn artwork(rarity: AchievementRarity, name: &str, hidden: bool) -> &'static str {
    let name = ICONS.iter().copied().find(|i| *i == name).unwrap_or("star");
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let art: &'static str = cache.entry((rarity, name, hidden)).or_insert_with(|| {
        let body = if hidden {
            ""
        } else {
            icon(name).unwrap_or_default()
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160">{}{}{}</svg>"#,
            include_str!("frames/base.svg"),
            body,
            wings::frame(rarity)
        );
        Box::leak(STANDARD.encode(svg).into_boxed_str())
    });
    art
}

/// Пустые рамки всех редкостей (без иконки): подложка предпросмотра в редакторе иконки.
pub fn frames() -> Vec<(AchievementRarity, &'static str)> {
    AchievementRarity::ALL
        .into_iter()
        .map(|r| (r, artwork(r, "star", true)))
        .collect()
}

/// Версия рамок в адресе картинки: сама картинка кешируется навсегда, поэтому новые рамки должны прийти по новому адресу.
const FRAMES: u8 = 2;

/// Адрес картинки с загруженной иконкой; разрешение клиент дописывает через `&size=`.
pub(super) fn url(root: &str, id: uuid::Uuid, rarity: AchievementRarity) -> String {
    format!("{root}/{id}/{}?v={FRAMES}", rarity.as_str())
}

/// Картинка награды с загруженной иконкой (SVG в виде текста): фон, иконка по кругу центра и рамка редкости. PNG встроен как `data:`,
/// поэтому картинка работает в `<img>` без внешних запросов. Круг центра тот же, что у встроенных иконок (радиус 52 из 80).
pub fn custom_svg(rarity: AchievementRarity, png: &[u8]) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160">{}<image href="data:image/png;base64,{}" x="28" y="28" width="104" height="104" preserveAspectRatio="xMidYMid slice"/>{}</svg>"#,
        include_str!("frames/base.svg"),
        STANDARD.encode(png),
        wings::frame(rarity)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_icon_has_a_layer_and_hidden_art_has_no_icon() {
        for name in ICONS {
            assert!(icon(name).is_some(), "{name}");
        }
        let open = artwork(AchievementRarity::Epic, "paw", false);
        let hidden = artwork(AchievementRarity::Epic, "paw", true);
        assert_ne!(open, hidden);
        assert_eq!(
            artwork(AchievementRarity::Epic, "paw", false),
            open,
            "кеш отдаёт то же"
        );
        assert_eq!(
            artwork(AchievementRarity::Epic, "нет-такой", false),
            artwork(AchievementRarity::Epic, "star", false)
        );
    }

    /// Значения атрибута `key="…"` по порядку.
    fn values<'a>(svg: &'a str, key: &str) -> Vec<&'a str> {
        let mark = format!("{key}\"");
        svg.split(&mark)
            .skip(1)
            .filter_map(|r| r.split('"').next())
            .collect()
    }

    #[test]
    fn layers_fit_together_in_every_combination() {
        for rarity in AchievementRarity::ALL {
            for name in ICONS {
                let bytes = STANDARD.decode(artwork(rarity, name, false)).unwrap();
                let svg = String::from_utf8(bytes).unwrap();
                let ids = values(&svg, " id=");
                let unique: std::collections::HashSet<_> = ids.iter().collect();
                assert_eq!(unique.len(), ids.len(), "повтор id: {rarity:?} {name}");
                let links = svg
                    .split("url(#")
                    .skip(1)
                    .map(|r| r.split(')').next().unwrap());
                let uses = values(&svg, "href=").into_iter().map(|h| &h[1..]);
                for link in links.chain(uses) {
                    assert!(ids.contains(&link), "нет {link}: {rarity:?} {name}");
                }
                assert_eq!(svg.matches("<g").count(), svg.matches("</g>").count());
            }
        }
    }

    /// Лист для художника: все рамки со всеми иконками. `AWARD_SHEET=/tmp/awards.html cargo test --lib award_sheet -- --ignored`.
    #[test]
    #[ignore = "пишет файл для просмотра"]
    fn award_sheet() {
        let mut html = String::from("<body style='background:#0b0910'>");
        for name in ICONS {
            for rarity in AchievementRarity::ALL {
                let art = artwork(rarity, name, false);
                html += &format!("<img width=160 src='data:image/svg+xml;base64,{art}'>");
            }
            html += "<br>";
        }
        std::fs::write(std::env::var("AWARD_SHEET").expect("AWARD_SHEET"), html).unwrap();
    }
}
