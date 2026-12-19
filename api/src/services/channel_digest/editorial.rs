//! Текст выпуска. Модель получает только счётчики и предыдущие реплики,
//! факты расписания и разметку формируем без участия модели.
use super::{DigestTask, Episode};
use crate::{
    error::ApiError,
    services::llm::{ChatRequest, Llm, Provider, Role, Turn},
};
use chrono::{Datelike, NaiveDate};
use sqlx::PgPool;

pub(super) struct Voice {
    pub name: &'static str,
    icon: &'static str,
    style: &'static str,
    greetings: [&'static str; 3],
    fallback: &'static str,
}

pub(super) const AUTHORS: [Voice; 4] = [
    Voice {
        name: "Ая",
        icon: "💜",
        style: "Игриво флиртуешь с читателем, мягко подначиваешь, говоришь о себе в женском роде.",
        greetings: [
            "Доброе утро, мои дорогие. Вечер ещё свободен?",
            "Утро доброе! Присмотрим повод отменить планы?",
            "Кто тут обещал лечь пораньше? Доброе утро!",
        ],
        fallback: "Надеюсь, вы хотя бы для приличия попробуете сопротивляться.",
    },
    Voice {
        name: "Юки",
        icon: "❄️",
        style: "Невозмутимая эльфийка-архивариус с необычным восприятием времени, говоришь в женском роде.",
        greetings: [
            "Доброе утро. Сверила календарь.",
            "Сегодняшняя страница календаря готова.",
            "Доброе утро. Вот что нашла в расписании.",
        ],
        fallback: "Я бы посмотрела прямо сейчас. Впрочем, лет через десять тоже вполне своевременно.",
    },
    Voice {
        name: "Кай",
        icon: "⚡",
        style: "Энергичный, самоуверенный фанат экшена с добрым сарказмом, говоришь в мужском роде.",
        greetings: [
            "Доброе утро! Проверим, на что хватит вечера?",
            "Кофе готов? Погнали!",
            "Подъём! На сегодня есть план.",
        ],
        fallback: "Я уже выделил время на просмотр. Осталось объяснить это начальнику.",
    },
    Voice {
        name: "Рэй",
        icon: "🖊️",
        style: "Сдержанная и точная редакторша, сухая ирония, говоришь в женском роде.",
        greetings: [
            "Доброе утро. Расписание на сегодня готово.",
            "Сверила время эфиров. Можно планировать вечер.",
            "Доброе утро. Открываем расписание.",
        ],
        fallback: "Рекомендую заранее распределить свободное время. Впрочем, я знаю, чем это закончится.",
    },
];

pub(super) fn author(day: NaiveDate) -> &'static str {
    AUTHORS[day.num_days_from_ce().rem_euclid(4) as usize].name
}

fn voice(by: &str) -> &'static Voice {
    AUTHORS
        .iter()
        .find(|a| a.name == by)
        .expect("validated digest author")
}

// Внутри ячейки пользовательский текст не должен создавать ссылки, блоки или новые столбцы.
fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.split_whitespace().collect::<Vec<_>>().join(" ").chars() {
        if r#"\|*_~`[]()<>!$=#^"#.contains(c) {
            out.push('\\')
        }
        out.push(c);
    }
    out
}

pub(super) struct Edition {
    pub plain: String,
    pub markdown: String,
}

pub(super) fn render(day: NaiveDate, by: &str, rows: &[Episode], remark: Option<&str>) -> Edition {
    let v = voice(by);
    let greeting = v.greetings[day.num_days_from_ce().div_euclid(4).rem_euclid(3) as usize];
    let mut markdown = format!("![](tg://photo?id=cover)\n\n{greeting}");
    let mut plain = format!("{greeting}\n{}", day.format("%d.%m.%Y"));
    let mut shown = 0;
    for (group, title) in [
        "🎙 Уже с русской озвучкой",
        "🇯🇵 Время эфира наступило",
        "🕒 Ожидаются сегодня",
    ]
    .iter()
    .enumerate()
    {
        let mut first = true;
        for r in rows.iter().filter(|r| {
            if r.dub {
                group == 0
            } else if r.aired {
                group == 1
            } else {
                group == 2
            }
        }) {
            // 500 блоков и 32768 символов на сообщение, включая служебные блоки.
            if shown >= 450 || markdown.chars().count() > 31000 {
                break;
            }
            let name = r.name.split_whitespace().collect::<Vec<_>>().join(" ");
            let tag = if r.finale {
                " 🏁"
            } else if r.episode == 1.0 {
                " ✨"
            } else {
                ""
            };
            let time = r.air.as_deref().unwrap_or("—");
            let label = if r.dub { "•" } else { time };
            let row = if r.dub {
                format!("\n| {} | {}{tag} |", escape(&name), r.episode)
            } else {
                format!("\n| {time} | {} | {}{tag} |", escape(&name), r.episode)
            };
            if row.chars().count() > 1000 {
                continue;
            }
            if first {
                if shown > 0 {
                    markdown.push_str("\n\n---")
                }
                markdown.push_str(&format!("\n\n**{title}**\n\n"));
                markdown.push_str(if r.dub {
                    "| Тайтл | Серия |\n|:---|---:|"
                } else {
                    "| МСК | Тайтл | Серия |\n|:---|:---|---:|"
                });
                plain.push_str(&format!("\n\n{title}"));
                first = false;
            }
            markdown.push_str(&row);
            plain.push_str(&format!("\n{label} {name} — {}{tag}", r.episode));
            shown += 1;
        }
    }
    let mut note = String::new();
    if rows.is_empty() {
        note.push_str("Пока нет данных о сериях.")
    } else {
        if shown < rows.len() {
            note.push_str(&format!(
                "Ещё серий в расписании — {}. ",
                rows.len() - shown
            ))
        }
        if rows.iter().any(|r| r.finale) {
            note.push_str("🏁 Финал  ")
        }
        if rows.iter().any(|r| r.episode == 1.0 && !r.finale) {
            note.push_str("✨ Премьера")
        }
    }
    if !note.is_empty() {
        markdown.push_str(&format!("\n\n{note}"));
        plain.push_str(&format!("\n\n{note}"))
    }
    let reply = remark.unwrap_or(v.fallback);
    markdown.push_str(&format!(
        "\n\n---\n\n| {} {by} |\n|:---|\n| {} |",
        v.icon,
        escape(reply)
    ));
    plain.push_str(&format!("\n\n{} {by}\n{reply}", v.icon));
    Edition { plain, markdown }
}

pub(super) async fn personalize(
    db: &PgPool,
    llm: &Llm,
    task: &mut DigestTask,
) -> Result<(), ApiError> {
    if !matches!(task.state.as_str(), "testing" | "reviewing") || task.markdown.is_none() {
        return Ok(());
    }
    let Some(model) = llm
        .config()
        .models
        .iter()
        .find(|m| m.provider == Provider::Deepseek)
    else {
        return Ok(());
    };
    let v = voice(&task.author);
    let (day, sqlx::types::Json(rows), recent): (
        NaiveDate,
        sqlx::types::Json<Vec<Episode>>,
        Vec<String>,
    ) = sqlx::query_as(
        "select day,draft_rows,array(select remark from hub.channel_digest
            where author=$2 and remark is not null and id<$1 order by id desc limit 3)
         from hub.channel_digest where id=$1",
    )
    .bind(task.id)
    .bind(&task.author)
    .fetch_one(db)
    .await?;
    let prompt = format!(
        "Серий в расписании: {}. Финалов: {}. Премьер: {}. Не повторяй эти прошлые реплики: {:?}",
        rows.len(),
        rows.iter().filter(|r| r.finale).count(),
        rows.iter().filter(|r| r.episode == 1.0).count(),
        recent
    );
    let request = ChatRequest {
        system: vec![format!(
            "Ты {} из Anime Digest. {} Напиши только заключительную шутливую реплику к утреннему расписанию аниме, одно-два предложения до 200 символов. Без подписи, приветствия, ссылок, разметки, чисел, спойлеров, выдуманных событий и названий. По-русски.",
            v.name, v.style
        )],
        turns: vec![Turn {
            role: Role::User,
            text: prompt,
        }],
        max_tokens: 256,
        effort: None,
    };
    // HTTP-клиент бота ждёт 10 секунд. Транзакция выдачи уже закрыта.
    let Ok(Ok(reply)) =
        tokio::time::timeout(std::time::Duration::from_secs(6), llm.chat(model, &request)).await
    else {
        tracing::warn!(id = task.id, "digest: DeepSeek unavailable, using template");
        return Ok(());
    };
    let text = reply.text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !(8..=220).contains(&text.chars().count())
        || text.contains(['@', '/', '|', '<', '>'])
        || text.contains("://")
        || text.contains(char::is_numeric)
    {
        return Ok(());
    }
    let edition = render(day, &task.author, &rows, Some(&text));
    task.caption = edition.plain;
    task.markdown = Some(edition.markdown);
    sqlx::query(
        "update hub.channel_digest set caption=$2,markdown=$3,remark=$4 where id=$1 and state=$5",
    )
    .bind(task.id)
    .bind(&task.caption)
    .bind(&task.markdown)
    .bind(text)
    .bind(&task.state)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rich_tables_are_chronological_without_headings_and_escape_names() {
        let day = "2026-12-19".parse().unwrap();
        let episode = |dub, aired, time: &str| Episode {
            name: "Тайтл | *ссылка*\n# тест".into(),
            episode: 5.,
            dub,
            aired,
            air: Some(time.into()),
            finale: false,
        };
        let rows = [
            episode(true, true, "15:00"),
            episode(false, true, "16:00"),
            episode(false, false, "17:25"),
            episode(false, false, "18:55"),
        ];
        for v in AUTHORS {
            let md = render(day, v.name, &rows, Some("Тестовая реплика")).markdown;
            assert!(md.starts_with("![](tg://photo?id=cover)"));
            assert!(md.contains(&format!(
                "| {} {} |\n|:---|\n| Тестовая реплика |",
                v.icon, v.name
            )));
            assert!(!md.lines().any(|line| line.starts_with('#')));
            assert!(md.contains(r"Тайтл \| \*ссылка\* \# тест"));
            assert!(md.find("17:25").unwrap() < md.find("18:55").unwrap());
            assert_eq!(md.matches("Тайтл \\|").count(), 4);
        }
    }
}
