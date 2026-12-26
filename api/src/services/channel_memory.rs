//! Память редакции: о чём недавно писали коллеги. Маскот может подколоть коллегу или дополнить его, а пост тогда выходит ответом на
//! исходный. Общая для утреннего дайджеста и рубрик. Берём только опубликованное: отклонённого черновика читатель не видел.
use crate::{
    error::ApiError,
    services::{
        catalog::excerpt,
        channel_posts::still_posted,
        channel_reaction::{self, Reaction},
        channel_voice,
        editorial::{EditorialChannel, EditorialRubric},
        events,
    },
};
use anime_mascots::Mascot;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

/// Не чаще: подколка в каждом посте быстро надоест. Два ответа подряд тоже не делаем.
const PER_WEEK: i64 = 5;
/// Сколько дней пост коллеги ещё на слуху.
const DAYS: i32 = 6;
/// Знаков чужого поста в запросе к модели.
const EXCERPT: usize = 500;

/// Пост коллеги, на который можно ответить. Хранится в `echo` у версии, если автор им воспользовался.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Echo {
    pub author: Mascot,
    pub message_id: i32,
    /// Название рубрики.
    pub topic: String,
    pub day: NaiveDate,
    pub text: String,
    /// В том посте коллега сам отвечал нынешнему автору.
    pub about_me: bool,
}

// Посты маскотов, которые вышли и всё ещё стоят в канале. Реакция коллеги под постом автору не приписывается: она в своей колонке.
macro_rules! said {
    () => {
        concat!(
        "with said as (
           select p.day,v.started_at as at,v.author,p.rubric,v.caption as text,v.message_id,v.echo,v.reaction,
           exists(select from hub.channel_posts c where c.channel=p.channel and c.message_id=v.message_id and c.forgotten) as forgotten
           from hub.editorial_versions v join hub.editorial_posts p using(id)
           where v.state='published' and p.channel is not null and v.message_id is not null and ",
        still_posted!("p.channel", "v.message_id"),
        "
           union all
           select day,coalesce(finished_at,checked_at),author,'digest',remark,message_id,echo,reaction,
           exists(select from hub.channel_posts c where c.channel=channel_digest.channel and c.message_id=channel_digest.message_id and c.forgotten)
           from hub.channel_digest where channel is not null and message_id is not null and remark is not null and ",
        still_posted!("channel_digest.channel", "channel_digest.message_id"),
        "
         )"
        )
    };
}

/// Коды рубрик, посты которых стоят в этом канале, вместе с дайджестом: коллеге отвечают там же, где он писал.
fn heard_in(channel: EditorialChannel) -> Vec<&'static str> {
    let mut codes = channel.rubrics();
    if channel == EditorialChannel::Anime {
        codes.push("digest");
    }
    codes
}

/// Подходящий пост коллеги за последние дни: сначала тот, где обращались к автору, потом самый свежий.
pub(super) async fn echo(
    db: &PgPool,
    me: Mascot,
    day: NaiveDate,
    channel: EditorialChannel,
) -> Result<Option<Echo>, sqlx::Error> {
    type Row = (String, i32, String, NaiveDate, String, bool);
    let row: Option<Row> = sqlx::query_as(concat!(
        said!(),
        ", fresh as (select * from said where not forgotten and rubric=any($6) and day between $2::date-$3::int and $2)
         select author,message_id,rubric,day,text,coalesce(echo->>'author'=$4,false) as about_me from fresh f
         where author<>$1 and not exists(select from fresh e where (e.echo->>'message_id')::int=f.message_id)
         and (select echo is null from fresh order by at desc nulls last limit 1)
         and (select count(*) from fresh where echo is not null)<$5
         order by about_me desc,at desc nulls last limit 1",
    ))
    .bind(me.name())
    .bind(day)
    .bind(DAYS)
    .bind(me.key())
    .bind(PER_WEEK)
    .bind(heard_in(channel))
    .fetch_optional(db)
    .await?;
    Ok(
        row.and_then(|(author, message_id, rubric, day, text, about_me)| {
            Some(Echo {
                author: Mascot::from_name(&author)?,
                message_id,
                topic: topic(&rubric),
                day,
                text: excerpt::cut(&text, EXCERPT),
                about_me,
            })
        }),
    )
}

/// Что маскоты помнят сейчас: для экрана в админке.
#[derive(Serialize, ToSchema)]
pub struct MascotMemory {
    /// Сколько дней пост остаётся на слуху.
    pub days: i32,
    /// Ответов коллегам за эти дни: сделано и сколько можно.
    pub answers: i64,
    pub answers_limit: i64,
    pub posts: Vec<RememberedPost>,
    pub mascots: Vec<MascotRecall>,
}

#[derive(Serialize, ToSchema)]
pub struct RememberedPost {
    pub message_id: i32,
    pub author: Mascot,
    /// Название рубрики.
    pub topic: String,
    pub day: NaiveDate,
    /// Столько текста и увидит коллега.
    pub text: String,
    /// Кто уже ответил на пост: второй раз на него не отвечают.
    pub answered_by: Option<Mascot>,
    /// Забыт вручную: в канале стоит, но маскоты о нём не вспоминают.
    pub forgotten: bool,
    pub reaction: Option<Reaction>,
}

/// Что маскот получит в запросе, если будет писать следующий пост.
#[derive(Serialize, ToSchema)]
pub struct MascotRecall {
    pub mascot: Mascot,
    /// Пост коллеги, на который он может ответить; пусто — отвечать не на что или рано.
    pub next: Option<i32>,
    /// Свои последние реплики и реакции: их просят не повторять.
    pub remarks: Vec<String>,
    pub reactions: Vec<String>,
    /// Сколько знаков память добавит к запросу.
    pub size: i32,
}

pub async fn overview(db: &PgPool, channel: EditorialChannel) -> Result<MascotMemory, ApiError> {
    let today: NaiveDate = sqlx::query_scalar("select (now() at time zone 'Europe/Moscow')::date")
        .fetch_one(db)
        .await?;
    #[derive(sqlx::FromRow)]
    struct Said {
        day: NaiveDate,
        author: String,
        rubric: String,
        text: String,
        message_id: i32,
        forgotten: bool,
        #[sqlx(json(nullable))]
        echo: Option<Echo>,
        #[sqlx(json(nullable))]
        reaction: Option<Reaction>,
    }
    let said: Vec<Said> = sqlx::query_as(concat!(
        said!(),
        " select day,author,rubric,text,message_id,forgotten,echo,reaction from said where rubric=any($3) and day between $1::date-$2::int and $1 order by at desc nulls last"
    ))
    .bind(today)
    .bind(DAYS)
    .bind(heard_in(channel))
    .fetch_all(db)
    .await?;
    let answered: Vec<_> = said
        .iter()
        .filter_map(|s| Some((s.echo.as_ref()?.message_id, Mascot::from_name(&s.author)?)))
        .collect();
    let mut mascots = Vec::new();
    for mascot in Mascot::ALL {
        let next = echo(db, mascot, today, channel).await?;
        let remarks = channel_voice::recent(db, mascot).await?;
        let reactions = channel_reaction::recent(db, mascot).await?;
        let invite = next
            .as_ref()
            .map_or(0, |e| e.prompt(mascot, today).chars().count());
        let own: usize = remarks.iter().map(|r| r.chars().count()).sum();
        mascots.push(MascotRecall {
            mascot,
            next: next.map(|e| e.message_id),
            remarks,
            reactions,
            size: i32::try_from(invite + own).unwrap_or(i32::MAX),
        });
    }
    let posts = said
        .into_iter()
        .filter_map(|s| {
            Some(RememberedPost {
                author: Mascot::from_name(&s.author)?,
                topic: topic(&s.rubric),
                answered_by: answered.iter().find(|a| a.0 == s.message_id).map(|a| a.1),
                message_id: s.message_id,
                day: s.day,
                text: excerpt::cut(&s.text, EXCERPT),
                forgotten: s.forgotten,
                reaction: s.reaction,
            })
        })
        .collect();
    Ok(MascotMemory {
        days: DAYS,
        answers: answered.len() as i64,
        answers_limit: PER_WEEK,
        posts,
        mascots,
    })
}

/// Просит маскотов забыть пост или вспомнить его снова. Из канала он не удаляется.
pub async fn forget(
    db: &PgPool,
    actor: &str,
    channel: Option<i64>,
    message_id: i32,
    forgotten: bool,
) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let found = sqlx::query(
        "update hub.channel_posts set forgotten=$3 where channel=$1 and message_id=$2 and deleted_at is null",
    )
    .bind(channel)
    .bind(message_id)
    .bind(forgotten)
    .execute(&mut *tx)
    .await?;
    if found.rows_affected() == 0 {
        return Err(ApiError::NotFound("post is not in the channel".into()));
    }
    events::audit(
        &mut tx,
        "admin",
        actor,
        "channel.forget",
        "message",
        &message_id.to_string(),
        None,
        Some(serde_json::json!({ "forgotten": forgotten })),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn topic(rubric: &str) -> String {
    EditorialRubric::title(rubric)
        .unwrap_or("Утренний дайджест")
        .into()
}

/// «сегодня», «вчера» или «в среду».
pub(super) fn when(day: NaiveDate, today: NaiveDate) -> &'static str {
    match (today - day).num_days() {
        0 => "сегодня",
        1 => "вчера",
        _ => on_weekday(day),
    }
}

pub(super) fn on_weekday(day: NaiveDate) -> &'static str {
    [
        "в понедельник",
        "во вторник",
        "в среду",
        "в четверг",
        "в пятницу",
        "в субботу",
        "в воскресенье",
    ][day.weekday().num_days_from_monday() as usize]
}

impl Echo {
    /// Приглашение ответить. Решает модель: если к месту не ложится, пост выходит без ответа.
    pub fn prompt(&self, me: Mascot, today: NaiveDate) -> String {
        let name = self.author.name();
        format!(
            "\n\nПамять редакции. {} {name} {} в рубрике «{}»:\n«{}»\n{}{}\nЕсли ложится к месту, одной фразой подколи или дополни этого коллегу: назови по имени \
и скажи прямо, о чём был тот пост: большинство читателей его не видели, и без этого шутка непонятна. Шути по-доброму. Не пересказывай тот пост, не приписывай коллеге слов, которых там нет, и не упоминай \
других коллег. Главным остаётся твой пост. Если к месту не ложится, не упоминай никого.",
            capitalize(when(self.day, today)),
            self.author.wrote(),
            self.topic,
            self.text,
            me.about(self.author),
            if self.about_me {
                " В том посте тебя задели: можешь ответить."
            } else {
                ""
            },
        )
    }

    /// Справка модератору: на какой пост отвечает автор.
    pub fn note(&self) -> String {
        format!(
            "Ответ коллеге: {}, «{}», {}. Пост выйдет ответом на это сообщение.\n«{}»",
            self.author.name(),
            self.topic,
            self.day.format("%d.%m"),
            excerpt::cut(&self.text, 300)
        )
    }
}

/// Нет ли в тексте маскотов, о которых автору не рассказывали, и не говорит ли он о себе в третьем лице. `known` — сводка и факты: там могут быть
/// тёзки, например Юки Кадзиура.
pub(super) fn no_strangers(text: &str, me: Mascot, colleague: Option<Mascot>, known: &str) -> bool {
    Mascot::ALL
        .into_iter()
        .filter(|m| *m == me || Some(*m) != colleague)
        .all(|m| !m.mentioned(text) || m.mentioned(known))
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo() -> Echo {
        Echo {
            author: Mascot::Kai,
            message_id: 7,
            topic: "Новости".into(),
            day: "2026-12-21".parse().unwrap(),
            text: "Второй сезон! Погнали!".into(),
            about_me: false,
        }
    }

    #[test]
    fn the_prompt_says_who_when_and_how_they_get_along() {
        let mut e = echo();
        let text = e.prompt(Mascot::Rei, "2026-12-22".parse().unwrap());
        assert!(
            text.contains("Вчера Кай писал в рубрике «Новости»:\n«Второй сезон! Погнали!»"),
            "{text}"
        );
        assert!(text.contains("красной ручкой") && !text.contains("тебя задели"));
        e.about_me = true;
        let text = e.prompt(Mascot::Rei, "2026-12-24".parse().unwrap());
        assert!(text.contains("В понедельник Кай") && text.contains("тебя задели"));
        assert!(e.note().contains("Кай, «Новости», 21.12"));
    }

    #[test]
    fn invented_colleagues_are_refused_but_namesakes_from_the_facts_are_not() {
        let ok = |text, known| no_strangers(text, Mascot::Rei, Some(Mascot::Kai), known);
        assert!(ok("Кай опять кричит. Я недовольна.", ""));
        assert!(!ok("Ая бы одобрила.", ""));
        // о себе в третьем лице не говорят
        assert!(!ok("Кай опять кричит. Рэй недовольна.", ""));
        assert!(!ok("Музыку написала Юки Кадзиура.", ""));
        assert!(ok(
            "Музыку написала Юки Кадзиура.",
            "Композитор — Юки Кадзиура."
        ));
    }
}
