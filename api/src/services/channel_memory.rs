//! Память редакции: о чём недавно писали коллеги. Маскот может подколоть коллегу или дополнить его, а пост тогда выходит ответом на
//! исходный. Общая для утреннего дайджеста и рубрик. Берём только опубликованное: отклонённого черновика читатель не видел.
use crate::services::{catalog::excerpt, channel_posts::still_posted, editorial::EditorialRubric};
use anime_mascots::{Mascot, relations};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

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

/// Подходящий пост коллеги за последние дни: сначала тот, где обращались к автору, потом самый свежий.
pub(super) async fn echo(
    db: &PgPool,
    me: Mascot,
    day: NaiveDate,
) -> Result<Option<Echo>, sqlx::Error> {
    type Row = (String, i32, String, NaiveDate, String, bool);
    let row: Option<Row> = sqlx::query_as(concat!(
        "with said as (
           select p.day,v.started_at as at,v.author,p.rubric,v.caption as text,v.message_id,v.echo
           from hub.editorial_versions v join hub.editorial_posts p using(id)
           where v.state='published' and p.channel is not null and v.message_id is not null and ",
        still_posted!("p.channel", "v.message_id"),
        "
           union all
           select day,coalesce(finished_at,checked_at),author,'digest',remark,message_id,echo
           from hub.channel_digest where channel is not null and message_id is not null and remark is not null and ",
        still_posted!("channel_digest.channel", "channel_digest.message_id"),
        "
         ), fresh as (select * from said where day between $2::date-$3::int and $2)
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
    .fetch_optional(db)
    .await?;
    Ok(
        row.and_then(|(author, message_id, rubric, day, text, about_me)| {
            Some(Echo {
                author: Mascot::from_name(&author)?,
                message_id,
                topic: EditorialRubric::title(&rubric)
                    .unwrap_or("Утренний дайджест")
                    .into(),
                day,
                text: excerpt::cut(&text, EXCERPT),
                about_me,
            })
        }),
    )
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
и дай понять, о чём речь, тем, кто тот пост не видел. Шути по-доброму. Не пересказывай тот пост, не приписывай коллеге слов, которых там нет, и не упоминай \
других коллег. Главным остаётся твой пост. Если к месту не ложится, не упоминай никого.",
            capitalize(when(self.day, today)),
            self.author.wrote(),
            self.topic,
            self.text,
            relations::about(me, self.author),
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

/// Нет ли в тексте маскотов, о которых автору не рассказывали. `known` — сводка и факты: там могут быть тёзки, например Юки Кадзиура.
pub(super) fn no_strangers(text: &str, me: Mascot, colleague: Option<Mascot>, known: &str) -> bool {
    Mascot::ALL
        .into_iter()
        .filter(|m| *m != me && Some(*m) != colleague)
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
        assert!(ok("Кай опять кричит. Рэй недовольна.", ""));
        assert!(!ok("Ая бы одобрила.", ""));
        assert!(!ok("Музыку написала Юки Кадзиура.", ""));
        assert!(ok(
            "Музыку написала Юки Кадзиура.",
            "Композитор — Юки Кадзиура."
        ));
    }
}
