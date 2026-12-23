//! Живая речь в текстах маскотов: правила для модели, поиск примет машинного текста и одна правка по найденному. Модель плохо держит запреты,
//! пока сочиняет, зато хорошо исправляет конкретные места, поэтому проверка кодом и второй короткий запрос дают больше, чем длинный список «нельзя».
use super::channel_voice::{SELF, ask_within};
use crate::services::llm::{Llm, ModelSpec};
use anime_mascots::{Mascot, digest::voice};
use std::time::Duration;

/// Как писать: одно на все тексты маскотов.
pub(super) const LIVE: &str = "Пиши так, как человек пишет знакомым в свой канал, с телефона и между делом. Одна мысль, обычные слова, обычный порядок слов. \
Длинная фраза может стоять рядом с короткой. Точная мелочь лучше общего вывода, а честное признание живее шутки, придуманной ради шутки. \
Характер виден в том, что ты замечаешь и как к этому относишься: не показывай все свои черты сразу и не своди каждый текст к своему ремеслу. \
Когда мысль кончилась, остановись, мораль и афоризм в конце не нужны. По этим приметам узнают текст нейросети, избегай их. \
Тире: почти всегда хватает запятой, точки или союза, в коротком тексте не ставь ни одного. Точка с запятой и двоеточие перед выводом. \
Противопоставления «не просто одно, а другое» и «это не одно, это другое». Вопрос и сразу ответ на него. Три однородных слова подряд для красоты. \
Несколько обрубленных фраз подряд. Общие слова вроде «атмосфера», «погружает», «по-настоящему», «заставляет задуматься».";

/// С чего зайти: без подсказки модель строит все тексты одинаково.
const OPENINGS: [&str; 7] = [
    "заметь одну мелочь и говори только о ней",
    "расскажи, что с тобой было вчера или что собираешься делать вечером",
    "признайся в своей зрительской слабости",
    "по-доброму пожалуйся",
    "поддразни читателя",
    "скажи прямо, что чувствуешь, без шутки",
    "начни с середины мысли, как будто разговор уже идёт",
];

/// Подсказка захода для выпуска; `seed` — что угодно, меняющееся от текста к тексту.
pub(super) fn opening(seed: usize) -> String {
    format!(
        "Заход на этот раз: {}. Если он не ложится на тему, выбери свой.",
        OPENINGS[seed % OPENINGS.len()]
    )
}

/// Сколько ждать правку. Исходный текст уже годен, поэтому долго не ждём.
const PATIENCE: Duration = Duration::from_secs(45);

const EDIT: &str = "Перед тобой твой черновик. Перепиши его так, чтобы пропали перечисленные приметы машинного текста, и читалось, будто ты это говоришь вслух. \
Не меняй один знак на другой, например тире на двоеточие или дефис: перестрой саму фразу. Смысл, факты, числа и имена сохрани, длину оставь примерно той же. \
Новых мыслей, шуток и фактов не добавляй. Метки частей («Коротко: », «== Подзаголовок ==», «- », «Итог: »), номера строк и пустые строки между частями \
оставь на месте. Ответь только исправленным текстом.";

/// Слова и обороты, по которым узнают модель.
const WORN: [&str; 9] = [
    "атмосфер",
    "погружа",
    "по-настоящему",
    "равнодушн",
    "заставляет задуматься",
    "заставляет нас",
    "история о том, как",
    "и это прекрасно",
    "настоящее испытание",
];

/// Найденные приметы: замечания для правки и сколько всего лишнего.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Tells {
    notes: Vec<String>,
    pub weight: usize,
}

impl Tells {
    fn add(&mut self, weight: usize, note: impl FnOnce() -> String) {
        if weight > 0 {
            self.weight += weight;
            self.notes.push(note());
        }
    }

    /// Замечания к строке `n` нумерованного списка.
    pub(super) fn extend(&mut self, n: usize, other: Tells) {
        self.weight += other.weight;
        self.notes
            .extend(other.notes.into_iter().map(|note| format!("{n}. {note}")));
    }
}

/// Приметы машинного текста. Пункты списка с фактами и подзаголовки не смотрим, метки частей не считаем.
pub(super) fn tells(text: &str) -> Tells {
    let prose: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with("==") && !l.starts_with("- ") && !l.starts_with("• "))
        .map(|l| {
            ["Коротко:", "Итог:"]
                .iter()
                .find_map(|m| l.strip_prefix(m))
                .unwrap_or(l)
                .trim()
        })
        .filter(|l| !l.is_empty())
        .collect();
    let size: usize = prose.iter().map(|l| l.chars().count()).sum();
    let count = |marks: &[&str]| -> usize {
        prose
            .iter()
            .map(|l| marks.iter().map(|m| l.matches(m).count()).sum::<usize>())
            .sum()
    };
    let mut found = Tells::default();
    let (dashes, allowed) = (count(&["—", " – ", " - "]), size / 300);
    found.add(dashes.saturating_sub(allowed), || {
        format!("тире: {dashes}, для такого текста хватит {allowed}")
    });
    found.add(count(&[";"]), || "точка с запятой".into());
    // цитату и прямую речь двоеточие вводит законно
    let colons = count(&[": "]) - count(&[": «"]);
    found.add(colons.saturating_sub(size / 500), || {
        format!("двоеточия перед пояснением: {colons}")
    });
    found.add(count(&["…", "..."]).saturating_sub(1), || {
        "многоточий больше одного".into()
    });
    for line in &prose {
        let sentences = sentences(line);
        for s in &sentences {
            found.add(usize::from(contrast(s)), || {
                format!("противопоставление: «{s}»")
            });
        }
        for pair in sentences.windows(2) {
            let answered = rhetorical(pair[0]) && words(pair[1]) <= 4;
            found.add(usize::from(answered), || {
                format!("вопрос и сразу ответ: «{} {}»", pair[0], pair[1])
            });
        }
        let chopped = sentences
            .windows(3)
            .find(|w| w.iter().all(|s| words(s) <= 3));
        found.add(usize::from(chopped.is_some()), || {
            format!(
                "обрубленные фразы подряд: «{}»",
                chopped.map(|w| w.join(" ")).unwrap_or_default()
            )
        });
        let lower = line.to_lowercase();
        for worn in WORN.iter().filter(|w| lower.contains(*w)) {
            found.add(1, || format!("заезженный оборот: «{worn}»"));
        }
    }
    found
}

fn words(s: &str) -> usize {
    s.split_whitespace()
        .filter(|w| w.contains(char::is_alphanumeric))
        .count()
}

fn sentences(line: &str) -> Vec<&str> {
    line.split_inclusive(['.', '!', '?', '…'])
        .map(str::trim)
        .filter(|s| words(s) > 0)
        .collect()
}

/// «А результат?», «Зачем?»: вопрос, заданный ради собственного ответа. «Кофе готов?» обращён к читателю и под это не попадает.
fn rhetorical(sentence: &str) -> bool {
    let s = sentence.to_lowercase();
    s.ends_with('?')
        && words(&s) <= 4
        && ["а ", "и что", "итог", "результат", "почему", "зачем"]
            .iter()
            .any(|start| s.starts_with(start))
}

/// «Не просто X, а Y», «не X, а Y», «это не X, это Y». Поворот к другому лицу («не знаю, а ты?») приёмом не считаем.
fn contrast(sentence: &str) -> bool {
    let s = format!(" {}", sentence.to_lowercase());
    let Some(at) = s.find(" не ") else {
        return false;
    };
    let rest = &s[at + " не ".len()..];
    if rest.starts_with("просто ") || rest.starts_with("только ") {
        return true;
    }
    let turn = |mark: &str| {
        rest.find(mark)
            .filter(|i| rest[..*i].chars().count() <= 40)
            .map(|i| &rest[i + mark.len()..])
    };
    let other = [
        "я", "ты", "вы", "мы", "он", "она", "они", "у", "мне", "тебе", "вам",
    ];
    turn(", а ").is_some_and(|tail| {
        let next = tail.split([' ', '?', ',', '.', '!']).next().unwrap_or("");
        !other.contains(&next)
    }) || (s[..at].ends_with("это") && (turn(", это ").is_some() || turn(" — это ").is_some()))
}

/// Правка черновика его же автором. Возвращает текст, в котором примет меньше и который проходит те же проверки (`accept`), иначе черновик.
pub(super) async fn polish(
    llm: &Llm,
    model: &ModelSpec,
    author: Mascot,
    draft: String,
    accept: impl Fn(&str) -> Option<String>,
) -> String {
    let found = tells(&draft);
    if found.weight == 0 {
        return draft;
    }
    let Some(answer) = rewrite(llm, model, author, &draft, &found).await else {
        return draft;
    };
    let better = accept(&answer).filter(|t| tells(t).weight < found.weight);
    tracing::info!(
        model = %model.id,
        before = found.weight,
        after = better.as_deref().map(|t| tells(t).weight),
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
    let system = vec![voice(author).prompt(), format!("{EDIT} {SELF}")];
    let text = format!(
        "Черновик:\n{draft}\n\nЧто исправить:\n- {}",
        found.notes.join("\n- ")
    );
    ask_within(PATIENCE, llm, model, system, text).await.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(text: &str) -> String {
        tells(text).notes.join("; ")
    }

    #[test]
    fn a_plain_human_text_has_no_tells() {
        for ok in [
            "Вчера хотела лечь пораньше, но серия закончилась на самом интересном.",
            "Не знаю, а ты бы дождался?",
            "Он так и сказал: «Досмотрю и лягу».",
            "Коротко: фильм выйдет летом.\n\n- Студия: Production I.G — филиал\n- Премьера: 4 июня\n\n== Что показали ==\n\nПоказали тизер.\n\nИтог: Жду.",
        ] {
            assert_eq!(tells(ok), Tells::default(), "{ok}");
        }
        // в длинном тексте одно тире не примета
        assert_eq!(
            tells(&format!(
                "{} — и всё.",
                "Слово за слово и так далее ".repeat(12)
            ))
            .weight,
            0
        );
    }

    #[test]
    fn machine_habits_are_named() {
        for (text, note) in [
            ("Дождь за окном — повод остаться дома.", "тире: 1"),
            ("Чай остыл; серия нет.", "точка с запятой"),
            ("Вывод один: пора спать.", "двоеточия"),
            ("Это не погода, это алиби.", "противопоставление"),
            ("Перед нами не просто сиквел.", "противопоставление"),
            (
                "Тут важен не сюжет, а тишина между репликами.",
                "противопоставление",
            ),
            ("А результат? Стоит того.", "вопрос и сразу ответ"),
            ("Сроки сдвинулись. Как всегда. Работаем.", "обрубленные"),
            ("Очень плотная атмосфера.", "заезженный"),
        ] {
            assert!(notes(text).contains(note), "{text}: {}", notes(text));
        }
    }

    /// Модель подражает примерам сильнее, чем слушает правила, поэтому в них самих примет быть не должно.
    #[test]
    fn our_own_lines_are_free_of_what_we_forbid() {
        for m in Mascot::ALL {
            let v = voice(m);
            for line in v.samples.iter().chain(&v.greetings).chain([&v.fallback]) {
                assert_eq!(tells(line), Tells::default(), "{line}");
            }
        }
    }
}
