//! Общая обработка текста источников: очистка описаний и нормализация названий.

/// Описание размечено BB-кодами Shikimori (`[character=1]Имя[/character]`, `[b]…[/b]`) или простым HTML (AniList, AniLiberty:
/// `<br>`, `<i>`): оставляем текст, убираем теги.
///
/// Ещё убираем разметку имён Shikimori: `[[Синигами]]` → «Синигами», а оригинал имени в скобках («Рюк [リューク]», «Леви [Levi]») читателю не нужен. Те же
/// правила для уже сохранённых описаний — в миграции `0106_clean_descriptions.sql`; их сходство проверяет тест `descriptions`.
pub fn clean_description(raw: &str) -> String {
    let no_wiki = unwrap_wiki(raw);
    let no_tags = strip_html(&strip_bb(&no_wiki));
    let named = strip_original_names(&no_tags);
    // название в скобках внутри кавычек: «[Инициал Ди]»
    tidy_spaces(&named.replace("«[", "«").replace("]»", "»"))
}

/// `[[текст]]` → `текст`.
fn unwrap_wiki(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("[[") {
        let inner = &rest[start + 2..];
        out.push_str(&rest[..start]);
        match inner.find(['[', ']']) {
            Some(end) if inner[end..].starts_with("]]") => {
                out.push_str(&inner[..end]);
                rest = &inner[end + 2..];
            }
            _ => {
                out.push('[');
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_cyrillic(c: char) -> bool {
    matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')
}

/// Кана, иероглифы и хангыль.
fn is_east_asian(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')
}

/// Убирает оригинал имени в квадратных скобках вместе с пробелом перед ним. Латиницу — только сразу после русского слова с заглавной: так пишут имена,
/// а «аниме [Oshi no Ko]» — название. `[1]`, `[2024]` и русский текст в скобках остаются.
fn strip_original_names(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let inner = &rest[start + 1..];
        let end = inner
            .find(['[', ']'])
            .filter(|end| inner[*end..].starts_with(']'));
        let original = end.is_some_and(|end| {
            let name = &inner[..end];
            !name.contains(is_cyrillic)
                && (name.contains(is_east_asian)
                    || name.contains(|c: char| c.is_ascii_alphabetic()) && ends_with_name(&out))
        });
        match end.filter(|_| original) {
            Some(end) => {
                out.truncate(out.trim_end().len());
                rest = &inner[end + 1..];
            }
            None => {
                out.push('[');
                rest = inner;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Последнее слово — русское и с заглавной буквы.
fn ends_with_name(s: &str) -> bool {
    let word = s
        .trim_end()
        .rsplit(|c: char| !is_cyrillic(c) && c != '-')
        .next()
        .unwrap_or_default();
    word.chars().next().is_some_and(char::is_uppercase)
}

/// Неразрывные пробелы и табуляции — обычные, невидимые знаки убираем, подряд идущие пробелы и пустые строки сжимаем.
fn tidy_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut empty = 0;
    for line in s.lines() {
        let line: String = line
            .chars()
            .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{ad}' | '\u{feff}'))
            .collect();
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        empty = if line.is_empty() { empty + 1 } else { 0 };
        if empty < 2 {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out.trim().to_string()
}

fn strip_bb(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        match after.find(']') {
            Some(end) if end <= 120 && looks_like_tag(&after[1..end]) => {
                rest = &after[end + 1..];
                if let Some(name) = lone_name(&after[1..end], rest) {
                    out.push_str(&name);
                }
            }
            _ => {
                out.push('[');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Короткая запись ссылки, без текста и закрывающего тега: `[character=178715 дзимпати-эго]` — Shikimori сам подставляет имя. Берём его из слова после
/// номера («Дзимпати Эго»), иначе в предложении осталась бы дыра. `after` — текст за тегом: по нему видно, есть ли закрывающий.
fn lone_name(tag: &str, after: &str) -> Option<String> {
    let (kind, value) = tag.split_once('=')?;
    let (id, slug) = value.split_once(' ')?;
    if !matches!(kind, "character" | "person" | "anime" | "manga" | "ranobe")
        || !id.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let close = after.find(&format!("[/{kind}]"));
    let next = after.find(&format!("[{kind}="));
    let paired = close.is_some_and(|c| next.is_none_or(|n| c < n));
    (!paired).then(|| {
        let words = slug.split(['-', ' ']).filter(|w| !w.is_empty());
        let capitalized = words.map(|w| {
            let mut c = w.chars();
            let first = c.next().into_iter().flat_map(char::to_uppercase);
            first.chain(c).collect::<String>()
        });
        capitalized.collect::<Vec<_>>().join(" ")
    })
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
    fn original_names_and_wiki_brackets_are_removed() {
        for (raw, clean) in [
            (
                "Скучающий [[Синигами]] Рюк [リューク] бросает",
                "Скучающий Синигами Рюк бросает",
            ),
            ("Кэна Канэки [金木 研], но", "Кэна Канэки, но"),
            (
                "вроде Сёи [Shouya Ishida] и Леви [Levi].",
                "вроде Сёи и Леви.",
            ),
            (
                "[[Повелитель тьмы]] Садао [真奥 貞夫 / サタン・ジャコブ] был",
                "Повелитель тьмы Садао был",
            ),
            ("бригады [[SOS]] и [[sos]]", "бригады SOS и sos"),
            // не имена
            (
                "аниме [Oshi no Ko] [2023] [1]",
                "аниме [Oshi no Ko] [2023] [1]",
            ),
            ("[Инициал Ди: Стадия первая]", "[Инициал Ди: Стадия первая]"),
            ("сезонов, «[Инициал Ди]»", "сезонов, «Инициал Ди»"),
            ("незакрытая [скобка", "незакрытая [скобка"),
            ("[[незакрытая", "[[незакрытая"),
        ] {
            assert_eq!(clean_description(raw), clean, "{raw}");
        }
    }

    #[test]
    fn a_link_without_text_becomes_the_name() {
        for (raw, clean) in [
            (
                "нанимает [character=178715 дзимпати-эго]. Теперь [character=178715 дзимпати-эго]Дзимпати[/character] тренер",
                "нанимает Дзимпати Эго. Теперь Дзимпати тренер",
            ),
            ("из [anime=1535 death-note]", "из Death Note"),
            ("[character=43670]Банри[/character]", "Банри"),
            ("[character=43670] без имени", "без имени"),
        ] {
            assert_eq!(clean_description(raw), clean, "{raw}");
        }
    }

    #[test]
    fn spaces_are_tidied_but_paragraphs_stay() {
        assert_eq!(
            clean_description("один\u{a0}два  три\u{200e}.\r\n\n\n\nабзац \nстрока"),
            "один два три.\n\nабзац\nстрока"
        );
    }

    #[test]
    fn names_are_normalized_like_the_database_column() {
        assert_eq!(normalize("  ЁЖИК   в Тумане "), "ежик в тумане");
    }
}
