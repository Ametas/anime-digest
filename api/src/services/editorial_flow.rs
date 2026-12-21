//! Переходы очереди модерации «Теперь можно смотреть залпом».
//!
//! Чистые функции без SQL и побочных эффектов: вызывающий код применяет их внутри
//! транзакции и проверяет права. Любой неизвестный вход даёт `None` (fail closed).

/// Максимальная длина заметки модератора (проверяется только для `rewrite`).
const MAX_NOTE_CHARS: usize = 500;

/// Следующее состояние очереди по действию модератора.
///
/// `action`: `approve`, `publish`, `reject`, `author`, `rewrite`.
pub fn decision(state: &str, action: &str, note: &str, test: bool) -> Option<&'static str> {
    if test || !valid_note(action, note) {
        return None;
    }
    match (state, action) {
        // Новый набор из очереди: подтверждение идёт по расписанию, публикация — сразу.
        ("waiting", "approve") => Some("approved"),
        ("waiting", "publish") => Some("publish_ready"),
        ("waiting", "reject") => Some("rejected"),
        ("waiting", "author" | "rewrite") => Some("queued"),
        // Одобренный набор: отмена или новая версия аннулируют одобрение, можно опубликовать сразу.
        ("approved", "reject") => Some("rejected"),
        ("approved", "publish") => Some("publish_ready"),
        ("approved", "author" | "rewrite") => Some("queued"),
        _ => None,
    }
}

/// Следующее состояние перед доставкой выпуска.
///
/// Тестовый выпуск уходит в `testing` сразу, без канала. Боевой — в `reviewing` при готовом канале,
/// одобренный — в `publishing` при готовом канале и наступившем сроке, а `publish_ready` — сразу при
/// готовом канале, независимо от расписания.
pub fn delivery(state: &str, test: bool, channel_ready: bool, due: bool) -> Option<&'static str> {
    if test {
        return (state == "ready").then_some("testing");
    }
    match state {
        "ready" if channel_ready => Some("reviewing"),
        "approved" if channel_ready && due => Some("publishing"),
        "publish_ready" if channel_ready => Some("publishing"),
        _ => None,
    }
}

/// Подтверждение доставки сообщения.
///
/// `message_id == 0` — неизвестный результат отправки: состояние становится `uncertain`,
/// чтобы автоматический повтор был запрещён. Отрицательный идентификатор недопустим.
pub fn ack(state: &str, test: bool, message_id: i32) -> Option<&'static str> {
    if message_id < 0 {
        return None;
    }
    let delivered = match (state, test) {
        ("testing", true) => "tested",
        ("reviewing", false) => "waiting",
        ("publishing", false) => "published",
        _ => return None,
    };
    Some(if message_id == 0 {
        "uncertain"
    } else {
        delivered
    })
}

fn valid_note(action: &str, note: &str) -> bool {
    if action != "rewrite" {
        return note.is_empty();
    }
    note.chars().count() <= MAX_NOTE_CHARS && note.chars().all(valid_note_char)
}

/// Переносы, табуляция и обычные печатные символы допустимы; NUL и прочие управляющие — нет.
fn valid_note_char(c: char) -> bool {
    !c.is_control() || matches!(c, '\n' | '\r' | '\t')
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATES: [&str; 11] = [
        "queued",
        "waiting",
        "approved",
        "publish_ready",
        "rejected",
        "ready",
        "testing",
        "reviewing",
        "publishing",
        "uncertain",
        "unknown",
    ];
    const ACTIONS: [&str; 6] = ["approve", "publish", "reject", "author", "rewrite", "bogus"];

    fn check_decision(table: &[(&str, &str, Option<&'static str>)], test: bool) -> usize {
        let mut checked = 0;
        for &state in &STATES {
            for &action in &ACTIONS {
                let expected = if test {
                    None
                } else {
                    table
                        .iter()
                        .find(|&&(s, a, _)| s == state && a == action)
                        .and_then(|&(_, _, next)| next)
                };
                assert_eq!(
                    decision(state, action, "", test),
                    expected,
                    "decision({state}, {action}, test={test})"
                );
                checked += 1;
            }
        }
        checked
    }

    #[test]
    fn decision_table() {
        let table = [
            ("waiting", "approve", Some("approved")),
            ("waiting", "publish", Some("publish_ready")),
            ("waiting", "reject", Some("rejected")),
            ("waiting", "author", Some("queued")),
            ("waiting", "rewrite", Some("queued")),
            ("approved", "reject", Some("rejected")),
            ("approved", "publish", Some("publish_ready")),
            ("approved", "author", Some("queued")),
            ("approved", "rewrite", Some("queued")),
        ];
        let live = check_decision(&table, false);
        let test = check_decision(&table, true);
        assert_eq!(
            (live, test),
            (STATES.len() * ACTIONS.len(), STATES.len() * ACTIONS.len())
        );
    }

    #[test]
    fn decision_rewrite_note() {
        let max = "я".repeat(MAX_NOTE_CHARS);
        assert_eq!(decision("waiting", "rewrite", &max, false), Some("queued"));
        let over = "я".repeat(MAX_NOTE_CHARS + 1);
        assert_eq!(decision("waiting", "rewrite", &over, false), None);
        assert_eq!(
            decision("waiting", "rewrite", "строка\n\tтаб\r", false),
            Some("queued")
        );
        for bad in [
            "\0", "a\0b", "\x01", "\x1b[31m", "\u{7f}", "\u{85}", "\u{9f}",
        ] {
            assert_eq!(
                decision("waiting", "rewrite", bad, false),
                None,
                "rewrite note {bad:?}"
            );
        }
        // Заметка разрешена только для rewrite: у остальных действий она должна быть пустой.
        for action in ["approve", "publish", "reject", "author"] {
            assert_eq!(
                decision("waiting", action, "заметка", false),
                None,
                "note rejected for {action}"
            );
            assert_eq!(
                decision("waiting", action, "", false).is_some(),
                true,
                "empty note accepted for {action}"
            );
        }
    }

    #[test]
    fn delivery_table() {
        let table: &[(&str, bool, bool, bool, Option<&str>)] = &[
            ("ready", true, false, false, Some("testing")),
            ("ready", true, true, false, Some("testing")),
            ("ready", true, false, true, Some("testing")),
            ("ready", true, true, true, Some("testing")),
            ("ready", false, true, false, Some("reviewing")),
            ("ready", false, true, true, Some("reviewing")),
            ("ready", false, false, true, None),
            ("approved", false, true, true, Some("publishing")),
            ("approved", false, false, true, None),
            ("approved", false, true, false, None),
            ("publish_ready", false, true, true, Some("publishing")),
            ("publish_ready", false, false, true, None),
            ("publish_ready", false, true, false, Some("publishing")),
            ("approved", true, true, true, None),
            ("publish_ready", true, true, true, None),
        ];
        let mut checked = 0;
        for &state in &STATES {
            for test in [false, true] {
                for channel_ready in [false, true] {
                    for due in [false, true] {
                        let expected = table
                            .iter()
                            .find(|&&(s, t, c, d, _)| {
                                s == state && t == test && c == channel_ready && d == due
                            })
                            .and_then(|&(_, _, _, _, next)| next);
                        assert_eq!(
                            delivery(state, test, channel_ready, due),
                            expected,
                            "delivery({state}, test={test}, channel={channel_ready}, due={due})"
                        );
                        checked += 1;
                    }
                }
            }
        }
        // Покрытие полного перебора: каждое состояние × 2 × 2 × 2.
        assert_eq!(checked, STATES.len() * 8);
    }

    #[test]
    fn ack_table() {
        let table = [
            ("testing", true, "tested"),
            ("reviewing", false, "waiting"),
            ("publishing", false, "published"),
        ];
        let mut checked = 0;
        for &state in &STATES {
            for test in [false, true] {
                let (expected, uncertain) = table
                    .iter()
                    .find(|&&(s, t, _)| s == state && t == test)
                    .map_or((None, None), |&(_, _, next)| {
                        (Some(next), Some("uncertain"))
                    });
                assert_eq!(ack(state, test, 42), expected, "ack({state}, {test}, 42)");
                assert_eq!(ack(state, test, 0), uncertain, "ack({state}, {test}, 0)");
                assert_eq!(ack(state, test, -1), None, "ack({state}, {test}, -1)");
                checked += 3;
            }
        }
        assert_eq!(checked, STATES.len() * 2 * 3);
    }
}
