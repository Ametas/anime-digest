//! Реакция коллеги под постом: короткая цитата с именем под подписью автора.
//!
//! Сначала пост читает редактор: есть ли кому из коллег что сказать, кому и за что зацепиться. Нечего — маскоты молчат, поэтому реакции не идут
//! по расписанию. Потом выбранный маскот пишет сам, отдельным маленьким запросом (образ, пост, отношение к автору): два характера в одном
//! ответе сливаются, а память так не растёт. За кодом остаётся то, чего модели не доверить: автор не отвечает сам себе, а если пост обращён к
//! коллеге, отвечает именно он и от первого лица.
use super::{
    catalog::{excerpt, public::page::esc},
    channel_memory::{Echo, no_strangers},
    channel_role,
    channel_voice::{self, CLEAR, RULES, SELF},
    llm::{Llm, ModelSpec},
};
use anime_mascots::{Mascot, speech::LIVE};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::time::Duration;
use utoipa::ToSchema;

/// Знаков поста в запросе: сути хватает, карточки и расписание в конце не нужны.
const POST: usize = 1500;
/// Сколько своих прошлых реакций показываем, чтобы не повторялся.
const RECENT: i64 = 3;
/// Сколько ждём каждый из двух запросов: пост уже готов, задерживать его ради реакции надолго не стоит.
const PATIENCE: Duration = Duration::from_secs(45);
/// Сколько последних постов канала учитываем, чтобы реакции не шли подряд и не пропадали надолго.
const PACE: i64 = 4;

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
    /// Когда коллеге есть что сказать об этом посте.
    Apt,
    Always,
}

/// Решение редактора: уместна ли реакция. В канал не идёт.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ReactionVerdict {
    /// Кому есть что сказать; пусто — никому.
    pub who: Option<Mascot>,
    /// От 1 (лучше промолчать) до 5 (промолчать было бы странно).
    pub score: i16,
    /// С какой оценки реакция выходит.
    pub needed: i16,
    /// За что зацепиться или почему лучше промолчать.
    pub why: String,
}

impl ReactionVerdict {
    /// Строка для модератора под превью.
    pub(super) fn note(&self, reacted: bool) -> String {
        let who = self.who.map_or("никто", Mascot::name);
        let verdict = match (reacted, self.score >= self.needed) {
            (true, _) => format!("Реакция: {who}, уместность {} из 5.", self.score),
            (false, false) => format!(
                "Реакции нет: уместность {} из 5, нужно {}.",
                self.score, self.needed
            ),
            (false, true) => format!(
                "Реакции нет: выбран коллега {who} (уместность {} из 5), но пригодной реплики не вышло.",
                self.score
            ),
        };
        format!("{verdict} {}", self.why)
    }
}

/// Что вышло: сама реакция и почему она есть или нет.
#[derive(Default)]
pub(super) struct Response {
    pub reaction: Option<Reaction>,
    pub verdict: Option<ReactionVerdict>,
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
    /// Номер выпуска: по нему берём коллегу, если редактор не ответил, а реакция нужна под каждым постом.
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

    /// Запасной выбор без редактора: по очереди, но не автор и не тот, кто реагировал в прошлый раз.
    fn reactor(&self, last: Option<Mascot>) -> Mascot {
        self.addressed().unwrap_or_else(|| {
            let free: Vec<_> = Mascot::ALL
                .into_iter()
                .filter(|m| *m != self.author && Some(*m) != last)
                .collect();
            free[self.turn.rem_euclid(free.len() as i64) as usize]
        })
    }

    /// Вопрос редактору. Прошлые реакции показываем, чтобы он не выбирал одного и того же и не хвалил каждый пост подряд.
    fn judge(&self, past: &[Option<Mascot>]) -> String {
        let mut text = format!(
            "Рубрика «{}», автор {}.\nПост:\n«{}»\n\nКоллеги:",
            self.topic,
            self.author.name(),
            excerpt::cut(self.text, POST),
        );
        let addressed = self.addressed();
        for m in Mascot::ALL {
            if m != self.author && addressed.is_none_or(|a| a == m) {
                text.push_str(&format!("\n— {}: {}", m.name(), m.character().interests));
            }
        }
        if let Some(m) = addressed {
            text.push_str(&format!(
                "\nПост обращён к коллеге по имени {}: оцени, ответил ли бы именно этот коллега.",
                m.name()
            ));
        }
        if !past.is_empty() {
            let line: Vec<_> = past.iter().map(|m| m.map_or("нет", Mascot::name)).collect();
            text.push_str(&format!(
                "\n\nРеакции под последними постами, новые первыми: {}. Одного и того же подряд лучше не звать.",
                line.join(", ")
            ));
        }
        text
    }

    fn request(&self, me: Mascot, hook: &str, recent: &[String]) -> (Vec<String>, String) {
        let by = self.author;
        let task = format!(
            "Под постом коллеги ты оставляешь одну короткую реакцию для читателей: дополни, поддень или согласись. Говори о том, что в посте написано, \
и по-доброму. Не пересказывай пост и не упоминай других коллег. Если сказать по делу нечего, ответь одним тире. {SELF} {CLEAR} {RULES} {LIVE}"
        );
        let mut text = format!(
            "Пост в рубрике «{}» {} {}:\n«{}»\n\n{}",
            self.topic,
            by.wrote(),
            by.name(),
            excerpt::cut(self.text, POST),
            me.about(by),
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
        if !hook.is_empty() {
            text.push_str(&format!("\nЗа что можно зацепиться: {hook}"));
        }
        if !recent.is_empty() {
            text.push_str(&format!(
                "\nТвои прошлые реакции (не повторяй их):\n— {}",
                recent.join("\n— ")
            ));
        }
        text.push_str(&format!("{}\nНапиши реакцию.", channel_role::line_cue(me)));
        (vec![me.character().prompt(), task], text)
    }
}

const EDITOR: &str = "Ты — редактор телеграм-канала об аниме, который ведут четыре вымышленных маскота. Реши, просится ли под этим постом короткая реплика одного из коллег. \
Реплика уместна, если у коллеги есть своё: возражение, личный опыт, шутка, которая вырастает из этого текста, или его любимая тема. Она лишняя, если пост деловой и спорить не о чем, \
если коллега мог бы только согласиться, похвалить или повторить сказанное, если тема грустная или серьёзная. Большинство постов обходятся без реакции, это нормально. \
Оценка: 1 — реплика помешает, 2 — сказать нечего, 3 — можно, но никто не заметит, если промолчать, 4 — есть живая зацепка, 5 — промолчать было бы странно. \
Ответь только объектом JSON без пояснений: {\"who\":\"имя коллеги или null\",\"score\":1,\"why\":\"одно предложение: за что зацепиться или почему лучше промолчать\"}.";

/// С какой оценки реакция выходит. Планка чуть сдвигается: выше, если отвечали под двумя постами подряд, ниже, если давно молчат или пост
/// обращён к коллеге. Чередования нет: решает оценка самого поста.
fn needed(addressed: bool, past: &[Option<Mascot>]) -> i16 {
    if addressed {
        3
    } else if past.len() >= 2 && past[..2].iter().all(Option::is_some) {
        5
    } else if past.len() >= PACE as usize && past.iter().all(Option::is_none) {
        3
    } else {
        4
    }
}

#[derive(Deserialize)]
struct Opinion {
    who: Option<String>,
    score: i16,
    #[serde(default)]
    why: String,
}

/// Мнение редактора из ответа модели. `None` — ответ не разобрать.
fn opinion(answer: &str, post: &Post<'_>, needed: i16) -> Option<ReactionVerdict> {
    let raw = answer.get(answer.find('{')?..=answer.rfind('}')?)?;
    let o: Opinion = serde_json::from_str(raw).ok()?;
    let named = o.who.as_deref().map(str::trim).and_then(|name| {
        Mascot::from_name(name).or_else(|| Mascot::ALL.into_iter().find(|m| m.key() == name))
    });
    // обращение важнее выбора модели, а автора она назвать не может
    let who = post.addressed().or(named).filter(|m| *m != post.author);
    let why = o.why.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(ReactionVerdict {
        // без имени отвечать некому, какой бы ни была оценка
        score: if who.is_some() {
            o.score.clamp(1, 5)
        } else {
            o.score.clamp(1, 2)
        },
        who,
        needed,
        why: excerpt::cut(&why, 220),
    })
}

/// Пустой ответ — реакции выключены, пост в них не нуждается или модель не справилась: выпуск выходит без неё.
pub(super) async fn react(
    db: &PgPool,
    llm: &Llm,
    model: &ModelSpec,
    post: Post<'_>,
) -> Result<Response, sqlx::Error> {
    let mode: Reactions = sqlx::query_scalar("select reactions from hub.digest_settings")
        .fetch_one(db)
        .await?;
    if mode == Reactions::Never {
        return Ok(Response::default());
    }
    let past = past(db).await?;
    let needed = match mode {
        Reactions::Always => 1,
        _ => needed(post.addressed().is_some(), &past),
    };
    let ask = |system, text| channel_voice::ask_within(PATIENCE, llm, model, system, text);
    let verdict = ask(vec![EDITOR.into()], post.judge(&past))
        .await
        .ok()
        .and_then(|answer| {
            let verdict = opinion(&answer, &post, needed);
            if verdict.is_none() {
                tracing::warn!(model = %model.id, text = %answer, "channel reaction: editor's answer is unreadable");
            }
            verdict
        });
    let me = match (&verdict, mode) {
        (Some(v), Reactions::Apt) if v.score >= needed => v.who,
        (_, Reactions::Always) => Some(
            verdict
                .as_ref()
                .and_then(|v| v.who)
                .unwrap_or_else(|| post.reactor(past.first().copied().flatten())),
        ),
        _ => None,
    };
    let Some(me) = me else {
        return Ok(Response {
            reaction: None,
            verdict,
        });
    };
    let hook = verdict
        .as_ref()
        .filter(|v| v.score > 2)
        .map_or("", |v| &v.why);
    let (system, text) = post.request(me, hook, &recent(db, me).await?);
    let line = ask(system, text).await.ok().and_then(|answer| {
        let line = channel_voice::clean(&answer)
            .filter(|t| no_strangers(t, me, Some(post.author), post.text));
        if line.is_none() {
            tracing::warn!(model = %model.id, reactor = me.key(), text = %answer, "channel reaction: answer rejected");
        }
        line
    });
    Ok(Response {
        reaction: line.map(|text| Reaction { author: me, text }),
        verdict,
    })
}

/// Кто реагировал под последними постами канала, новые первыми; пусто внутри — реакции не было.
async fn past(db: &PgPool) -> Result<Vec<Option<Mascot>>, sqlx::Error> {
    let keys: Vec<Option<String>> = sqlx::query_scalar(
        "select key from (
            select v.reaction->>'author' as key,v.started_at as at from hub.editorial_versions v join hub.editorial_posts p using(id)
            where p.channel is not null and v.caption<>'' and v.state not in ('superseded','failed','rejected','expired')
            union all
            select reaction->>'author',coalesce(finished_at,checked_at) from hub.channel_digest
            where channel is not null and caption<>'' and state not in ('failed','rejected','expired')
        ) posts order by at desc nulls last limit $1",
    )
    .bind(PACE)
    .fetch_all(db)
    .await?;
    Ok(keys
        .into_iter()
        .map(|k| {
            Mascot::ALL
                .into_iter()
                .find(|m| k.as_deref() == Some(m.key()))
        })
        .collect())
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
        let (system, text) = p.request(Kai, "спор о планах", &["Погнали!".into()]);
        assert!(system[0].starts_with("Ты — Кай") && system[1].contains("от первого лица"));
        assert!(
            text.contains("писала Рэй")
                && text.contains("отвечай за себя")
                && text.contains("Смотрю всё залпом!")
                && text.contains("зацепиться: спор о планах")
                && text.contains("— Погнали!"),
            "{text}"
        );
        let long = "слово ".repeat(2000);
        let p = Post {
            text: &long,
            ..post(Rei, None, None)
        };
        let (_, text) = p.request(Aya, "", &[]);
        assert!(text.chars().count() < 2200 && !text.contains("отвечай за себя"));
    }

    #[test]
    fn the_editor_hears_only_the_colleagues_and_the_recent_pace() {
        let text = post(Rei, None, None).judge(&[Some(Kai), None]);
        assert!(
            text.contains("автор Рэй") && !text.contains("— Рэй:"),
            "{text}"
        );
        assert!(
            text.contains("— Ая:") && text.contains("новые первыми: Кай, нет."),
            "{text}"
        );
        let kai = echo(Kai);
        let text = post(Rei, Some(&kai), None).judge(&[]);
        assert!(text.contains("— Кай:") && !text.contains("— Ая:") && text.contains("обращён"));
    }

    #[test]
    fn the_bar_moves_with_the_pace_but_never_becomes_a_queue() {
        let (yes, no) = (Some(Aya), None);
        assert_eq!(needed(false, &[]), 4);
        assert_eq!(needed(false, &[yes, no, yes, no]), 4);
        assert_eq!(needed(false, &[yes, yes, no, no]), 5);
        assert_eq!(needed(false, &[no, no, no, no]), 3);
        assert_eq!(needed(false, &[no, no]), 4);
        assert_eq!(needed(true, &[yes, yes, yes, yes]), 3);
    }

    #[test]
    fn the_opinion_is_read_strictly() {
        let p = post(Rei, None, None);
        let read = |text: &str| opinion(text, &p, 4);
        let v = read(r#"Вот: {"who":"Кай","score":9,"why":"любит  премьеры"}"#).unwrap();
        assert_eq!(
            (v.who, v.score, v.why.as_str()),
            (Some(Kai), 5, "любит премьеры")
        );
        // автор себе не отвечает, а без имени отвечать некому
        for text in [
            r#"{"who":"Рэй","score":5}"#,
            r#"{"who":null,"score":5}"#,
            r#"{"who":"Боб","score":5}"#,
        ] {
            let v = read(text).unwrap();
            assert_eq!((v.who, v.score), (None, 2), "{text}");
        }
        assert!(read("не знаю").is_none() && read("} {").is_none());
        // обращение важнее выбора модели
        let kai = echo(Kai);
        let p = post(Rei, Some(&kai), None);
        assert_eq!(
            opinion(r#"{"who":"Ая","score":4}"#, &p, 3).unwrap().who,
            Some(Kai)
        );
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
