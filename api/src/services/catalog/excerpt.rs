//! Короткая выдержка из описания тайтла: для `<meta>` страницы и для постов канала.

/// Описание одной строкой, обрезанное по слову до `limit` знаков.
pub fn cut(text: &str, limit: usize) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= limit {
        return flat;
    }
    let cut: String = flat.chars().take(limit).collect();
    match cut.rfind(' ') {
        Some(i) => format!("{}…", &cut[..i]),
        None => format!("{cut}…"),
    }
}

/// Концы предложений в строке без переводов, кроме конца самой строки. «г.», «т. е.» и инициалы — не конец предложения.
fn ends(flat: &str) -> impl Iterator<Item = usize> {
    flat.char_indices()
        .zip(flat.chars().skip(1))
        .filter(|((_, c), next)| matches!(c, '.' | '!' | '?' | '…') && *next == ' ')
        .map(|((i, c), _)| i + c.len_utf8())
        .filter(|end| {
            let word = flat[..*end].rsplit(' ').next().unwrap_or_default();
            word.chars().filter(|c| c.is_alphanumeric()).count() > 2
        })
}

/// Первые целые предложения, которые помещаются в `limit` знаков. Первое предложение длиннее — обрезаем его по слову.
pub fn sentences(text: &str, limit: usize) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= limit {
        return flat;
    }
    let end = ends(&flat)
        .take_while(|end| flat[..*end].chars().count() <= limit)
        .last();
    match end {
        Some(end) => flat[..end].to_owned(),
        None => cut(&flat, limit),
    }
}

/// Первое предложение целиком, если оно не длиннее `limit` знаков.
pub fn first_sentence(text: &str, limit: usize) -> Option<String> {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = ends(&flat)
        .next()
        .or_else(|| flat.ends_with(['.', '!', '?', '…']).then_some(flat.len()))?;
    (flat[..end].chars().count() <= limit).then(|| flat[..end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_is_cut_on_a_word() {
        let s = cut(&"слово ".repeat(60), 160);
        assert!(s.chars().count() <= 161 && s.ends_with('…') && !s.contains("  "));
        assert_eq!(cut("коротко\nи ясно", 160), "коротко и ясно");
    }

    #[test]
    fn whole_sentences_are_kept_while_they_fit() {
        let text = "Школьник И. Ято находит тетрадь и меняет чужие судьбы. Полиция идёт по следу! Дальше длинное предложение, которое уже не помещается.";
        assert_eq!(
            sentences(text, 90),
            "Школьник И. Ято находит тетрадь и меняет чужие судьбы. Полиция идёт по следу!"
        );
        assert_eq!(
            sentences(text, 60),
            "Школьник И. Ято находит тетрадь и меняет чужие судьбы."
        );
        assert_eq!(sentences(text, 30), "Школьник И. Ято находит…");
        assert_eq!(sentences("Коротко.\nИ всё.", 60), "Коротко. И всё.");
        assert_eq!(
            first_sentence(text, 60).as_deref(),
            Some("Школьник И. Ято находит тетрадь и меняет чужие судьбы.")
        );
        assert_eq!(first_sentence(text, 30), None);
        assert_eq!(first_sentence("Одно.", 30).as_deref(), Some("Одно."));
        assert_eq!(first_sentence("Без точки", 30), None);
    }
}
