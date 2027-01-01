//! «Другие названия» тайтла: как ещё его называют и ищут. «Лето, когда погас свет» многие знают как «Лето, когда умер Хикару», и без второго названия
//! на странице её не находят. Берём то, что уже прислали источники (`catalog.title_names`).

use std::collections::HashSet;

use sqlx::PgPool;

use super::language::RUSSIAN;

const MAX: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Script {
    Cyrillic,
    Latin,
    /// Японское, китайское или корейское письмо: оригинал.
    Native,
}

/// Письмо названия; `None` — читателю оно ничего не скажет (арабское, тайское) или букв в нём нет.
fn script(name: &str) -> Option<Script> {
    let mut found = None;
    for c in name.chars().filter(|c| c.is_alphabetic()) {
        let one = match c {
            '\u{400}'..='\u{52F}' => Script::Cyrillic,
            '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF66}'..='\u{FF9F}'
            | '\u{AC00}'..='\u{D7AF}'
            | '々' => Script::Native,
            _ if c < '\u{250}' || ('\u{1E00}'..='\u{1EFF}').contains(&c) => Script::Latin,
            // греческие и прочие буквы встречаются в названиях как значки
            _ if ('\u{370}'..='\u{3FF}').contains(&c) => continue,
            _ => return None,
        };
        // русское название с латинским словом — русское, японское с латинским — японское
        found = Some(match found {
            None | Some(Script::Latin) => one,
            Some(seen) => seen,
        });
    }
    found
}

/// Названия, которые отличаются только регистром и знаками, — одно и то же.
fn key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'ё' { 'е' } else { c })
        .collect()
}

/// Что показать на языке `lang`: сначала названия на нём, затем латиницей и одно оригинальное. Русское письмо — только по-русски.
fn pick(lang: &str, shown: &[&str], known: Vec<String>) -> Vec<String> {
    let mut seen: HashSet<String> = shown.iter().map(|n| key(n)).collect();
    let mut list: Vec<(Script, String)> = known
        .into_iter()
        .filter_map(|n| Some((script(&n)?, n)))
        .filter(|(s, n)| {
            (*s != Script::Cyrillic || lang == RUSSIAN) && !key(n).is_empty() && seen.insert(key(n))
        })
        .collect();
    list.sort_by_key(|(s, _)| *s);
    let natives = list.iter().filter(|(s, _)| *s == Script::Native).count();
    list.truncate(list.len() - natives.saturating_sub(1));
    // оригинальное не теряем, даже если других больше предела
    if let Some(native) = list.pop_if(|(s, _)| *s == Script::Native) {
        list.truncate(MAX - 1);
        list.push(native);
    }
    list.truncate(MAX);
    list.into_iter().map(|(_, n)| n).collect()
}

/// Другие названия тайтла для человека с языком `lang`; `shown` — те, что на странице уже есть.
pub async fn of_title(
    db: &PgPool,
    lang: &str,
    title_id: i64,
    shown: &[&str],
) -> Result<Vec<String>, sqlx::Error> {
    let known =
        sqlx::query_scalar("select name from catalog.title_names where title_id = $1 order by id")
            .bind(title_id)
            .fetch_all(db)
            .await?;
    Ok(pick(lang, shown, known))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(lang: &str, shown: &[&str], known: &[&str]) -> Vec<String> {
        pick(lang, shown, known.iter().map(|n| n.to_string()).collect())
    }

    const HIKARU: [&str; 8] = [
        "Лето, когда погас свет",
        "Hikaru ga Shinda Natsu",
        "The Summer Hikaru Died",
        "光が死んだ夏",
        "ひかるがしんだなつ",
        "Лето, когда умер Хикару",
        "HIKARU GA SHINDA NATSU!",
        "ฤดูร้อนที่ฮิคารุจากไป",
    ];

    #[test]
    fn a_reader_sees_the_names_of_his_language_first() {
        assert_eq!(
            names(
                "ru",
                &["Лето, когда погас свет", "Hikaru ga Shinda Natsu"],
                &HIKARU
            ),
            [
                "Лето, когда умер Хикару",
                "The Summer Hikaru Died",
                "光が死んだ夏"
            ]
        );
        assert_eq!(
            names(
                "en",
                &["The Summer Hikaru Died", "Hikaru ga Shinda Natsu"],
                &HIKARU
            ),
            ["光が死んだ夏"],
            "русского на английской странице нет"
        );
    }

    #[test]
    fn a_long_list_is_cut_but_keeps_the_original() {
        let many: Vec<String> = (0..30)
            .map(|i| format!("Name {i}"))
            .chain(["原題".to_string()])
            .collect();
        let list = pick("en", &[], many);
        assert_eq!(list.len(), MAX);
        assert_eq!(list.last().unwrap(), "原題");
    }

    #[test]
    fn a_mixed_name_belongs_to_its_own_letters() {
        assert_eq!(
            script("Истребитель демонов: Kimetsu no Yaiba"),
            Some(Script::Cyrillic)
        );
        assert_eq!(script("TVアニメ"), Some(Script::Native));
        assert_eq!(script("Steins;Gate 0"), Some(Script::Latin));
        assert_eq!(script("86"), None);
    }
}
