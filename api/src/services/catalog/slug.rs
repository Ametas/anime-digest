//! Человекочитаемая часть адреса страницы тайтла (`/anime/{id}-{slug}`): из оригинального названия, только латиница и цифры через дефис.
//! Тайтл находится по id, слово только для читаемости ссылки; клиент с неверным словом переходит на адрес с правильным.

/// Предел длины слова в адресе, знаков.
const MAX_LEN: usize = 60;

/// `Steins;Gate 0` → `steins-gate-0`. Японские и прочие не-латинские названия дают пустую строку: адрес тогда — только id.
pub fn slug(name_orig: &str) -> String {
    let mut out = String::with_capacity(name_orig.len());
    for c in name_orig.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= MAX_LEN {
            break;
        }
    }
    out.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn latin_words_join_with_dashes_and_the_rest_is_dropped() {
        assert_eq!(slug("Steins;Gate 0"), "steins-gate-0");
        assert_eq!(slug("  Re:Zero kara Hajimeru  "), "re-zero-kara-hajimeru");
        assert_eq!(slug("シュタインズ・ゲート"), "");
        assert_eq!(
            slug("Kimetsu no Yaiba: Yuukaku-hen"),
            "kimetsu-no-yaiba-yuukaku-hen"
        );
        assert!(slug(&"a ".repeat(100)).len() <= 60);
        assert!(!slug(&"ab ".repeat(40)).ends_with('-'));
    }
}
