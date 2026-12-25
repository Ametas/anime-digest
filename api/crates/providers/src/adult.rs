//! Жанры 18+ (хентай): единственное место списка. Предикат видимости каталога (`visible!`, `services::catalog::visibility`) опирается на него
//! через слияние источников, а разбор записей источника помечает по нему тайтлы.

/// Жанры 18+ по английскому названию. Не по номеру: у Shikimori номера аниме и манги разные и меняются (у манги Hentai был 59, стал 602).
pub const ADULT_GENRES: [&str; 5] = ["hentai", "erotica", "yaoi", "yuri", "doujinshi"];

pub fn is_adult_genre(name_en: &str) -> bool {
    let name = name_en.trim();
    ADULT_GENRES.iter().any(|g| name.eq_ignore_ascii_case(g))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_genres_are_adult() {
        for name in ["Hentai", "erotica", " Yaoi ", "Yuri", "Doujinshi"] {
            assert!(is_adult_genre(name), "{name}");
        }
        for name in ["Ecchi", "Boys Love", "Girls Love", "Gore", "Adult Cast", ""] {
            assert!(!is_adult_genre(name), "{name}");
        }
    }
}
