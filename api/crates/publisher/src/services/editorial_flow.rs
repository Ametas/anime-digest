//! Переходы очереди модерации редакции.
//!
//! Чистые функции без SQL и побочных эффектов: вызывающий код применяет их внутри
//! транзакции и проверяет права. Любой неизвестный вход даёт `None` (fail closed).

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum EditorialState {
    Queued,
    Preparing,
    Failed,
    Ready,
    Testing,
    Tested,
    Reviewing,
    Waiting,
    Approved,
    PublishReady,
    Publishing,
    Published,
    Uncertain,
    Rejected,
    Superseded,
    Expired,
}
use EditorialState::*;

/// Максимальная длина заметки модератора (проверяется только для `rewrite`).
const MAX_NOTE_CHARS: usize = 500;

/// Следующее состояние очереди по действию модератора.
///
/// `action`: `approve`, `publish`, `reject`, `author`, `rewrite`, `reselect`, `reframe`; у теста решать нечего, можно только сменить кадры (`reframe`).
pub fn decision(
    state: EditorialState,
    action: &str,
    note: &str,
    test: bool,
) -> Option<EditorialState> {
    if !valid_note(action, note) {
        return None;
    }
    if test {
        return (state == Tested && action == "reframe").then_some(Queued);
    }
    match (state, action) {
        // Новый набор из очереди: подтверждение идёт по расписанию, публикация — сразу.
        (Waiting, "approve") => Some(Approved),
        (Waiting, "publish") => Some(PublishReady),
        (Waiting, "reject") => Some(Rejected),
        (Waiting, "author" | "rewrite" | "reselect" | "reframe") => Some(Queued),
        // Одобренный набор: отмена или новая версия аннулируют одобрение, можно опубликовать сразу.
        (Approved, "reject") => Some(Rejected),
        (Approved, "publish") => Some(PublishReady),
        (Approved, "author" | "rewrite" | "reselect" | "reframe") => Some(Queued),
        _ => None,
    }
}

/// Можно ли убрать версию из очереди: она ждёт сборки, отправки или решения. Пока бот отправляет сообщение, поздно.
pub fn withdrawable(state: EditorialState) -> bool {
    matches!(
        state,
        Queued | Preparing | Ready | Waiting | Approved | PublishReady
    )
}

/// Следующее состояние перед доставкой выпуска.
///
/// Тестовый выпуск уходит в `testing` сразу, без канала. Боевой — в `reviewing` при готовом канале,
/// одобренный — в `publishing` при готовом канале и наступившем сроке, а `publish_ready` — сразу при
/// готовом канале, независимо от расписания.
pub fn delivery(
    state: EditorialState,
    test: bool,
    channel_ready: bool,
    due: bool,
) -> Option<EditorialState> {
    if test {
        return (state == Ready).then_some(Testing);
    }
    match state {
        Ready if channel_ready => Some(Reviewing),
        Approved if channel_ready && due => Some(Publishing),
        PublishReady if channel_ready => Some(Publishing),
        _ => None,
    }
}

/// Чем закончилась отправка сообщения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// Telegram точно не принял сообщение (явный отказ) или до него не дошло: повтор безопасен.
    Refused,
    /// Ответа нет: сообщение могло дойти.
    Unknown,
}

/// Подтверждение доставки сообщения.
///
/// Тест и превью при любой неудаче возвращаются в очередь: второе сообщение в теме модерации безвредно. Публикацию повторяем только после
/// явного отказа; неизвестный результат становится `uncertain`, чтобы в канале не появился дубль.
pub fn ack(state: EditorialState, test: bool, outcome: Outcome) -> Option<EditorialState> {
    let (delivered, retry, unknown) = match (state, test) {
        (Testing, true) => (Tested, Ready, Ready),
        (Reviewing, false) => (Waiting, Ready, Ready),
        (Publishing, false) => (Published, PublishReady, Uncertain),
        _ => return None,
    };
    Some(match outcome {
        Outcome::Sent => delivered,
        Outcome::Refused => retry,
        Outcome::Unknown => unknown,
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

    #[test]
    fn a_sent_test_can_only_change_its_frames() {
        assert_eq!(decision(Tested, "reframe", "", true), Some(Queued));
        assert_eq!(decision(Testing, "reframe", "", true), None);
        assert_eq!(decision(Tested, "publish", "", true), None);
        assert_eq!(decision(Waiting, "reframe", "", false), Some(Queued));
        assert_eq!(decision(Published, "reframe", "", false), None);
    }

    const STATES: [EditorialState; 16] = [
        Queued,
        Preparing,
        Failed,
        Ready,
        Testing,
        Tested,
        Reviewing,
        Waiting,
        Approved,
        PublishReady,
        Publishing,
        Published,
        Uncertain,
        Rejected,
        Superseded,
        Expired,
    ];
    const ACTIONS: [&str; 7] = [
        "approve", "publish", "reject", "author", "rewrite", "reselect", "bogus",
    ];

    fn check_decision(
        table: &[(EditorialState, &str, Option<EditorialState>)],
        test: bool,
    ) -> usize {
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
                    "decision({state:?}, {action}, test={test})"
                );
                checked += 1;
            }
        }
        checked
    }

    #[test]
    fn decision_table() {
        let table = [
            (Waiting, "approve", Some(Approved)),
            (Waiting, "publish", Some(PublishReady)),
            (Waiting, "reject", Some(Rejected)),
            (Waiting, "author", Some(Queued)),
            (Waiting, "rewrite", Some(Queued)),
            (Waiting, "reselect", Some(Queued)),
            (Approved, "reject", Some(Rejected)),
            (Approved, "publish", Some(PublishReady)),
            (Approved, "author", Some(Queued)),
            (Approved, "rewrite", Some(Queued)),
            (Approved, "reselect", Some(Queued)),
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
        let max = "я".repeat(500);
        assert_eq!(decision(Waiting, "rewrite", &max, false), Some(Queued));
        let over = "я".repeat(501);
        assert_eq!(decision(Waiting, "rewrite", &over, false), None);
        assert_eq!(
            decision(Waiting, "rewrite", "строка\n\tтаб\r", false),
            Some(Queued)
        );
        for bad in [
            "\0", "a\0b", "\x01", "\x1b[31m", "\u{7f}", "\u{85}", "\u{9f}",
        ] {
            assert_eq!(
                decision(Waiting, "rewrite", bad, false),
                None,
                "rewrite note {bad:?}"
            );
        }
        // Заметка разрешена только для rewrite: у остальных действий она должна быть пустой.
        for action in ["approve", "publish", "reject", "author", "reselect"] {
            assert_eq!(
                decision(Waiting, action, "заметка", false),
                None,
                "note rejected for {action}"
            );
        }
    }

    #[test]
    fn delivery_table() {
        let table: &[(EditorialState, bool, bool, bool, Option<EditorialState>)] = &[
            (Ready, true, false, false, Some(Testing)),
            (Ready, true, true, false, Some(Testing)),
            (Ready, true, false, true, Some(Testing)),
            (Ready, true, true, true, Some(Testing)),
            (Ready, false, true, false, Some(Reviewing)),
            (Ready, false, true, true, Some(Reviewing)),
            (Ready, false, false, true, None),
            (Approved, false, true, true, Some(Publishing)),
            (Approved, false, false, true, None),
            (Approved, false, true, false, None),
            (PublishReady, false, true, true, Some(Publishing)),
            (PublishReady, false, false, true, None),
            (PublishReady, false, true, false, Some(Publishing)),
            (Approved, true, true, true, None),
            (PublishReady, true, true, true, None),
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
                            "delivery({state:?}, test={test}, channel={channel_ready}, due={due})"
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
        use Outcome::*;
        let table = [
            (Testing, true, [Tested, Ready, Ready]),
            (Reviewing, false, [Waiting, Ready, Ready]),
            (Publishing, false, [Published, PublishReady, Uncertain]),
        ];
        for &state in &STATES {
            for test in [false, true] {
                let expected = table
                    .iter()
                    .find(|&&(s, t, _)| s == state && t == test)
                    .map(|&(_, _, next)| next);
                for (i, outcome) in [Sent, Refused, Unknown].into_iter().enumerate() {
                    assert_eq!(
                        ack(state, test, outcome),
                        expected.map(|next| next[i]),
                        "ack({state:?}, {test}, {outcome:?})"
                    );
                }
            }
        }
    }
}
