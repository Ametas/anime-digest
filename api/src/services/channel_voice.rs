//! Голос маскота в постах канала — один на утренний дайджест и рубрики редакции: запрос короткой реплики к модели, проверка ответа,
//! память о прошлых репликах автора, экранирование и подпись. Факты и разметку формирует код: модель пишет только реплику.
use super::{
    channel_memory::{Echo, no_strangers},
    channel_style,
};
use crate::services::llm::{ChatRequest, Llm, LlmError, ModelSpec, Role, Turn};
use anime_mascots::{
    Mascot,
    speech::{self, LIVE},
};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::time::Duration;
use utoipa::ToSchema;

/// Общие правила реплики: одни на всех авторов и важнее образа. Цифры запрещены, потому что ответ с цифрами отбрасывается проверкой
/// (модель не должна путать счётчики), названия и события — потому что модель их не знает и начнёт выдумывать.
pub(super) const RULES: &str = "Одно-два коротких предложения, до двухсот символов, по-русски, в твоём характере и твоими словами. \
Количества называй словами или не называй вовсе, цифрами не пиши. Не здоровайся, не подписывайся. \
Не называй тайтлы, студии и персонажей, не выдумывай новости об аниме, без спойлеров. Мелочи из своего быта можно. Без ссылок, хэштегов, эмодзи и разметки. \
Избегай дежурных оборотов вроде «отличный повод», «не пропустите», «запасайтесь попкорном» и не начинай с «Сегодня». Не повторяй мысль \
и обороты своих прошлых реплик.";

/// Иначе маскот рассказывал бы о себе как о ком-то другом, особенно когда отвечает на обращение коллеги.
pub(super) const SELF: &str = "О себе говори только от первого лица и по имени себя не называй.";

/// Характер подсказывает маскоту образы из его ремесла, а читатель этого ремесла не видит: «заведу отдельную графу» — какую и где?
pub(super) const CLEAR: &str = "Текст должен с первого чтения понять человек, который открыл канал впервые и ничего о тебе не знает. \
Сравнение из своего ремесла или характера тут же договаривай: к чему оно и что ты имеешь в виду. Не намекай на то, чего читатель не видит: \
свои записи, графы, таблицы, папки, планы. Лучше простая мысль, чем загадочная. \
Пример (другая ситуация, не повторяй). Плохо: «Для дождя, пожалуй, заведу отдельную графу» — какую графу, непонятно. \
Хорошо: «Третий дождливый вечер подряд. Кажется, погода тоже за аниме».";

/// Сколько прошлых реплик автора показываем модели.
const RECENT: i64 = 3;
/// Общий предел ожидания модели вместе с повторами клиента. Модели с размышлениями пишут короткую реплику и минуту.
pub(super) const TIMEOUT: Duration = Duration::from_secs(90);

/// Внутри текста поста пользовательские данные не должны создавать ссылки, блоки или столбцы таблицы.
pub(crate) fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.split_whitespace().collect::<Vec<_>>().join(" ").chars() {
        if r#"\|*_~`[]()<>!$=#^"#.contains(c) {
            out.push('\\')
        }
        out.push(c);
    }
    out
}

/// Подпись внизу поста: простой текст и таблица из одной шапки с эмодзи и именем, без строк.
pub(super) fn signature(m: Mascot) -> (String, String) {
    let sign = format!("{} {}", m.icon(), m.name());
    let rich = format!("| {sign} |\n|:---|");
    (sign, rich)
}

/// О чём реплика.
pub(super) struct Ask<'a> {
    pub author: Mascot,
    /// Что это за реплика и где она стоит в посте.
    pub task: &'a str,
    /// Пожелания владельца из настроек (пусто — нет).
    pub wishes: &'a str,
    /// Сводка поста без названий.
    pub facts: String,
    pub recent: &'a [String],
    pub memory: Memory<'a>,
}

/// Пост коллеги, на который можно ответить, и сегодняшний день.
#[derive(Clone, Copy)]
pub(super) struct Memory<'a> {
    pub echo: Option<&'a Echo>,
    pub today: NaiveDate,
    /// Коллега, о котором речь и без памяти: автор поста, на который отвечают «Итоги».
    pub colleague: Option<Mascot>,
}

impl Memory<'_> {
    /// Тёзка коллеги в фактах сделал бы упоминание двусмысленным: тогда не приглашаем.
    fn invite(&self, me: Mascot, facts: &str) -> Option<String> {
        self.echo
            .filter(|e| !e.author.mentioned(facts))
            .map(|e| e.prompt(me, self.today))
    }

    fn allows(&self, text: &str, me: Mascot, facts: &str) -> bool {
        let colleague = self.colleague.or(self.echo.map(|e| e.author));
        no_strangers(text, me, colleague, facts)
    }
}

impl Ask<'_> {
    /// Образ автора, задача с правилами и пожелания — системной частью; сводка и прошлые реплики — сообщением.
    pub(super) fn request(&self) -> ChatRequest {
        let mut system = vec![
            self.author.character().prompt(),
            format!("{} {SELF} {CLEAR} {RULES} {LIVE}", self.task),
        ];
        if !self.wishes.trim().is_empty() {
            system.insert(1, self.wishes.to_owned());
        }
        let mut text = self.facts.clone();
        if let Some(invite) = self.memory.invite(self.author, &self.facts) {
            text.push_str(&invite);
        }
        if !self.recent.is_empty() {
            text.push_str("\nТвои прошлые реплики (не повторяй их):");
            for r in self.recent {
                text.push_str(&format!("\n— {r}"));
            }
        }
        // сводка меняется от поста к посту, день и автор разводят соседние выпуски
        let seed = self.facts.chars().count()
            + self.memory.today.num_days_from_ce().unsigned_abs() as usize
            + self.author as usize;
        text.push_str(&format!("\n{}\nНапиши реплику.", speech::opening(seed)));
        ChatRequest {
            system,
            turns: vec![Turn {
                role: Role::User,
                text,
            }],
            max_tokens: 0,
            effort: None,
        }
    }

    /// Реплика модели или `None`, если модель недоступна либо ответ не прошёл проверку: тогда пост выходит с запасной репликой.
    pub(super) async fn remark(&self, llm: &Llm, model: &ModelSpec) -> Option<String> {
        let text = answer(TIMEOUT, llm, model, self.request()).await.ok()?;
        let accept = |t: &str| clean(t).filter(|t| self.memory.allows(t, self.author, &self.facts));
        let Some(line) = accept(&text) else {
            tracing::warn!(model = %model.id, %text, "channel voice: answer rejected, using template");
            return None;
        };
        Some(channel_style::polish(llm, model, self.author, line, accept).await)
    }
}

/// Почему нет ответа модели.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Silence {
    /// Выбранной модели больше нет среди подключённых.
    Missing,
    /// Не уложилась в срок вместе с повторами при перегрузке.
    Slow,
    /// Весь лимит ответа ушёл на размышления, текста не осталось.
    Exhausted,
    /// Поставщик вернул ошибку.
    Failed,
}

/// Модель не ответила: какая и почему.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{model}: {detail}")]
pub(super) struct Silent {
    pub model: String,
    pub cause: Silence,
    /// Ошибка поставщика без ключа.
    pub detail: String,
}

/// Лимит ответа — общий с ареной, а не под длину реплики: размышления модели входят в него, и короткий лимит кончался до первого слова.
/// Длину текста держат задание и проверки.
async fn answer(
    patience: Duration,
    llm: &Llm,
    model: &ModelSpec,
    mut request: ChatRequest,
) -> Result<String, Silent> {
    request.max_tokens = llm.config().max_output_tokens;
    let silent = |cause, detail: String| {
        tracing::warn!(model = %model.id, ?cause, detail, "channel voice: no answer");
        Silent {
            model: model.id.clone(),
            cause,
            detail,
        }
    };
    let client = llm.tagged("channel").within(patience);
    match tokio::time::timeout(patience, client.chat(model, &request)).await {
        Ok(Ok(reply)) => {
            tracing::info!(model = %model.id, ms = reply.latency_ms, output = reply.usage.output, "channel voice: model answered");
            Ok(reply.text)
        }
        Ok(Err(LlmError::Empty { reason, .. }))
            if matches!(reason.to_lowercase().as_str(), "length" | "max_tokens") =>
        {
            Err(silent(Silence::Exhausted, reason))
        }
        Ok(Err(error)) => Err(silent(Silence::Failed, error.to_string())),
        Err(_) => Err(silent(
            Silence::Slow,
            format!("no answer in {} s", patience.as_secs()),
        )),
    }
}

/// Правила пересказа заметок владельца. Факты берутся только из заметок: проверить другие нам нечем.
pub(super) const RETELL: &str = "Перескажи заметки редактора как пост в телеграм-канал об аниме: в твоём характере, твоими словами, по-русски. \
Два-четыре коротких абзаца, разделённых пустой строкой, всего до девятисот знаков. Используй только факты из заметок: ничего не добавляй от себя \
о создании, датах, людях, наградах и сюжете, не меняй числа и имена. Не обобщай один случай до правила. Если факт в заметках назван предположением, \
сохрани это. Свои чувства и шутки можно, выдуманные события нельзя. Не здоровайся, не подписывайся, не повторяй заголовок. Без спойлеров, ссылок, \
хэштегов, эмодзи и разметки.";

/// Связный текст в образе маскота. Числа в ответе разрешены только те, что есть в `facts`.
pub(super) struct Essay<'a> {
    pub author: Mascot,
    pub wishes: &'a str,
    pub task: &'a str,
    pub facts: &'a str,
    /// Замечание редактора к прошлому варианту (пусто — нет).
    pub note: &'a str,
    pub memory: Memory<'a>,
}

impl Essay<'_> {
    /// `None` — модель недоступна или ответ не прошёл проверку, общую или рубрики (`fits`).
    pub(super) async fn write(
        &self,
        llm: &Llm,
        model: &ModelSpec,
        fits: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let system = vec![
            self.author.character().prompt(),
            self.wishes.into(),
            format!("{} {SELF} {CLEAR} {LIVE}", self.task),
        ];
        let mut text = self.facts.to_owned();
        if let Some(invite) = self.memory.invite(self.author, self.facts) {
            text.push_str(&invite);
        }
        if !self.note.is_empty() {
            text.push_str(&format!(
                "\n\nЗамечание редактора к прошлому варианту: {}",
                self.note
            ));
        }
        text.push_str(&cue(self.author));
        let accept = |t: &str| {
            faithful(t, self.facts)
                .filter(|t| self.memory.allows(t, self.author, self.facts) && fits(t))
        };
        let draft = accept(&ask(llm, model, system, text).await.ok()?)?;
        Some(channel_style::polish(llm, model, self.author, draft, accept).await)
    }
}

/// Напоминание о роли в самом конце запроса: после темы и заметок модель успевает забыть, кто она, и пишет ровным голосом.
fn cue(m: Mascot) -> String {
    format!(
        "\n\nВсё выше про тему, а пишешь ты, {}. {} Перечитай текст, прежде чем отдать: абзац, который мог бы написать любой из коллег, перепиши своим голосом.",
        m.name(),
        m.character().cue
    )
}

/// Образец поста с мнением для задания рубрики.
pub(super) fn column(m: Mascot) -> String {
    format!(
        "Вот твой пост на другую тему, целиком. Держи этот темп и напор, а сценку, шутки и обороты придумай новые:\n{}\n\n",
        m.character().column
    )
}

/// Свободный запрос редакции без образа маскота (темы рубрики). Проверка ответа — на вызывающем.
pub(super) async fn ask(
    llm: &Llm,
    model: &ModelSpec,
    system: Vec<String>,
    text: String,
) -> Result<String, Silent> {
    ask_within(TIMEOUT, llm, model, system, text).await
}

/// То же с другим пределом ожидания: длинную статью в фоне можно ждать дольше, чем реплику.
pub(super) async fn ask_within(
    patience: Duration,
    llm: &Llm,
    model: &ModelSpec,
    system: Vec<String>,
    text: String,
) -> Result<String, Silent> {
    let request = ChatRequest {
        system: system
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect(),
        turns: vec![Turn {
            role: Role::User,
            text,
        }],
        max_tokens: 0,
        effort: None,
    };
    answer(patience, llm, model, request).await
}

/// Все числа текста есть в источнике.
pub(super) fn numbers_within(text: &str, source: &str) -> bool {
    let numbers = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|n| !n.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let known = numbers(source);
    numbers(text).iter().all(|n| known.contains(n))
}

/// Метки частей поста, см. `editorial/prose.rs`.
const MARKS: [&str; 5] = ["Коротко:", "Итог:", "==", "- ", "• "];

/// Абзацы ответа. Делит пустая строка, а помеченная часть всегда начинает новый: модели часто ставят между частями один перенос.
fn paragraphs(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for line in text.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let heading = line.starts_with("==");
        if line.is_empty() || MARKS.iter().any(|m| line.starts_with(m)) {
            out.push(String::new());
        }
        if let Some(last) = out.last_mut() {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(&line);
        }
        if heading {
            out.push(String::new());
        }
    }
    out.retain(|p| !p.is_empty());
    out
}

/// Проверка пересказа: длина, никакой разметки и ссылок, ни одного числа, которого нет в заметках.
fn faithful(text: &str, notes: &str) -> Option<String> {
    let text = paragraphs(text).join("\n\n");
    ((80..=1700).contains(&text.chars().count())
        && !text.contains(['@', '|', '<', '>', '#'])
        && !text.contains("://")
        && numbers_within(&text, notes))
    .then_some(text)
}

pub(super) fn clean(text: &str) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    ((8..=220).contains(&line.chars().count())
        && !line.contains(['@', '/', '|', '<', '>'])
        && !line.contains(char::is_numeric)
        && !line.contains(char::is_control))
    .then_some(line)
}

/// Последние реплики автора во всех постах канала, включая тесты: новые — первыми.
pub(super) async fn recent(db: &PgPool, author: Mascot) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select remark from (
            select remark, coalesce(finished_at,checked_at) as at from hub.channel_digest
            where author=$1 and remark is not null
            union all
            select remark, created_at from hub.editorial_versions
            where author=$1 and remark is not null
         ) r order by at desc limit $2",
    )
    .bind(author.name())
    .bind(RECENT)
    .fetch_all(db)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_with_links_digits_or_markup_is_rejected() {
        assert_eq!(
            clean(" Чай  остыл,\nа планы — нет. ").as_deref(),
            Some("Чай остыл, а планы — нет.")
        );
        for bad in [
            "коротко",
            "Осталось 5 серий, и это много.",
            "Подробности на example/anime",
            "Пишите @someone прямо сейчас",
            "Это | таблица внутри",
        ] {
            assert_eq!(clean(bad), None, "{bad}");
        }
        assert_eq!(clean(&"а".repeat(221)), None);
    }

    #[test]
    fn a_retelling_cannot_bring_new_numbers_or_links() {
        let notes = "Фильм рисовали 3 года, вышел в 2006.";
        let long = "Представь себе упорство людей, которые не сдались и довели дело до конца.";
        let good = format!("{long}\n\n\n\nЦелых 3   года!");
        assert_eq!(
            faithful(&good, notes).as_deref(),
            Some(format!("{long}\n\nЦелых 3 года!").as_str())
        );
        for bad in [
            format!("{long} Прошло 4 года."),
            format!("{long} Подробности на https://example.org"),
            format!("{long} #аниме"),
            "Коротко.".to_owned(),
        ] {
            assert_eq!(faithful(&bad, notes), None, "{bad}");
        }
    }

    #[test]
    fn marked_parts_are_separated_even_by_a_single_line_break() {
        let text = "Заголовок\nКоротко: суть.\n== Как это ==\nПервая строка\nи вторая.\n- Когда: летом\n- Где: в кино\n\nИтог: Всё.";
        assert_eq!(
            paragraphs(text),
            [
                "Заголовок",
                "Коротко: суть.",
                "== Как это ==",
                "Первая строка и вторая.",
                "- Когда: летом",
                "- Где: в кино",
                "Итог: Всё."
            ]
        );
    }

    #[test]
    fn a_post_request_shows_the_whole_sample_and_ends_with_the_role() {
        for m in Mascot::ALL {
            let c = m.character();
            assert!(
                column(m).contains(c.column) && cue(m).contains(c.cue),
                "{m:?}"
            );
            assert!(cue(m).contains(m.name()), "{m:?}");
        }
    }

    #[test]
    fn wishes_go_between_the_persona_and_the_rules() {
        let recent = ["Старая реплика".to_owned()];
        let mut ask = Ask {
            author: Mascot::Rei,
            task: "Реплика к подборке.",
            wishes: "Теплее",
            facts: "Сводка.".into(),
            recent: &recent,
            memory: Memory {
                echo: None,
                today: NaiveDate::default(),
                colleague: None,
            },
        };
        let req = ask.request();
        assert_eq!(req.system[0], Mascot::Rei.character().prompt());
        assert_eq!(req.system[1], "Теплее");
        assert!(req.system[2].starts_with(&format!("Реплика к подборке. {SELF} {CLEAR} Одно-два")));
        assert!(
            req.turns[0]
                .text
                .contains("Сводка.\nТвои прошлые реплики (не повторяй их):\n— Старая реплика\n")
        );
        ask.wishes = " ";
        assert_eq!(ask.request().system.len(), 2);
    }
}
