//! Общая обработка текста источников: очистка описаний и нормализация названий.

/// Описание размечено BB-кодами Shikimori (`[character=1]Имя[/character]`, `[b]…[/b]`) или простым HTML (AniList, AniLiberty:
/// `<br>`, `<i>`): оставляем текст, убираем теги.
pub fn clean_description(raw: &str) -> String {
    let no_bb = strip_bb(raw);
    strip_html(&no_bb).trim().to_string()
}

fn strip_bb(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        match after.find(']') {
            Some(end) if end <= 120 && looks_like_tag(&after[1..end]) => rest = &after[end + 1..],
            _ => {
                out.push('[');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn looks_like_tag(inner: &str) -> bool {
    let name = inner.strip_prefix('/').unwrap_or(inner);
    let name = name.split('=').next().unwrap_or(name);
    // Имя тега начинается с буквы: `[1]` и `[2024]` в тексте остаются как есть.
    name.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
}

/// Убирает простые HTML-теги (`<br>`, `<i>`, `<b>`, `<p>`); `<br>` превращает в перевод строки. Угловые скобки вне тегов остаются.
fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        match after.find('>') {
            Some(end) if end <= 12 && html_tag(&after[1..end]) => {
                let name = after[1..end]
                    .trim_start_matches('/')
                    .trim_end_matches('/')
                    .trim()
                    .to_lowercase();
                if name == "br" || name == "p" && after[1..end].starts_with('/') {
                    out.push('\n');
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('<');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn html_tag(inner: &str) -> bool {
    let name = inner
        .trim_start_matches('/')
        .trim_end_matches('/')
        .trim()
        .to_lowercase();
    matches!(
        name.as_str(),
        "br" | "i" | "b" | "em" | "strong" | "p" | "u" | "s" | "span"
    )
}

/// Числовой идентификатор источника: непустая строка из цифр не длиннее `max_len`. Единственное место этой проверки: такой id подставляется
/// в путь или текст запроса к источнику, поэтому всё остальное отбрасывается.
pub fn is_numeric_id(s: &str, max_len: usize) -> bool {
    !s.is_empty() && s.len() <= max_len && s.bytes().all(|b| b.is_ascii_digit())
}

/// Допустимые числовые id из входа `get_many`, не больше `limit` штук, в исходном порядке.
pub fn numeric_ids(ids: &[String], limit: usize) -> Vec<&str> {
    ids.iter()
        .map(String::as_str)
        .filter(|i| is_numeric_id(i, 18))
        .take(limit)
        .collect()
}

/// Нормализация названия и запроса: регистр, `ё → е`, пробелы. Та же, что у generated-колонки `title_names.name_norm`.
pub fn normalize(s: &str) -> String {
    s.to_lowercase()
        .replace('ё', "е")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_short_numeric_ids_pass_and_the_batch_is_capped() {
        assert!(is_numeric_id("12345", 12));
        for bad in ["", "12a", "-1", " 1", "1 ", "1234567890123"] {
            assert!(!is_numeric_id(bad, 12), "{bad:?}");
        }
        let ids: Vec<String> = ["1", "x", "", "22", "3a", "4", "5"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(numeric_ids(&ids, 3), ["1", "22", "4"]);
    }

    #[test]
    fn bb_codes_and_html_are_removed_but_text_stays() {
        assert_eq!(
            clean_description("[character=1]Рюк[/character] — [b]бог[/b] смерти"),
            "Рюк — бог смерти"
        );
        assert_eq!(
            clean_description("Серия [1] и [2024] год"),
            "Серия [1] и [2024] год"
        );
        assert_eq!(
            clean_description("Строка<br>вторая<br/>третья"),
            "Строка\nвторая\nтретья"
        );
        assert_eq!(
            clean_description("<i>Курсив</i> и 2 < 3 > 1"),
            "Курсив и 2 < 3 > 1"
        );
        assert_eq!(clean_description("  "), "");
    }

    #[test]
    fn names_are_normalized_like_the_database_column() {
        assert_eq!(normalize("  ЁЖИК   в Тумане "), "ежик в тумане");
    }
}
