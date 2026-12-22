//! Реакция коллеги под постом: короткая цитата с именем под подписью автора. Кто реагирует, решает код, а не модель: автор не ответит сам себе,
//! а если пост обращён к коллеге, отвечает именно он и от первого лица. Запрос отдельный и маленький (образ, сам пост, отношение к автору):
//! два характера в одном ответе модели сливаются, а память так не растёт.
use super::{
    catalog::{excerpt, public::page::esc},
    channel_memory::{Echo, no_strangers},
    channel_voice::{self, RULES, SELF, TIMEOUT},
    llm::{Llm, ModelSpec},
};
use anime_mascots::{Mascot, digest::voice, relations};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

/// Знаков поста в запросе: сути хватает, карточки и расписание в конце не нужны.
const POST: usize = 1500;
/// Сколько своих прошлых реакций показываем, чтобы не повторялся.
const RECENT: i64 = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Reaction {
    pub author: Mascot,
    pub text: String,
}

/// Как часто под постами появляются реакции.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Reactions {
    Never,
    /// Через пост, но на обращение коллега отвечает всегда.
    Sometimes,
    Always,
}

impl Reaction {
    /// Цитата с автором. Место подписи выбирает приложение Telegram.
    pub(super) fn markdown(&self) -> String {
        format!(
            "<blockquote>{}<cite>— {}</cite></blockquote>",
            esc(&self.text),
            self.author.name()
        )
    }
}

/// Пост, под которым реагируют.
pub(super) struct Post<'a> {
    pub author: Mascot,
    /// Название рубрики.
    pub topic: &'a str,
    pub text: &'a str,
    /// Пост коллеги, на который отвечает автор.
    pub echo: Option<&'a Echo>,
    /// Коллега, о чьём посте весь выпуск («Итоги»).
    pub about: Option<Mascot>,
    /// Идёт в канал, а не в тестовую тему.
    pub live: bool,
    /// Номер выпуска: по нему чередуются коллеги.
    pub turn: i64,
}

impl Post<'_> {
    /// Кого пост касается лично: он и отвечает.
    fn addressed(&self) -> Option<Mascot> {
        self.echo
            .map(|e| e.author)
            .or(self.about)
            .filter(|m| *m != self.author)
    }

    /// Кто реагирует. Без обращения — по очереди, но не автор и не тот, кто реагировал в прошлый раз.
    fn reactor(&self, last: Option<Mascot>) -> Mascot {
        self.addressed().unwrap_or_else(|| {
            let free: Vec<_> = Mascot::ALL
                .into_iter()
                .filter(|m| *m != self.author && Some(*m) != last)
                .collect();
            free[self.turn.rem_euclid(free.len() as i64) as usize]
        })
    }

    fn request(&self, me: Mascot, recent: &[String]) -> (Vec<String>, String) {
        let by = self.author;
        let task = format!(
            "Под постом коллеги ты оставляешь одну короткую реакцию для читателей: дополни, поддень или согласись. Говори о том, что в посте написано, \
и по-доброму. Не пересказывай пост и не упоминай других коллег. {SELF} {RULES}"
        );
        let mut text = format!(
            "Пост в рубрике «{}» {} {}:\n«{}»\n\n{}",
            self.topic,
            by.wrote(),
            by.name(),
            excerpt::cut(self.text, POST),
            relations::about(me, by),
        );
        if self.addressed() == Some(me) {
            text.push_str(match self.echo {
                Some(_) => "\nВ этом посте говорят о тебе: отвечай за себя.",
                None => "\nЭто отклик на твой пост: отвечай за себя.",
            });
            if let Some(e) = self.echo {
                text.push_str(&format!(
                    " Вот что было у тебя:\n«{}»",
                    excerpt::cut(&e.text, 300)
                ));
            }
        }
        if !recent.is_empty() {
            text.push_str(&format!(
                "\nТвои прошлые реакции (не повторяй их):\n— {}",
                recent.join("\n— ")
            ));
        }
        text.push_str("\nНапиши реакцию.");
        (vec![voice(me).persona.to_owned(), task], text)
    }
}

/// `None` — реакции выключены, не их очередь или модель не справилась: пост выходит без неё.
pub(super) async fn react(
    db: &PgPool,
    llm: &Llm,
    model: &ModelSpec,
    post: Post<'_>,
) -> Result<Option<Reaction>, sqlx::Error> {
    let mode: Reactions = sqlx::query_scalar("select reactions from hub.digest_settings")
        .fetch_one(db)
        .await?;
    if mode == Reactions::Never {
        return Ok(None);
    }
    let last: Option<Mascot> = previous(db).await?;
    // в тестовой теме реакция нужна всегда: её и проверяют
    if mode == Reactions::Sometimes && post.live && last.is_some() && post.addressed().is_none() {
        return Ok(None);
    }
    let me = post.reactor(last);
    let (system, text) = post.request(me, &recent(db, me).await?);
    let Ok(answer) = channel_voice::ask_within(TIMEOUT, llm, model, system, text).await else {
        return Ok(None);
    };
    let line =
        channel_voice::clean(&answer).filter(|t| no_strangers(t, me, Some(post.author), post.text));
    if line.is_none() {
        tracing::warn!(model = %model.id, reactor = me.key(), text = %answer, "channel reaction: answer rejected");
    }
    Ok(line.map(|text| Reaction { author: me, text }))
}

/// Кто реагировал под последним постом канала; пусто — под ним реакции не было.
async fn previous(db: &PgPool) -> Result<Option<Mascot>, sqlx::Error> {
    let key: Option<Option<String>> = sqlx::query_scalar(
        "select key from (
            select v.reaction->>'author' as key,v.started_at as at from hub.editorial_versions v join hub.editorial_posts p using(id)
            where p.channel is not null and v.caption<>'' and v.state not in ('superseded','failed','rejected','expired')
            union all
            select reaction->>'author',coalesce(finished_at,checked_at) from hub.channel_digest
            where channel is not null and caption<>'' and state not in ('failed','rejected','expired')
        ) posts order by at desc nulls last limit 1",
    )
    .fetch_optional(db)
    .await?;
    Ok(key
        .flatten()
        .and_then(|k| Mascot::ALL.into_iter().find(|m| m.key() == k)))
}

/// Прошлые реакции маскота, вместе с тестами: новые — первыми.
pub(super) async fn recent(db: &PgPool, me: Mascot) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select text from (
            select reaction->>'text' as text,created_at as at from hub.editorial_versions where reaction->>'author'=$1
            union all
            select reaction->>'text',coalesce(finished_at,checked_at) from hub.channel_digest where reaction->>'author'=$1
        ) r order by at desc limit $2",
    )
    .bind(me.key())
    .bind(RECENT)
    .fetch_all(db)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use Mascot::*;

    fn post<'a>(author: Mascot, echo: Option<&'a Echo>, about: Option<Mascot>) -> Post<'a> {
        Post {
            author,
            topic: "Новости",
            text: "Вышел тизер.",
            echo,
            about,
            live: true,
            turn: 0,
        }
    }
    fn echo(author: Mascot) -> Echo {
        Echo {
            author,
            message_id: 7,
            topic: "Мысли вслух".into(),
            day: "2026-12-21".parse().unwrap(),
            text: "Смотрю всё залпом!".into(),
            about_me: false,
        }
    }

    #[test]
    fn the_author_never_answers_themselves_and_the_addressed_one_answers_first() {
        for author in Mascot::ALL {
            for last in [None, Some(Aya), Some(Kai)] {
                for turn in 0..6 {
                    let p = Post {
                        turn,
                        ..post(author, None, None)
                    };
                    let who = p.reactor(last);
                    assert!(who != author && Some(who) != last, "{author:?} {last:?}");
                }
            }
        }
        let kai = echo(Kai);
        assert_eq!(post(Rei, Some(&kai), None).reactor(Some(Kai)), Kai);
        assert_eq!(post(Yuki, None, Some(Rei)).reactor(None), Rei);
        // сам себе не адресат, даже если данные ошиблись
        assert_ne!(post(Kai, Some(&kai), None).reactor(None), Kai);
    }

    #[test]
    fn the_request_is_small_and_says_who_is_who() {
        let kai = echo(Kai);
        let p = post(Rei, Some(&kai), None);
        let (system, text) = p.request(Kai, &["Погнали!".into()]);
        assert!(system[0].starts_with("Ты — Кай") && system[1].contains("от первого лица"));
        assert!(
            text.contains("писала Рэй")
                && text.contains("отвечай за себя")
                && text.contains("Смотрю всё залпом!")
                && text.contains("— Погнали!"),
            "{text}"
        );
        let long = "слово ".repeat(2000);
        let p = Post {
            text: &long,
            ..post(Rei, None, None)
        };
        let (_, text) = p.request(Aya, &[]);
        assert!(text.chars().count() < 2200 && !text.contains("отвечай за себя"));
    }

    #[test]
    fn the_quote_carries_the_name_and_escapes_the_text() {
        let r = Reaction {
            author: Rei,
            text: "Быстрее <b>нельзя</b>.".into(),
        };
        assert_eq!(
            r.markdown(),
            "<blockquote>Быстрее &lt;b&gt;нельзя&lt;/b&gt;.<cite>— Рэй</cite></blockquote>"
        );
    }
}
