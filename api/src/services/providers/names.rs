//! Выбор отображаемого названия: одно место для всех источников. Порядок: название на языке пользователя → ромадзи (латиница) →
//! оригинальное написание (японское) → любое. Чистая функция данных: оформление и сокращение — дело слоя отображения.

use super::types::{NameEntry, NameKind};

fn is_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c,
            '\u{3040}'..='\u{30FF}' // хирагана, катакана
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}' // иероглифы
            | '\u{FF66}'..='\u{FF9F}')
    })
}

/// Название для показа пользователю с языком `lang` (код как в профиле: `ru`, `en`, ...). `None` только у пустого списка.
pub fn display_name<'a>(names: &'a [NameEntry], lang: &str) -> Option<&'a str> {
    let lang = lang.trim().to_lowercase();
    let lang = lang.split(['-', '_']).next().unwrap_or("");
    let usable = |n: &&NameEntry| !n.name.trim().is_empty();
    // 1. язык пользователя; основное название источника предпочтительнее синонима
    let by_lang = names
        .iter()
        .filter(usable)
        .filter(|n| {
            !lang.is_empty()
                && n.lang
                    .as_deref()
                    .is_some_and(|l| l.eq_ignore_ascii_case(lang))
        })
        .min_by_key(|n| u8::from(n.kind != NameKind::Main));
    if let Some(n) = by_lang {
        return Some(&n.name);
    }
    // 2. ромадзи: оригинальное название латиницей
    let romaji = names
        .iter()
        .filter(usable)
        .find(|n| n.kind == NameKind::Orig && !is_japanese(&n.name));
    if let Some(n) = romaji {
        return Some(&n.name);
    }
    // 3. оригинал: японское написание
    let original = names
        .iter()
        .filter(usable)
        .find(|n| n.lang.as_deref() == Some("ja") || is_japanese(&n.name));
    if let Some(n) = original {
        return Some(&n.name);
    }
    // 4. что есть
    names.iter().find(usable).map(|n| n.name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(name: &str, kind: NameKind, lang: Option<&str>) -> NameEntry {
        NameEntry {
            name: name.into(),
            kind,
            lang: lang.map(str::to_string),
        }
    }

    fn solo() -> Vec<NameEntry> {
        vec![
            n("Ore dake Level Up na Ken", NameKind::Orig, None),
            n("Solo Leveling", NameKind::Synonym, Some("en")),
            n("俺だけレベルアップな件", NameKind::Synonym, Some("ja")),
            n("Поднятие уровня в одиночку", NameKind::Main, Some("ru")),
        ]
    }

    #[test]
    fn language_then_romaji_then_original_then_anything() {
        assert_eq!(
            display_name(&solo(), "ru"),
            Some("Поднятие уровня в одиночку")
        );
        assert_eq!(
            display_name(&solo(), "ru-RU"),
            Some("Поднятие уровня в одиночку")
        );
        assert_eq!(display_name(&solo(), "en"), Some("Solo Leveling"));
        assert_eq!(display_name(&solo(), "ja"), Some("俺だけレベルアップな件"));
        // языка нет среди названий: ромадзи, а не японское и не случайное
        assert_eq!(
            display_name(&solo(), "de"),
            Some("Ore dake Level Up na Ken")
        );
        assert_eq!(display_name(&solo(), ""), Some("Ore dake Level Up na Ken"));
    }

    #[test]
    fn japanese_titles_without_a_russian_name_still_get_a_name() {
        let only_native = vec![n("進撃の巨人", NameKind::Orig, None)];
        assert_eq!(display_name(&only_native, "ru"), Some("進撃の巨人"));
        let native_and_romaji = vec![
            n("進撃の巨人", NameKind::Synonym, Some("ja")),
            n("Shingeki no Kyojin", NameKind::Orig, None),
        ];
        assert_eq!(
            display_name(&native_and_romaji, "ru"),
            Some("Shingeki no Kyojin")
        );
        assert_eq!(display_name(&[], "ru"), None);
        assert_eq!(display_name(&[n("  ", NameKind::Orig, None)], "ru"), None);
    }
}
