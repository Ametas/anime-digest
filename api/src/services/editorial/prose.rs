//! Оформление постов, которые целиком пишет модель: главное цитатой, части с подзаголовками, список, последняя фраза маскота с тире и курсивом.
//! Блоки разделяет черта.
//! Модель размечает части словами («Коротко:», «== Подзаголовок ==», «Итог:»), а разметку Telegram ставит код: так ответ остаётся простым
//! текстом и проходит обычные проверки. Метки пропущены — абзацы выходят как есть.
use super::card::DIVIDER;
use crate::services::channel_voice::escape;

/// Как размечать ответ. Что писать в каждой части, говорит рубрика.
pub(super) const MARKS: &str = "Каждую часть отделяй пустой строкой и размечай только так: главная мысль начинается с «Коротко: », подзаголовок стоит отдельной строкой \
между знаками равенства: «== Подзаголовок ==», пункт списка начинается с «- », последняя фраза начинается с «Итог: ». Подзаголовок — от одного до четырёх слов по делу, \
не общие слова вроде «Введение» или «Подробности». ";

enum Part<'a> {
    Lead(&'a str),
    Head(&'a str),
    Item(&'a str),
    /// Довод в посте с мнением: отдельный абзац, а не строка списка.
    Point(&'a str),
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
    let (Part::Lead(t)
    | Part::Head(t)
    | Part::Item(t)
    | Part::Point(t)
    | Part::Text(t)
    | Part::Closing(t)) = part;
    (!t.is_empty()).then_some(part)
}

/// Разбит ли ответ на части: сплошной текст в канале не читают.
pub(super) fn divided(body: &str) -> bool {
    body.split("\n\n")
        .filter_map(part)
        .any(|p| matches!(p, Part::Lead(_) | Part::Head(_)))
}

/// Простой текст для истории и Rich Markdown. Абзацы разделены пустой строкой.
pub(super) fn render(body: &str) -> (String, String) {
    compose(&body.split("\n\n").filter_map(part).collect::<Vec<_>>())
}

/// Пост с мнением: пункты выходят абзацами, от сценки их отделяет черта (решение владельца 24.12.2026: список здесь смотрится анкетой).
pub(super) fn render_opinion(body: &str) -> (String, String) {
    let points = |p| match p {
        Part::Item(t) => Part::Point(t),
        other => other,
    };
    compose(
        &body
            .split("\n\n")
            .filter_map(part)
            .map(points)
            .collect::<Vec<_>>(),
    )
}

fn compose(parts: &[Part<'_>]) -> (String, String) {
    let (mut plain, mut rich) = (String::new(), String::new());
    for (i, part) in parts.iter().enumerate() {
        let before = i.checked_sub(1).map(|i| &parts[i]);
        let gap = match (before, part) {
            (None, _) => "",
            (Some(Part::Item(_)), Part::Item(_))
            | (Some(Part::Head(_)), Part::Text(_) | Part::Point(_)) => "\n",
            _ => "\n\n",
        };
        plain.push_str(gap);
        rich.push_str(match (before, part) {
            // подзаголовок и его текст — один абзац с переносом, чтобы не отрывались друг от друга
            (Some(Part::Head(_)), Part::Text(_) | Part::Point(_)) => "  \n",
            (Some(_), Part::Head(_) | Part::Closing(_)) => DIVIDER,
            (Some(Part::Text(_) | Part::Lead(_)), Part::Point(_)) => DIVIDER,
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
                let (plain_item, rich_item) = item(t);
                plain.push_str(&format!("• {plain_item}"));
                rich.push_str(&format!("- {rich_item}"));
            }
            Part::Point(t) => {
                // в списке точку в конце обычно не ставят, а абзацу она нужна
                let stop = if t.ends_with(['.', '!', '?', '…', '»', ')']) {
                    ""
                } else {
                    "."
                };
                plain.push_str(&format!("{t}{stop}"));
                rich.push_str(&format!("{}{stop}", escape(t)));
            }
            Part::Text(t) => {
                plain.push_str(t);
                rich.push_str(&escape(t));
            }
            Part::Closing(t) => {
                // модель могла поставить тире сама
                let t = t.trim_start_matches(['—', '–', '-', ' ']);
                plain.push_str(&format!("— {t}"));
                rich.push_str(&format!("*— {}*", escape(t)));
            }
        }
    }
    (plain, rich)
}

/// Подписи-вопросы читаются как анкета, поэтому у пунктов обычные названия.
fn label(raw: &str) -> &str {
    let known = raw.to_lowercase();
    match known.trim() {
        "где" | "где покажут" | "где смотреть" | "где выйдет" => {
            "Показ"
        }
        "когда" | "когда выйдет" | "когда покажут" | "дата" => {
            "Премьера"
        }
        "где объявили" | "где анонсировали" => "Анонс",
        "кто озвучивает" | "актёры" => "В ролях",
        "кто делает" => "Студия",
        _ => raw,
    }
}

/// «Когда: 4 июня.» — «Премьера: 4 июня», подпись жирным.
fn item(text: &str) -> (String, String) {
    let text = text.trim_end_matches('.');
    match text.split_once(": ") {
        Some((raw, value)) if raw.chars().count() <= 30 => {
            let label = label(raw);
            (
                format!("{label}: {value}"),
                format!("**{}:** {}", escape(label), escape(value)),
            )
        }
        _ => (text.to_owned(), escape(text)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marked_parts_become_a_quote_headings_a_list_and_a_closing_line() {
        let body = "Коротко: рисуют *только* рот.\n\n== Зачем это нужно ==\n\nТак дешевле.\n\n- Где: в кинотеатрах.\n\n- Просто пункт\n\n== Ещё ==\n\nТекст.\n\nИтог: Экономия с характером.";
        let (plain, rich) = render(body);
        assert_eq!(
            rich,
            "> рисуют \\*только\\* рот.\n\n---\n\n**Зачем это нужно**  \nТак дешевле.\n\n- **Показ:** в кинотеатрах\n- Просто пункт\n\n---\n\n\
**Ещё**  \nТекст.\n\n---\n\n*— Экономия с характером.*"
        );
        assert_eq!(
            plain,
            "рисуют *только* рот.\n\nЗачем это нужно\nТак дешевле.\n\n• Показ: в кинотеатрах\n• Просто пункт\n\nЕщё\nТекст.\n\n— Экономия с характером."
        );
    }

    #[test]
    fn points_of_an_opinion_are_paragraphs_between_dividers() {
        let body = "Коротко: даю шанс!\n\n== Вторая серия ==\n\nЯ кричал на экран.\n\n- Есть деталь? Смотрю дальше!\n\n- Скучно, закрываю\n\nИтог: А ты?";
        let (plain, rich) = render_opinion(body);
        assert_eq!(
            rich,
            "> даю шанс\\!\n\n---\n\n**Вторая серия**  \nЯ кричал на экран.\n\n---\n\nЕсть деталь? Смотрю дальше\\!\n\nСкучно, закрываю.\n\n---\n\n*— А ты?*"
        );
        assert!(
            plain.contains("экран.\n\nЕсть деталь? Смотрю дальше!\n\nСкучно, закрываю.\n\n— А ты?")
        );
    }

    #[test]
    fn an_unmarked_answer_stays_as_paragraphs() {
        let body = "Первый абзац.\n\nВторой: с двоеточием.";
        assert_eq!(render(body), (body.to_owned(), body.to_owned()));
        assert!(!divided(body) && divided("Коротко: суть.\n\nТекст."));
        assert_eq!(render("Итог: — Уже с тире.").1, "*— Уже с тире.*");
        assert_eq!(item("Студия: OLM.").1, "**Студия:** OLM");
        // пустые метки не оставляют пустых строк
        assert_eq!(render("Коротко:\n\n== ==\n\nТекст.").1, "Текст.");
    }
}
