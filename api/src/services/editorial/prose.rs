//! Оформление постов, которые целиком пишет модель: главное цитатой, части с подзаголовками, список, последняя фраза маскота курсивом.
//! Модель размечает части словами («Коротко:», «== Подзаголовок ==», «Итог:»), а разметку Telegram ставит код: так ответ остаётся простым
//! текстом и проходит обычные проверки. Метки пропущены — абзацы выходят как есть.
use crate::services::channel_voice::escape;

/// Как размечать ответ. Что писать в каждой части, говорит рубрика.
pub(super) const MARKS: &str = "Каждую часть отделяй пустой строкой и размечай только так: главная мысль начинается с «Коротко: », подзаголовок стоит отдельной строкой \
между знаками равенства: «== Подзаголовок ==», пункт списка начинается с «- », последняя фраза начинается с «Итог: ». Подзаголовок — от одного до четырёх слов по делу, \
не общие слова вроде «Введение» или «Подробности». ";

enum Part<'a> {
    Lead(&'a str),
    Head(&'a str),
    Item(&'a str),
    Text(&'a str),
    Closing(&'a str),
}

fn part(paragraph: &str) -> Option<Part<'_>> {
    let p = paragraph.trim();
    let after = |label: &str| p.strip_prefix(label).map(str::trim);
    let part = if let Some(lead) = after("Коротко:") {
        Part::Lead(lead)
    } else if let Some(closing) = after("Итог:") {
        Part::Closing(closing)
    } else if let Some(item) = after("- ").or_else(|| after("• ")) {
        Part::Item(item)
    } else if let Some(head) = p.strip_prefix("==").and_then(|h| h.strip_suffix("==")) {
        Part::Head(head.trim().trim_end_matches([':', '.']))
    } else {
        Part::Text(p)
    };
    let (Part::Lead(t) | Part::Head(t) | Part::Item(t) | Part::Text(t) | Part::Closing(t)) = part;
    (!t.is_empty()).then_some(part)
}

/// Простой текст для истории и Rich Markdown. Абзацы разделены пустой строкой.
pub(super) fn render(body: &str) -> (String, String) {
    let parts: Vec<_> = body.split("\n\n").filter_map(part).collect();
    let (mut plain, mut rich) = (String::new(), String::new());
    for (i, part) in parts.iter().enumerate() {
        let before = i.checked_sub(1).map(|i| &parts[i]);
        let gap = match (before, part) {
            (None, _) => "",
            (Some(Part::Item(_)), Part::Item(_)) | (Some(Part::Head(_)), Part::Text(_)) => "\n",
            _ => "\n\n",
        };
        plain.push_str(gap);
        // подзаголовок и его текст — один абзац с переносом, чтобы не отрывались друг от друга
        rich.push_str(match (before, part) {
            (Some(Part::Head(_)), Part::Text(_)) => "  \n",
            _ => gap,
        });
        match part {
            Part::Lead(t) => {
                plain.push_str(t);
                rich.push_str(&format!("> {}", escape(t)));
            }
            Part::Head(t) => {
                plain.push_str(t);
                rich.push_str(&format!("**{}**", escape(t)));
            }
            Part::Item(t) => {
                plain.push_str(&format!("• {t}"));
                rich.push_str(&format!("- {}", item(t)));
            }
            Part::Text(t) => {
                plain.push_str(t);
                rich.push_str(&escape(t));
            }
            Part::Closing(t) => {
                plain.push_str(t);
                rich.push_str(&format!("*{}*", escape(t)));
            }
        }
    }
    (plain, rich)
}

/// «Когда: 4 июня» — подпись пункта жирным.
fn item(text: &str) -> String {
    match text.split_once(": ") {
        Some((label, value)) if label.chars().count() <= 30 => {
            format!("**{}:** {}", escape(label), escape(value))
        }
        _ => escape(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marked_parts_become_a_quote_headings_a_list_and_a_closing_line() {
        let body = "Коротко: рисуют *только* рот.\n\n== Зачем это нужно ==\n\nТак дешевле.\n\n- Когда: 4 июня\n\n- Просто пункт\n\nИтог: Экономия с характером.";
        let (plain, rich) = render(body);
        assert_eq!(
            rich,
            "> рисуют \\*только\\* рот.\n\n**Зачем это нужно**  \nТак дешевле.\n\n- **Когда:** 4 июня\n- Просто пункт\n\n*Экономия с характером.*"
        );
        assert_eq!(
            plain,
            "рисуют *только* рот.\n\nЗачем это нужно\nТак дешевле.\n\n• Когда: 4 июня\n• Просто пункт\n\nЭкономия с характером."
        );
    }

    #[test]
    fn an_unmarked_answer_stays_as_paragraphs() {
        let body = "Первый абзац.\n\nВторой: с двоеточием.";
        assert_eq!(render(body), (body.to_owned(), body.to_owned()));
        // пустые метки не оставляют пустых строк
        assert_eq!(render("Коротко:\n\n== ==\n\nТекст.").1, "Текст.");
    }
}
