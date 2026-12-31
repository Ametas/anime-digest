//! «Мысли вслух» — маскот рассуждает на одобренную тему, под постом опрос. «Итоги и реакции» — через несколько дней коллега
//! отвечает на тот пост и на результат голосования. Итоги считает код, модель пишет только рассуждение.
use super::ChannelRules;
use super::{
    preparation::{Edition, Job},
    prose::{self, MARKS},
    rubric::Snapshot,
    topics::{self, EditorialTopic},
    *,
};
use crate::services::channel_posts::still_posted;
use crate::services::{
    channel_role::column,
    channel_voice::{Essay, Memory, escape, signature},
};
use anime_mascots::speech;

/// Меньше голосов — итогов нет, проценты ничего не значат.
const VOTES: i32 = 5;

pub(super) const THINK: &str = "Ты пишешь пост в рубрику «Мысли вслух» телеграм-канала об аниме. Скажи, что думаешь о теме из сообщения, так, будто споришь о ней вслух с приятелем: от своего лица, в своём характере, с первой фразы. \
Выбери сторону и держись её, а почему так думаешь, покажи на одной сценке из своей зрительской жизни, без названий. Сценка живая: что случилось, кто что сказал, кто это видел. \
Общих рассуждений о зрителях и вывода на все случаи не нужно. Довод другой стороны вспоминай, только если он \
правда тебя смущает, взвешивать всё поровну не нужно. По-русски, всего до шестисот пятидесяти знаков. Части поста по порядку. Главная мысль: твоя сторона одной фразой. Подзаголовок и сценка до двухсот пятидесяти знаков. \
Сразу за сценкой, без подзаголовка, два-три пункта: твои доводы или правила, каждый от одного до двух законченных предложений, до ста двадцати знаков, живой речью, а не тезисом. Последняя фраза подводит к опросу, но не перечисляет варианты. \
Текст интересен и без голосования. Это мнение, а не справка: не приводи факты, \
даты, цифры и названия тайтлов, не упоминай реальных людей и студии. Не здоровайся, не подписывайся, не повторяй вопрос дословно. \
Без ссылок, хэштегов, эмодзи и другой разметки. ";
pub(super) const REACT: &str = "Ты пишешь пост в рубрику «Итоги и реакции» телеграм-канала об аниме. Несколько дней назад коллега по редакции рассуждал на тему из сообщения, \
читатели проголосовали. Отреагируй от своего лица, в своём характере, с первой фразы: согласись или поспорь с коллегой по-дружески и скажи читателям, что ты думаешь об их выборе. Беспристрастный разбор голосования не нужен. \
По-русски, всего до пятисот знаков. Части поста по порядку. Главная мысль: что ты думаешь о выборе читателей, одной фразой. Подзаголовок и абзац до двухсот пятидесяти знаков: в чём коллега \
прав или нет. Последняя фраза: чем ты закончишь этот спор. Результаты стоят в посте отдельно: цифры не повторяй, \
называй словами «большинство», «почти поровну». Не приводи факты и названия тайтлов, не выдумывай слова читателей. Коллегу можно назвать по имени. \
Не здоровайся, не подписывайся. Без ссылок, хэштегов, эмодзи и другой разметки. ";

/// Снимок «Мыслей вслух».
#[derive(Serialize, Deserialize)]
struct Thought {
    topic: EditorialTopic,
}

/// Снимок «Итогов»: тема, исходный пост и голоса по вариантам.
#[derive(Serialize, Deserialize)]
struct Recap {
    topic: EditorialTopic,
    colleague: String,
    text: String,
    votes: Vec<i32>,
    /// Сообщение исходного поста в канале.
    message_id: Option<i32>,
    /// Голоса выдуманы для теста: опрос ещё идёт.
    #[serde(default)]
    example: bool,
}

/// Опрос, который бот отправляет вслед за постом.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EditorialPoll {
    pub question: String,
    pub options: Vec<String>,
}

/// Опрос выпуска, если он положен рубрике.
pub(super) fn poll(rubric: EditorialRubric, facts: &serde_json::Value) -> Option<EditorialPoll> {
    if !rubric.is(EditorialRubric::Thoughts) {
        return None;
    }
    let topic = Thought::deserialize(facts).ok()?.topic;
    Some(EditorialPoll {
        question: topic.question,
        options: topic.options,
    })
}

/// Пост, на который отвечает выпуск.
pub(super) fn reply_to(rubric: EditorialRubric, facts: &serde_json::Value) -> Option<i32> {
    rubric
        .is(EditorialRubric::Recap)
        .then(|| Recap::deserialize(facts).ok()?.message_id)
        .flatten()
}

pub(super) async fn collect(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    target: Target,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let test = !target.live();
    Ok(topics::next(conn, rubric, test)
        .await?
        .map(|topic| Snapshot {
            topic: Some(topic.id),
            ..Snapshot::new(vec![], serde_json::json!(Thought { topic }))
        }))
}

/// Последний опубликованный за неделю пост с опросом, на который ещё не отвечали.
pub(super) async fn collect_recap(
    conn: &mut PgConnection,
    channel: EditorialChannel,
    day: NaiveDate,
    target: Target,
) -> Result<Option<Snapshot>, sqlx::Error> {
    type Source = (
        i64,
        serde_json::Value,
        String,
        String,
        Option<i32>,
        Option<i32>,
        Option<Vec<i32>>,
        i64,
    );
    let test = !target.live();
    let source: Option<Source> = sqlx::query_as(concat!(
        "select p.id,p.facts,v.author,v.caption,v.message_id,p.poll_id,p.votes,p.channel
        from hub.editorial_posts p join hub.editorial_versions v using(id)
        where p.rubric=$3 and p.channel is not null and v.state='published' and p.day between $1::date-6 and $1 and ",
        still_posted!("p.channel", "v.message_id"),
        "
        and ($2 or (p.poll_id is not null and not exists(select from hub.editorial_posts r
             where r.rubric=$4 and r.channel is not null and r.closed_at is null and (r.facts->>'post')::bigint=p.id)))
        order by p.day desc limit 1",
    ))
    .bind(day)
    .bind(test)
    .bind(channel.thoughts())
    .bind(channel.recap())
    .fetch_optional(&mut *conn)
    .await?;
    let Some((post, facts, colleague, text, message_id, poll_id, votes, at)) = source else {
        return Ok(None);
    };
    let Ok(Thought { topic }) = Thought::deserialize(facts) else {
        return Ok(None);
    };
    let example = votes.is_none();
    let votes = match (votes, test) {
        (Some(votes), _) => votes,
        // тест не закрывает живой опрос
        (None, true) => (0..topic.options.len() as i32)
            .map(|i| 13 - 4 * i.min(3))
            .collect(),
        (None, false) => {
            let data = serde_json::json!({"id":post,"poll_id":poll_id,"channel":at});
            events::emit(conn, "editorial.poll", None, data).await?;
            return Ok(None);
        }
    };
    if votes.len() != topic.options.len() || votes.iter().sum::<i32>() < VOTES {
        return Ok(None);
    }
    let author = Mascot::from_name(&colleague).map(following);
    let mut snapshot = serde_json::json!(Recap {
        topic,
        colleague,
        text: crate::services::catalog::excerpt::cut(&text, 1200),
        votes,
        message_id,
        example,
    });
    snapshot["post"] = post.into();
    Ok(Some(Snapshot {
        author,
        ..Snapshot::new(vec![], snapshot)
    }))
}

/// Следующий маскот по кругу: отвечает всегда не тот, кто рассуждал.
pub(super) fn following(m: Mascot) -> Mascot {
    let at = Mascot::ALL.iter().position(|x| *x == m).unwrap_or(0);
    Mascot::ALL[(at + 1) % Mascot::ALL.len()]
}

/// Итоги опроса закрыты ботом. Повтор ничего не меняет.
pub async fn save_votes(
    db: &PgPool,
    channel: i64,
    id: i64,
    votes: &[i32],
) -> Result<bool, ApiError> {
    if votes.iter().any(|v| *v < 0) {
        return Err(ApiError::invalid("invalid votes"));
    }
    let mut tx = db.begin().await?;
    let asked: Option<EditorialRubric> = sqlx::query_scalar(
        "update hub.editorial_posts set votes=$3 where id=$1 and channel=$2 and rubric=any($4) and votes is null
        and cardinality($3::int[])=jsonb_array_length(facts->'topic'->'options')
        returning rubric",
    )
    .bind(id)
    .bind(channel)
    .bind(votes)
    .bind([EditorialRubric::Thoughts.code(), EditorialRubric::MangaThoughts.code()])
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(rubric) = asked {
        // автосбор ждал только голосов
        sqlx::query("update hub.editorial_rubrics set checked_at=null where code=$1")
            .bind(rubric.channel().recap())
            .execute(&mut *tx)
            .await?;
        wake(&mut tx).await?;
    }
    tx.commit().await?;
    Ok(asked.is_some())
}

/// Текст целиком пишет модель, шаблонной замены у рассуждения нет.
#[derive(Debug, thiserror::Error)]
#[error("the model gave no usable text")]
pub(super) struct NoVoice;

pub(super) async fn compose(
    db: &PgPool,
    llm: &Llm,
    job: &Job,
    task: &str,
    facts: String,
    colleague: Option<Mascot>,
    fits: impl Fn(&str) -> bool,
) -> anyhow::Result<String> {
    let author = job.mascot()?;
    let (llm, model) = job.model(db, llm).await.ok_or(NoVoice)?;
    let essay = Essay {
        author,
        wishes: &job.prompt,
        task: &job.rubric.channel().task(task),
        facts: &facts,
        note: &job.note,
        memory: Memory {
            colleague,
            ..job.memory()
        },
    };
    // вторая попытка: ответ мог не пройти проверку длины или чисел либо прийти сплошным текстом, без частей
    let mut solid = None;
    for _ in 0..2 {
        match essay.write(&llm, &model, &fits).await {
            Some(text) if prose::divided(&text) => return Ok(text),
            Some(text) => solid = Some(text),
            None => {}
        }
    }
    // хороший текст без частей лучше, чем никакого
    solid.ok_or_else(|| NoVoice.into())
}

/// Заход меняется и от выпуска к выпуску, и при переписывании.
fn opening(job: &Job) -> String {
    speech::opening(job.id.unsigned_abs() as usize + job.revision.unsigned_abs() as usize)
}

pub(super) async fn prepare(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    job: &Job,
) -> anyhow::Result<Edition> {
    let Thought { topic } = Thought::deserialize(&job.facts)?;
    let facts = format!("Тема: {}\nВ чём спор: {}", topic.question, topic.angle);
    let task = format!("{}{THINK}{MARKS}{}", column(job.mascot()?), opening(job));
    let cover = titles::cover(bin, job, ["Мысли", "вслух"], &topic.question, &[]);
    let (cover, text) = tokio::join!(cover, compose(db, llm, job, &task, facts, None, |_| true));
    let options = topic
        .options
        .iter()
        .map(|o| format!("• {o}"))
        .collect::<Vec<_>>();
    // в истории виден и опрос, в Telegram он приходит отдельным сообщением
    let tail = format!("Опрос:\n{}", options.join("\n"));
    layout(job, &topic.question, &text?, (&tail, ""), cover?)
}

pub(super) async fn prepare_recap(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    job: &Job,
) -> anyhow::Result<Edition> {
    let recap = Recap::deserialize(&job.facts)?;
    let results = results(&recap.topic.options, &recap.votes);
    let facts = format!(
        "Тема: {}\nКоллега: {}\nПост коллеги:\n{}\n\nКак проголосовали читатели:\n{}",
        recap.topic.question,
        recap.colleague,
        recap.text,
        results.join("\n")
    );
    let task = format!("{}{REACT}{MARKS}{}", column(job.mascot()?), opening(job));
    let cover = titles::cover(bin, job, ["Итоги", "и реакции"], &recap.topic.question, &[]);
    let (cover, text) = tokio::join!(
        cover,
        compose(
            db,
            llm,
            job,
            &task,
            facts,
            Mascot::from_name(&recap.colleague),
            |_| true
        )
    );
    let mut plain = results.join("\n");
    let mut rich = results
        .iter()
        .map(|r| escape(r))
        .collect::<Vec<_>>()
        .join("  \n");
    if recap.example {
        let mark = "Тестовый пример: голоса выдуманы, опрос ещё идёт.";
        plain.push_str(&format!("\n\n{mark}"));
        rich.push_str(&format!("\n\n{mark}"));
    }
    layout(job, &recap.topic.question, &text?, (&plain, &rich), cover?)
}

/// Проценты по вариантам, от большего к меньшему.
fn results(options: &[String], votes: &[i32]) -> Vec<String> {
    let total: i32 = votes.iter().sum::<i32>().max(1);
    let mut rows: Vec<(&String, i32)> = options.iter().zip(votes.iter().copied()).collect();
    rows.sort_by_key(|(_, n)| -n);
    rows.iter()
        .map(|(o, n)| format!("{o} — {:.0}%", f64::from(*n) * 100.0 / f64::from(total)))
        .collect()
}

/// Заголовок, рассуждение, необязательный хвост (простой текст и разметка) и подпись.
fn layout(
    job: &Job,
    headline: &str,
    essay: &str,
    (plain_tail, rich_tail): (&str, &str),
    cover: Vec<u8>,
) -> anyhow::Result<Edition> {
    let (sign, table) = signature(job.mascot()?);
    let (text, body) = prose::render_opinion(essay);
    let mut rich = format!(
        "![](tg://photo?id=cover)\n\n**{}**\n\n{body}",
        escape(headline)
    );
    if !rich_tail.is_empty() {
        rich.push_str(&format!("\n\n---\n\n{rich_tail}"));
    }
    Ok(Edition {
        cover: Some(cover),
        plain: format!("{headline}\n\n{text}\n\n{plain_tail}\n\n{sign}"),
        rich: format!("{rich}\n\n{table}"),
        generated: true,
        remark: None,
        essay: Some(essay.to_owned()),
        facts: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_sorted_percentages() {
        let options = ["Да".to_owned(), "Нет".into(), "Иногда".into()];
        assert_eq!(
            results(&options, &[2, 5, 1]),
            ["Нет — 62%", "Да — 25%", "Иногда — 12%"]
        );
        assert_eq!(results(&options, &[0, 0, 0])[0], "Да — 0%");
    }

    #[test]
    fn another_mascot_always_answers() {
        for m in Mascot::ALL {
            assert_ne!(following(m), m);
        }
    }
}
