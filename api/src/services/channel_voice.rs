//! Голос маскота в постах канала — один на утренний дайджест и рубрики редакции: запрос короткой реплики к модели, проверка ответа,
//! память о прошлых репликах автора, экранирование и подпись. Факты и разметку формирует код: модель пишет только реплику.
use crate::services::llm::{ChatRequest, Llm, ModelSpec, Role, Turn};
use anime_mascots::{Mascot, digest::voice};
use sqlx::PgPool;
use std::time::Duration;

/// Общие правила реплики: одни на всех авторов и важнее образа. Цифры запрещены, потому что ответ с цифрами отбрасывается проверкой
/// (модель не должна путать счётчики), названия и события — потому что модель их не знает и начнёт выдумывать.
pub(super) const RULES: &str = "Одно-два коротких предложения, до двухсот символов, по-русски, в твоём характере и твоими словами. \
Количества называй словами или не называй вовсе, цифрами не пиши. Не здоровайся, не подписывайся. \
Не называй тайтлы, студии и персонажей, не выдумывай события и новости, без спойлеров. Без ссылок, хэштегов, эмодзи и разметки. \
Избегай дежурных оборотов вроде «отличный повод», «не пропустите», «запасайтесь попкорном» и не начинай с «Сегодня». Не повторяй мысль \
и обороты своих прошлых реплик.";

/// Сколько прошлых реплик автора показываем модели.
const RECENT: i64 = 3;
/// Общий предел ожидания модели вместе с повторами клиента.
const TIMEOUT: Duration = Duration::from_secs(60);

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
}

impl Ask<'_> {
    /// Образ автора, задача с правилами и пожелания — системной частью; сводка и прошлые реплики — сообщением.
    pub(super) fn request(&self) -> ChatRequest {
        let mut system = vec![
            voice(self.author).persona.to_owned(),
            format!("{} {RULES}", self.task),
        ];
        if !self.wishes.trim().is_empty() {
            system.insert(1, self.wishes.to_owned());
        }
        let mut text = self.facts.clone();
        if !self.recent.is_empty() {
            text.push_str("\nТвои прошлые реплики (не повторяй их):");
            for r in self.recent {
                text.push_str(&format!("\n— {r}"));
            }
        }
        text.push_str("\nНапиши реплику.");
        ChatRequest {
            system,
            turns: vec![Turn {
                role: Role::User,
                text,
            }],
            max_tokens: 256,
            effort: None,
        }
    }

    /// Реплика модели или `None`, если модель недоступна либо ответ не прошёл проверку: тогда пост выходит с запасной репликой.
    pub(super) async fn remark(&self, llm: &Llm, model: &ModelSpec) -> Option<String> {
        match tokio::time::timeout(TIMEOUT, llm.chat(model, &self.request())).await {
            Ok(Ok(reply)) => clean(&reply.text),
            _ => {
                tracing::warn!(model = %model.id, "channel remark: model unavailable, using template");
                None
            }
        }
    }
}

fn clean(text: &str) -> Option<String> {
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
    fn wishes_go_between_the_persona_and_the_rules() {
        let recent = ["Старая реплика".to_owned()];
        let mut ask = Ask {
            author: Mascot::Rei,
            task: "Реплика к подборке.",
            wishes: "Теплее",
            facts: "Сводка.".into(),
            recent: &recent,
        };
        let req = ask.request();
        assert_eq!(req.system[0], voice(Mascot::Rei).persona);
        assert_eq!(req.system[1], "Теплее");
        assert!(req.system[2].starts_with("Реплика к подборке. Одно-два"));
        assert!(
            req.turns[0]
                .text
                .contains("Сводка.\nТвои прошлые реплики (не повторяй их):\n— Старая реплика\n")
        );
        ask.wishes = " ";
        assert_eq!(ask.request().system.len(), 2);
    }
}
