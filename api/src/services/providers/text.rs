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
