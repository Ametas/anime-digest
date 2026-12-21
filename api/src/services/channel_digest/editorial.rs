//! Текст выпуска. Раскладка: обложка, приветствие, реплика отдельным абзацем, черта, расписание и в самом низу подпись маскота —
//! таблица из одной шапки с эмодзи и именем. Модель пишет только реплику: получает образ автора, сводку дня (счётчики, без названий) и свои прошлые реплики;
//! факты расписания и разметку формируем без участия модели.
use super::Episode;
use crate::{
    error::ApiError,
    services::llm::{ChatRequest, Llm, Provider, Role, Turn},
};
use anime_mascots::{
    Mascot,
    digest::{Voice, voice},
};
use chrono::{Datelike, NaiveDate};
use sqlx::PgPool;

// Внутри ячейки пользовательский текст не должен создавать ссылки, блоки или новые столбцы.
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

/// Автор выпуска по имени (в базе хранится имя): проверено при постановке в очередь.
fn mascot(by: &str) -> Mascot {
    Mascot::from_name(by).expect("validated digest author")
}

/// Приветствие дня: у автора три, по кругу (автор сменяется каждый день, его приветствие — раз в четыре дня).
fn greeting(day: NaiveDate, v: &Voice) -> &'static str {
    v.greetings[day.num_days_from_ce().div_euclid(4).rem_euclid(3) as usize]
}

pub(super) struct Edition {
    pub plain: String,
    pub markdown: String,
}

pub(super) fn render(day: NaiveDate, by: &str, rows: &[Episode], remark: Option<&str>) -> Edition {
    let m = mascot(by);
    let v = voice(m);
    let greeting = greeting(day, v);
    let reply = remark.unwrap_or(v.fallback);
    // под обложкой приветствие и реплика отдельными абзацами, после черты — расписание, в самом низу — подпись маскота
    let mut markdown = format!(
        "![](tg://photo?id=cover)\n\n{}\n\n{}\n\n---",
        escape(greeting),
        escape(reply)
    );
    let mut plain = format!("{greeting}\n{reply}\n\n{}", day.format("%d.%m.%Y"));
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
    // подпись — таблица из одной шапки с эмодзи и именем автора, без строк
    markdown.push_str(&format!("\n\n| {} {by} |\n|:---|", m.icon()));
    plain.push_str(&format!("\n\n{} {by}", m.icon()));
    Edition { plain, markdown }
}

/// Общие правила реплики: одни на всех авторов и важнее образа. Цифры запрещены, потому что ответ с цифрами отбрасывается проверкой
/// (модель не должна путать счётчики), названия и события — потому что модель их не знает и начнёт выдумывать.
const RULES: &str = "Ты пишешь одну реплику в утренний выпуск телеграм-канала об аниме. Реплика стоит сразу после твоего приветствия \
и перед таблицами расписания: это твой личный комментарий к сегодняшнему дню, в твоём характере и твоими словами. Одно-два коротких \
предложения, до двухсот символов, по-русски. Опирайся на сводку дня из сообщения: сколько серий, есть ли финалы и премьеры, какой день \
недели. Количества называй словами или не называй вовсе, цифрами не пиши. Не повторяй приветствие, не здоровайся, не подписывайся. \
Не называй тайтлы, студии и персонажей, не выдумывай события и новости, без спойлеров. Без ссылок, хэштегов, эмодзи и разметки. \
Избегай дежурных оборотов вроде «отличный повод», «не пропустите», «запасайтесь попкорном» и не начинай с «Сегодня». Не повторяй мысль \
и обороты своих прошлых реплик.";

const WEEKDAYS: [&str; 7] = [
    "понедельник",
    "вторник",
    "среда",
    "четверг",
    "пятница",
    "суббота",
    "воскресенье",
];

/// Запрос к модели: образ автора и общие правила — системной частью, сводка дня и прошлые реплики — сообщением.
fn remark_request(day: NaiveDate, v: &Voice, rows: &[Episode], recent: &[String]) -> ChatRequest {
    let count = |f: fn(&Episode) -> bool| rows.iter().filter(|r| f(r)).count();
    let mut facts = format!(
        "Сегодня {}. Твоё приветствие уже стоит перед репликой: «{}».\nСводка дня: всего серий {}; с русской озвучкой {}; уже вышли в Японии {}; ещё ожидаются {}; финалов {}; премьер {}.",
        WEEKDAYS[day.weekday().num_days_from_monday() as usize],
        greeting(day, v),
        rows.len(),
        count(|r| r.dub),
        count(|r| !r.dub && r.aired),
        count(|r| !r.dub && !r.aired),
        count(|r| r.finale),
        count(|r| r.episode == 1.0 && !r.finale),
    );
    if rows.is_empty() {
        facts.push_str("\nСерий в расписании сегодня нет.");
    }
    if !recent.is_empty() {
        facts.push_str("\nТвои прошлые реплики (не повторяй их):");
        for r in recent {
            facts.push_str(&format!("\n— {r}"));
        }
    }
    facts.push_str("\nНапиши реплику.");
    ChatRequest {
        system: vec![v.persona.to_owned(), RULES.to_owned()],
        turns: vec![Turn {
            role: Role::User,
            text: facts,
        }],
        max_tokens: 256,
        effort: None,
    }
}

pub(super) async fn personalize(
    db: &PgPool,
    llm: &Llm,
    id: i64,
    day: NaiveDate,
    by: &str,
    rows: &[Episode],
) -> Result<Option<String>, ApiError> {
    let Ok(llm) = crate::services::llm::registry::load(db, llm).await else {
        tracing::warn!(
            id,
            "digest: model configuration unavailable, using template"
        );
        return Ok(None);
    };
    let cfg = llm.config();
    let Some(model) = (match &crate::services::llm::registry::selected(db).await? {
        Some(id) => cfg.model(id),
        None => cfg
            .models
            .iter()
            .find(|m| m.provider == Provider::Deepseek && m.id.starts_with("deepseek:")),
    }) else {
        return Ok(None);
    };
    let recent: Vec<String> = sqlx::query_scalar(
        "select remark from hub.channel_digest
            where author=$2 and remark is not null and id<$1 order by id desc limit 3",
    )
    .bind(id)
    .bind(by)
    .fetch_all(db)
    .await?;
    let request = remark_request(day, voice(mascot(by)), rows, &recent);
    let Ok(Ok(reply)) = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        llm.chat(model, &request),
    )
    .await
    else {
        tracing::warn!(id, "digest: model unavailable, using template");
        return Ok(None);
    };
    let text = reply.text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !(8..=220).contains(&text.chars().count())
        || text.contains(['@', '/', '|', '<', '>'])
        || text.contains("://")
        || text.contains(char::is_numeric)
    {
        return Ok(None);
    }
    Ok(Some(text))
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
        for m in Mascot::ALL {
            let v = voice(m);
            let md = render(day, m.name(), &rows, Some("Тестовая реплика")).markdown;
            // под обложкой приветствие и реплика абзацами, черта, расписание; подпись маскота — последней, только шапка таблицы
            let head = format!(
                "![](tg://photo?id=cover)\n\n{}\n\nТестовая реплика\n\n---\n\n**",
                escape(greeting(day, v))
            );
            assert!(md.starts_with(&head), "{md}");
            assert!(
                md.ends_with(&format!("\n\n| {} {} |\n|:---|", m.icon(), m.name())),
                "{md}"
            );
            assert_eq!(
                md.matches(&format!("| {} {} |", m.icon(), m.name()))
                    .count(),
                1
            );
            assert!(!md.lines().any(|line| line.starts_with('#')));
            assert!(md.contains(r"Тайтл \| \*ссылка\* \# тест"));
            assert!(md.find("17:25").unwrap() < md.find("18:55").unwrap());
            assert_eq!(md.matches("Тайтл \\|").count(), 4);
        }
    }

    #[test]
    fn remark_request_carries_the_persona_and_a_wordy_summary_without_titles() {
        let day: NaiveDate = "2026-12-19".parse().unwrap();
        let ep = |dub, aired, finale, episode| Episode {
            name: "Секретный тайтл".into(),
            episode,
            dub,
            aired,
            air: None,
            finale,
        };
        let rows = [
            ep(true, true, true, 12.),
            ep(false, true, false, 3.),
            ep(false, false, false, 1.),
        ];
        for m in Mascot::ALL {
            let v = voice(m);
            let req = remark_request(day, v, &rows, &["Старая реплика".into()]);
            assert_eq!(req.system, vec![v.persona.to_owned(), RULES.to_owned()]);
            let text = &req.turns[0].text;
            assert!(text.contains("Сегодня суббота"), "{text}");
            assert!(text.contains(greeting(day, v)));
            assert!(text.contains("всего серий 3; с русской озвучкой 1; уже вышли в Японии 1; ещё ожидаются 1; финалов 1; премьер 1"), "{text}");
            assert!(text.contains("— Старая реплика"));
            // названия модели не передаём: она бы начала выдумывать о них
            assert!(!text.contains("Секретный тайтл"));
        }
    }
}
