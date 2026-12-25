//! Мелочи русского текста, общие для ботов канала, публичных страниц и писем модели.

/// Слово при числе: `plural(2, "глава", "главы", "глав")` → «главы».
pub fn plural(n: i64, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    match (n % 100, n % 10) {
        (11..=14, _) => many,
        (_, 1) => one,
        (_, 2..=4) => few,
        _ => many,
    }
}

#[cfg(test)]
mod tests {
    use super::plural;

    #[test]
    fn the_word_agrees_with_the_number() {
        let word = |n| plural(n, "глава", "главы", "глав");
        for (n, want) in [
            (1, "глава"),
            (3, "главы"),
            (5, "глав"),
            (12, "глав"),
            (21, "глава"),
            (112, "глав"),
            (122, "главы"),
        ] {
            assert_eq!(word(n), want, "{n}");
        }
    }
}
