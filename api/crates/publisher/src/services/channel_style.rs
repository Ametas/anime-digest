//! Правка черновика маскота по найденным приметам машинного текста (`anime_mascots::speech`). Модель плохо держит запреты, пока сочиняет, зато
//! хорошо исправляет конкретные места, поэтому проверка кодом и второй короткий запрос дают больше, чем длинный список «нельзя».
use super::channel_voice::{SELF, ask_within};
use crate::services::llm::{Llm, ModelSpec};
use anime_mascots::{Mascot, speech::Tells};
use std::time::Duration;

/// Сколько ждать правку. Исходный текст уже годен, поэтому долго не ждём.
const PATIENCE: Duration = Duration::from_secs(45);

const EDIT: &str = "Перед тобой твой черновик. Перепиши его так, чтобы пропали перечисленные приметы машинного текста, и читалось, будто ты это говоришь вслух. \
Не меняй один знак на другой, например тире на двоеточие или дефис: перестрой саму фразу. Смысл, факты, числа и имена сохрани, длину оставь примерно той же. \
Темперамент свой оставь: восклицания, жесты, подколки и обращения к читателю не сглаживай. Новых мыслей и фактов не добавляй. Метки частей («Коротко: », «== Подзаголовок ==», «- », «Итог: »), номера строк и пустые строки между частями \
оставь на месте. Ответь только исправленным текстом.";

/// Правка черновика его же автором. Возвращает текст, в котором примет меньше и который проходит те же проверки (`accept`), иначе черновик.
pub(super) async fn polish(
    llm: &Llm,
    model: &ModelSpec,
    author: Mascot,
    draft: String,
    accept: impl Fn(&str) -> Option<String>,
) -> String {
    let found = author.tells(&draft);
    if found.weight == 0 {
        return draft;
    }
    let Some(answer) = rewrite(llm, model, author, &draft, &found).await else {
        return draft;
    };
    let better = accept(&answer).filter(|t| author.tells(t).weight < found.weight);
    tracing::info!(
        model = %model.id,
        before = found.weight,
        after = better.as_deref().map(|t| author.tells(t).weight),
        "channel style: draft edited"
    );
    better.unwrap_or(draft)
}

/// Запрос правки; `None` — модель не ответила.
pub(super) async fn rewrite(
    llm: &Llm,
    model: &ModelSpec,
    author: Mascot,
    draft: &str,
    found: &Tells,
) -> Option<String> {
    let system = vec![author.character().prompt(), format!("{EDIT} {SELF}")];
    let text = format!(
        "Черновик:\n{draft}\n\nЧто исправить:\n- {}",
        found.notes.join("\n- ")
    );
    ask_within(PATIENCE, llm, model, system, text).await.ok()
}
