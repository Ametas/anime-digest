//! Текст выпуска. Раскладка: обложка, приветствие, реплика отдельным абзацем, черта, расписание и в самом низу подпись маскота —
//! таблица из одной шапки с эмодзи и именем. Модель пишет только реплику: получает образ автора, сводку дня (счётчики, без названий) и свои прошлые реплики;
//! факты расписания и разметку формируем без участия модели.
use super::Episode;
use crate::{
    error::ApiError,
    services::{
        catalog::{excerpt, public::page::esc},
        channel_memory::Echo,
        channel_reaction::Reaction,
        channel_site::{self, Site},
        channel_table::{self, END, Table},
        channel_voice::{self, Ask, Memory, escape},
        llm::{Llm, ModelSpec, Provider, registry},
        providers::MediaType,
    },
};
use anime_mascots::{Mascot, character::Character};
use chrono::{Datelike, NaiveDate};
use sqlx::PgPool;

/// Автор выпуска по имени (в базе хранится имя): проверено при постановке в очередь.
fn mascot(by: &str) -> Mascot {
    Mascot::from_name(by).expect("validated digest author")
}

/// Приветствие дня: у автора три, по кругу (автор сменяется каждый день, его приветствие — раз в четыре дня).
fn greeting(day: NaiveDate, v: &Character) -> &'static str {
    v.greetings[day.num_days_from_ce().div_euclid(4).rem_euclid(3) as usize]
}

pub(super) struct Edition {
    pub plain: String,
    pub markdown: String,
}

/// Какая таблица у группы: у озвучки название и серия, у эфира ещё и время.
fn layout(dub: bool) -> (Table, &'static [&'static str]) {
    if dub {
        (Table::Pair, &["Тайтл", "Серия"])
    } else {
        (Table::Triple, &["МСК", "Тайтл", "Серия"])
    }
}

fn table_row(r: &Episode, name: &str, tag: &str, site: Option<Site<'_>>) -> String {
    let link =
        |text: &str| channel_site::link(site, MediaType::Anime, r.title_id, &r.orig, &esc(text));
    let name = excerpt::cut(name, 140);
    let episode = format!("{}{tag}", r.episode);
    let (table, _) = layout(r.dub);
    if r.dub {
        return table.row(&[&link(&name), &episode]);
    }
    let name: Vec<String> = channel_table::lines(&name)
        .iter()
        .map(|line| link(line))
        .collect();
    let time = r.air.as_deref().unwrap_or("—");
    table.row(&[time, &name.join("<br>"), &episode])
}

pub(super) fn render(
    day: NaiveDate,
    by: &str,
    rows: &[Episode],
    remark: Option<&str>,
    reaction: Option<&Reaction>,
    site: Option<Site<'_>>,
) -> Edition {
    let m = mascot(by);
    let v = m.character();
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
            let row = table_row(r, &name, tag, site);
            if row.chars().count() > 2000 {
                continue;
            }
            if first {
                if shown > 0 {
                    markdown.push_str("\n\n---")
                }
                let (table, labels) = layout(r.dub);
                markdown.push_str(&format!("\n\n**{title}**\n\n{}", table.head(labels)));
                plain.push_str(&format!("\n\n{title}"));
                first = false;
            }
            markdown.push_str(&row);
            plain.push_str(&format!("\n{label} {name} — {}{tag}", r.episode));
            shown += 1;
        }
        if !first {
            markdown.push_str(END)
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
    let (sign, table) = channel_voice::signature(m);
    markdown.push_str(&format!("\n\n{table}"));
    plain.push_str(&format!("\n\n{sign}"));
    if let Some(r) = reaction {
        markdown.push_str(&format!("\n\n{}", r.markdown()));
    }
    Edition { plain, markdown }
}

/// Место реплики в выпуске. Общие правила — в `channel_voice::RULES`.
const TASK: &str = "Ты пишешь одну реплику в утренний выпуск телеграм-канала об аниме. Реплика стоит сразу после твоего приветствия \
и перед таблицами расписания: это твоё отношение к сегодняшнему дню. Не повторяй приветствие.";

const WEEKDAYS: [&str; 7] = [
    "понедельник",
    "вторник",
    "среда",
    "четверг",
    "пятница",
    "суббота",
    "воскресенье",
];

/// Сводка дня для модели: счётчики и уже выбранное приветствие, без названий.
fn summary(day: NaiveDate, v: &Character, rows: &[Episode]) -> String {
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
    facts
}

/// Модель дайджеста: выбранная в настройках или первая у подключения deepseek.
pub(super) async fn model(db: &PgPool, llm: &Llm) -> Result<Option<(Llm, ModelSpec)>, ApiError> {
    let Ok(llm) = registry::load(db, llm).await else {
        tracing::warn!("digest: model configuration unavailable, using template");
        return Ok(None);
    };
    let cfg = llm.config();
    let model = match &registry::selected(db).await? {
        Some(id) => cfg.model(id),
        None => cfg
            .models
            .iter()
            .find(|m| m.provider == Provider::Deepseek && m.id.starts_with("deepseek:")),
    }
    .cloned();
    Ok(model.map(|m| (llm, m)))
}

pub(super) async fn personalize(
    db: &PgPool,
    (llm, model): &(Llm, ModelSpec),
    day: NaiveDate,
    by: &str,
    rows: &[Episode],
    echo: Option<&Echo>,
) -> Result<Option<String>, ApiError> {
    let author = mascot(by);
    let ask = Ask {
        author,
        task: TASK,
        wishes: "",
        facts: summary(day, author.character(), rows),
        recent: &channel_voice::recent(db, author).await?,
        memory: Memory {
            echo,
            today: day,
            colleague: None,
        },
    };
    Ok(ask.remark(llm, model).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rich_tables_are_chronological_without_headings_and_escape_names() {
        let day = "2026-12-19".parse().unwrap();
        let episode = |dub, aired, time: &str| Episode {
            title_id: 1,
            orig: "Steins Gate".into(),
            at: None,
            name: "Тайтл | *ссылка*\n# <тест>".into(),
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
            let v = m.character();
            let md = render(day, m.name(), &rows, Some("Тестовая реплика"), None, None).markdown;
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
            // у озвучки название на два столбца, у эфира время, название по строкам и серия стоят отдельно
            assert!(md.contains(r#"<tr><td colspan="2" align="left">Тайтл | *ссылка* # &lt;тест&gt;</td><td align="right">5</td></tr></table>"#), "{md}");
            assert!(md.contains(r#"<tr><td align="left">17:25</td><td align="left">Тайтл | *ссылка* # &lt;тест&gt;</td><td align="right">5</td></tr>"#), "{md}");
            assert_eq!(md.matches("<table").count(), md.matches("</table>").count());
            assert!(md.find("17:25").unwrap() < md.find("18:55").unwrap());
            assert_eq!(md.matches("Тайтл |").count(), 4);
        }
    }

    #[test]
    fn every_line_of_a_name_links_to_the_title_page() {
        let mut r = Episode {
            title_id: 7,
            orig: "Steins Gate".into(),
            at: None,
            name: String::new(),
            episode: 13.,
            dub: false,
            aired: false,
            air: Some("15:30".into()),
            finale: true,
        };
        let name = "Я очнулся будучи пилотом сильнейшего корабля";
        let site = Site::new(Some("https://site.example"), None, "digest");
        let url = "https://site.example/anime/7-steins-gate?from=channel-digest";
        assert_eq!(
            table_row(&r, name, " 🏁", site),
            format!(
                "<tr><td align=\"left\">15:30</td><td align=\"left\"><a href=\"{url}\">Я очнулся будучи пилотом</a><br><a href=\"{url}\">сильнейшего корабля</a></td><td align=\"right\">13 🏁</td></tr>"
            )
        );
        r.dub = true;
        assert_eq!(
            table_row(&r, name, "", site),
            format!(
                "<tr><td colspan=\"2\" align=\"left\"><a href=\"{url}\">{name}</a></td><td align=\"right\">13</td></tr>"
            )
        );
    }

    #[test]
    fn the_day_summary_has_counts_and_the_greeting_but_no_titles() {
        let day: NaiveDate = "2026-12-19".parse().unwrap();
        let ep = |dub, aired, finale, episode| Episode {
            title_id: 1,
            orig: String::new(),
            at: None,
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
            let v = m.character();
            let text = summary(day, v, &rows);
            assert!(text.contains("Сегодня суббота"), "{text}");
            assert!(text.contains(greeting(day, v)));
            assert!(text.contains("всего серий 3; с русской озвучкой 1; уже вышли в Японии 1; ещё ожидаются 1; финалов 1; премьер 1"), "{text}");
            // названия модели не передаём: она бы начала выдумывать о них
            assert!(!text.contains("Секретный тайтл"));
        }
    }
}
