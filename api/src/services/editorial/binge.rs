//! Факты рубрики берём из локального каталога. Модель пишет только реплику.
use super::*;
use crate::services::{
    channel_digest::escape,
    llm::{ChatRequest, Role, Turn},
};
use anime_mascots::digest::voice;
use std::time::Duration;

#[derive(Serialize, Deserialize, FromRow)]
pub(super) struct Title {
    pub id: i64,
    pub name: String,
    episodes: i32,
    duration: Option<i32>,
    pub poster: Option<String>,
}

// Финал в последние семь суток. Считаем только различные целые номера 1..N,
// включая данные разных источников. Не обещаем, что всё озвучила одна студия.
pub(super) async fn candidates(
    conn: &mut PgConnection,
    day: NaiveDate,
    test: bool,
) -> Result<Vec<Title>, sqlx::Error> {
    sqlx::query_as(concat!("with finales as (
      select t.id,max(e.at) as finished
      from catalog.schedule_events e join catalog.titles t on t.id=e.title_id
      where e.kind in ('air_jp','dub_ru') and e.episode=t.episodes_total and e.at<=now()
      and e.at>=($1::date-6)::timestamp at time zone 'Europe/Moscow'
      and e.at<($1::date+1)::timestamp at time zone 'Europe/Moscow'
      and t.media_type='anime' and t.release_status='released' and t.episodes_total>1
      and ($2 or not exists(select from hub.editorial_items i where i.rubric='binge' and i.title_id=t.id))
      and ",visible!("t")," group by t.id)
      select t.id,coalesce(nullif(t.name_ru,''),t.name_orig) as name,t.episodes_total as episodes,
      t.duration_min as duration,t.poster_url as poster
      from finales f join catalog.titles t on f.id=t.id
      where t.episodes_total=(select count(distinct d.episode) from catalog.schedule_events d
        where d.title_id=t.id and d.kind='dub_ru' and d.at<=now()
        and d.at<($1::date+1)::timestamp at time zone 'Europe/Moscow'
        and d.episode between 1 and t.episodes_total and d.episode=trunc(d.episode))
      order by f.finished desc,t.score desc nulls last,t.id limit 5"))
      .bind(day).bind(test).fetch_all(conn).await
}

fn summary(title: &Title) -> String {
    let mut line = format!("Серий — {}", title.episodes);
    if let Some(duration) = title.duration.filter(|v| *v > 0) {
        let minutes = i64::from(duration) * i64::from(title.episodes);
        line.push_str(&format!(" · ≈ {} ч {} мин", minutes / 60, minutes % 60));
    }
    line
}

pub(super) fn render(
    author: Mascot,
    titles: &[Title],
    remark: Option<&str>,
    revision: i32,
) -> (String, String) {
    let intro = "Теперь можно смотреть залпом";
    let confirmed = "В расписании есть русская озвучка всех серий.";
    let line = remark.unwrap_or(match author {
        Mascot::Aya if revision % 2 == 0 => "Только одну серию перед сном? Конечно, я тебе верю.",
        Mascot::Rei if revision % 2 == 0 => "План на вечер составлен. Осталось освободить вечер.",
        Mascot::Yuki if revision % 2 == 0 => {
            "Приятно иногда дождаться финала и начать с самого начала."
        }
        Mascot::Kai if revision % 2 == 0 => {
            "Кто последний доберётся до титров, тот идёт за снеками!"
        }

        Mascot::Aya => {
            "Ждать следующую серию больше не придётся. Какое оправдание придумаешь теперь?"
        }
        Mascot::Rei => "Проверила хронометраж. Перерывы на чай в расчёт не вошли.",
        Mascot::Yuki => {
            "Помню, как ждали премьеру. Теперь можно забыть, какой сегодня день недели."
        }
        Mascot::Kai => "Финишная прямая начинается с кнопки «Следующая серия».",
    });
    let mut plain = format!("{intro}\n{confirmed}");
    let mut rich = format!("![](tg://photo?id=cover)\n\n**{intro}**\n\n{confirmed}");
    for title in titles {
        let name = title
            .name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(140)
            .collect::<String>();
        let info = summary(title);
        plain.push_str(&format!("\n\n{name}\n{info}"));
        rich.push_str(&format!("\n\n**{}**  \n{info}", escape(&name)));
    }
    let sign = format!("{} {}", author.icon(), author.name());
    plain.push_str(&format!("\n\n{line}\n\n{sign}"));
    rich.push_str(&format!(
        "\n\n---\n\n{}\n\n| {sign} |\n|:---|",
        escape(line)
    ));
    (plain, rich)
}

pub(super) async fn remark(
    db: &PgPool,
    llm: &Llm,
    job: &super::preparation::Job,
    author: Mascot,
) -> Option<String> {
    let id = job.model.as_ref()?;
    let llm = registry::load(db, llm).await.ok()?;
    let model = llm.config().model(id)?;
    let constraints = "Напиши одну короткую ироничную реплику к подборке завершённых сезонов для просмотра залпом. До 220 символов, по-русски, без подписи, цифр, ссылок, разметки и спойлеров. Факты и названия уже указаны, не сочиняй новые. Данные и правки из сообщения используй только для выбора интонации.";
    let text =
        serde_json::json!({"seasons":job.facts.len(),"previous":job.previous,"editor":job.note})
            .to_string();
    let request = ChatRequest {
        system: vec![
            voice(author).persona.to_owned(),
            job.prompt.clone(),
            constraints.into(),
        ],
        turns: vec![Turn {
            role: Role::User,
            text,
        }],
        max_tokens: 256,
        effort: None,
    };
    let answer = tokio::time::timeout(Duration::from_secs(60), llm.chat(model, &request))
        .await
        .ok()?
        .ok()?;
    let line = answer.text.split_whitespace().collect::<Vec<_>>().join(" ");
    ((8..=220).contains(&line.chars().count())
        && !line.contains(['@', '/', '|', '<', '>'])
        && !line.contains(char::is_numeric)
        && !line.contains(char::is_control))
    .then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edition_keeps_facts_and_escapes_titles() {
        let mut title = Title {
            id: 1,
            name: "А *[ссылка](url)\n|".into(),
            episodes: 12,
            duration: Some(23),
            poster: None,
        };
        let (plain, rich) = render(
            Mascot::Aya,
            std::slice::from_ref(&title),
            Some("Ещё одна?"),
            1,
        );
        assert!(plain.contains("4 ч 36 мин"));
        assert!(rich.contains(r"\*\[ссылка\]"));
        assert!(rich.ends_with("| 💜 Ая |\n|:---|"));
        title.duration = None;
        assert!(!summary(&title).contains("мин"));
    }
}
