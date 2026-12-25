//! Жанры 18+: единственное место правила. Предикат видимости каталога (`visible!`, `services::catalog::visibility`) опирается на него
//! через слияние источников, а разбор записей источника помечает по нему тайтлы.

use crate::types::{GenreEntry, MediaType};

/// Жанры, которые скрываем всегда, по английскому названию. Не по номеру: у Shikimori номера аниме и манги разные и меняются (у манги Hentai был 59, стал 602).
pub const ADULT_GENRES: [&str; 4] = ["hentai", "yaoi", "yuri", "doujinshi"];

/// Эротика — не хентай: у аниме решает рейтинг (решение владельца 25.12.2026, `.claude/SPECS.md`, «что считается 18+»).
const EROTICA: &str = "erotica";

/// Рейтинги аниме, с которыми эротика открыта: всё до `r_plus` включительно. Без рейтинга (анонсы) и с `rx` она скрыта.
const OPEN_RATINGS: [&str; 5] = ["g", "pg", "pg_13", "r", "r_plus"];

pub fn is_adult_genre(name_en: &str) -> bool {
    let name = name_en.trim();
    ADULT_GENRES.iter().any(|g| name.eq_ignore_ascii_case(g))
}

/// Скрывать ли тайтл по жанрам. У манги рейтинга нет, отличить мягкую эротику от откровенной нечем, поэтому она скрыта всегда.
pub fn hidden_by_genres(media: MediaType, genres: &[GenreEntry], rating: Option<&str>) -> bool {
    let open = media.is_anime() && rating.is_some_and(|r| OPEN_RATINGS.contains(&r));
    genres
        .iter()
        .filter_map(|g| g.name_en.as_deref())
        .any(|n| is_adult_genre(n) || (!open && n.trim().eq_ignore_ascii_case(EROTICA)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_genres_are_adult() {
        for name in ["Hentai", " Yaoi ", "yuri", "Doujinshi"] {
            assert!(is_adult_genre(name), "{name}");
        }
        for name in ["Ecchi", "Boys Love", "Girls Love", "Gore", "Adult Cast", ""] {
            assert!(!is_adult_genre(name), "{name}");
        }
    }

    #[test]
    fn erotica_is_open_for_anime_up_to_r_plus() {
        let hidden = |media, rating, names: &[&str]| {
            let genres: Vec<GenreEntry> = names
                .iter()
                .map(|n| GenreEntry {
                    key: "1".into(),
                    name_ru: None,
                    name_en: Some(n.to_string()),
                })
                .collect();
            hidden_by_genres(media, &genres, rating)
        };
        use MediaType::{Anime, Manga};
        for rating in ["r", "r_plus"] {
            assert!(!hidden(Anime, Some(rating), &["Fantasy", "Erotica"]));
            assert!(hidden(Anime, Some(rating), &["Erotica", "Yaoi"]));
        }
        assert!(hidden(Anime, Some("rx"), &["Erotica"]));
        assert!(hidden(Anime, None, &["Erotica"]), "анонс без рейтинга");
        assert!(hidden(Manga, None, &["Erotica"]));
        assert!(!hidden(Manga, None, &["Ecchi"]));
    }
}
