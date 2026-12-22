//! Тайтлы в посте рубрики: колонки выборки, строка фактов и общая раскладка. Рубрики отличаются отбором, заголовком и пометкой.
use super::*;
use crate::services::{
    catalog::{excerpt, public::page, slug::slug},
    channel_voice::{escape, signature},
};
use chrono::Datelike;

/// Колонки [`Title`] для тайтла с псевдонимом `t`.
macro_rules! editorial_title_cols {
    () => {
        "t.id,coalesce(nullif(t.name_ru,''),t.name_orig) as name,t.name_orig as orig,
         t.episodes_total as episodes,t.duration_min as duration,t.poster_url as poster,
         t.score::float8 as score,extract(year from t.aired_on)::int as year,t.kind,t.description as about,
         array(select g.name_ru from catalog.title_genres tg join catalog.genres g on g.id=tg.genre_id
               where tg.title_id=t.id and not g.is_adult order by g.id limit 3) as genres"
    };
}
pub(super) use editorial_title_cols;

/// Знаков описания в посте.
const ABOUT: usize = 180;

/// Снимок тайтла в `editorial_posts.facts`. Новые поля — с `default`: в очереди могут лежать старые снимки.
#[derive(Clone, Serialize, Deserialize, FromRow)]
pub(super) struct Title {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub orig: String,
    pub episodes: Option<i32>,
    pub duration: Option<i32>,
    pub poster: Option<String>,
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default)]
    pub year: Option<i32>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub about: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    /// Тестовый пример из каталога: факты рубрики для него не проверялись.
    #[serde(default)]
    #[sqlx(default)]
    pub example: bool,
    #[serde(default)]
    #[sqlx(flatten)]
    pub event: Event,
}

/// Премьера или финал в ближайшие дни (рубрика «В фокусе недели»); у остальных рубрик пусто.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize, FromRow)]
pub(super) struct Event {
    #[sqlx(default)]
    pub day: Option<NaiveDate>,
    #[sqlx(default)]
    pub premiere: bool,
}

impl Event {
    /// «Премьера в четверг, 25 декабря».
    fn label(&self) -> Option<String> {
        const DAYS: [&str; 7] = [
            "в понедельник",
            "во вторник",
            "в среду",
            "в четверг",
            "в пятницу",
            "в субботу",
            "в воскресенье",
        ];
        const MONTHS: [&str; 12] = [
            "января",
            "февраля",
            "марта",
            "апреля",
            "мая",
            "июня",
            "июля",
            "августа",
            "сентября",
            "октября",
            "ноября",
            "декабря",
        ];
        let day = self.day?;
        Some(format!(
            "{} {}, {} {}",
            if self.premiere {
                "Премьера"
            } else {
                "Финал"
            },
            DAYS[day.weekday().num_days_from_monday() as usize],
            day.day(),
            MONTHS[day.month0() as usize]
        ))
    }
}

/// Снимок выпуска в `editorial_posts.facts`. До появления тем это был просто список тайтлов — читаем оба вида.
#[derive(Serialize)]
pub(super) struct Facts {
    pub theme: Option<String>,
    pub titles: Vec<Title>,
}

impl Facts {
    pub fn read(raw: &serde_json::Value) -> Result<Self, serde_json::Error> {
        Ok(Self {
            theme: raw["theme"].as_str().map(str::to_owned),
            titles: Vec::deserialize(raw.get("titles").unwrap_or(raw))?,
        })
    }

    /// Снимок выпуска из базы; нечитаемый считается пустым, и выпуск снимается.
    pub async fn load(conn: &mut PgConnection, id: i64) -> Result<Self, sqlx::Error> {
        let raw: serde_json::Value =
            sqlx::query_scalar("select facts from hub.editorial_posts where id=$1")
                .bind(id)
                .fetch_one(conn)
                .await?;
        Ok(Self::read(&raw).unwrap_or(Self {
            theme: None,
            titles: vec![],
        }))
    }

    pub fn ids(&self) -> Vec<i64> {
        self.titles.iter().map(|t| t.id).collect()
    }

    /// Сверка снимка: `ok` — факты тайтла по-прежнему верны.
    pub fn keep(self, ok: impl Fn(&Title) -> bool) -> rubric::Check {
        let theme = self.theme;
        let (titles, lost): (Vec<_>, Vec<_>) = self.titles.into_iter().partition(ok);
        if titles.is_empty() {
            rubric::Check::Invalid
        } else if lost.is_empty() {
            rubric::Check::Valid
        } else {
            rubric::Check::Shrunk {
                facts: serde_json::json!(Facts { theme, titles }),
                lost: lost.into_iter().map(|t| (t.id, t.name)).collect(),
            }
        }
    }
}

impl Title {
    /// Название со ссылкой, строка фактов и описание: простой текст и Rich Markdown.
    pub fn block(&self, site: Option<&str>, with_year: bool) -> (String, String) {
        let name = excerpt::cut(&self.name, 140);
        let line = self.line(with_year);
        let link = match site {
            Some(site) => format!(
                "[{}]({site}{})",
                escape(&name),
                page::path(self.id, &slug(&self.orig))
            ),
            None => escape(&name),
        };
        let (mut plain, mut rich) = (name, format!("**{link}**"));
        for text in [Some(line.as_str()), self.about.as_deref()]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
        {
            plain.push_str(&format!("\n{text}"));
            rich.push_str(&format!("  \n{}", escape(text)));
        }
        (plain, rich)
    }

    /// Полное время просмотра, минут.
    pub fn minutes(&self) -> Option<i64> {
        let total = i64::from(self.duration?) * i64::from(self.episodes.unwrap_or(1));
        (total > 0).then_some(total)
    }

    /// Строка фактов: жанры, год, объём, оценка — только то, что известно.
    fn line(&self, with_year: bool) -> String {
        let mut parts: Vec<String> = self.event.label().into_iter().collect();
        if !self.genres.is_empty() {
            parts.push(self.genres.join(", "));
        }
        if let Some(year) = self.year.filter(|_| with_year) {
            parts.push(year.to_string());
        }
        match (self.kind.as_deref(), self.episodes) {
            (Some("movie"), _) => parts.push("фильм".into()),
            (_, Some(n)) if n > 1 => parts.push(format!(
                "{n} {}",
                plural(n.into(), "серия", "серии", "серий")
            )),
            _ => {}
        }
        if let Some(total) = self.minutes() {
            parts.push(format!("≈ {}", duration(total)));
        }
        if let Some(score) = self.score.filter(|s| *s > 0.0) {
            parts.push(format!("оценка {score:.1}").replace('.', ","));
        }
        parts.join(" · ")
    }
}

pub(super) fn plural(
    n: i64,
    one: &'static str,
    few: &'static str,
    many: &'static str,
) -> &'static str {
    match (n % 100, n % 10) {
        (11..=14, _) => many,
        (_, 1) => one,
        (_, 2..=4) => few,
        _ => many,
    }
}

fn duration(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} мин"),
        (h, 0) => format!("{h} ч"),
        (h, m) => format!("{h} ч {m} мин"),
    }
}

pub(super) fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Жанры всех тайтлов без повторов, через запятую.
pub(super) fn genres(titles: &[Title]) -> String {
    let all: std::collections::BTreeSet<&str> = titles
        .iter()
        .flat_map(|t| t.genres.iter().map(String::as_str))
        .collect();
    all.into_iter().collect::<Vec<_>>().join(", ")
}

/// Снимок для очереди: описание укорачиваем сразу, чтобы не хранить его целиком.
pub(super) fn snapshot(theme: Option<&str>, mut titles: Vec<Title>) -> Option<rubric::Snapshot> {
    for t in &mut titles {
        t.about = t
            .about
            .take()
            .map(|a| excerpt::sentences(&a, ABOUT))
            .filter(|a| !a.is_empty());
    }
    (!titles.is_empty()).then(|| {
        rubric::Snapshot::new(
            titles.iter().map(|t| t.id).collect(),
            serde_json::json!(Facts {
                theme: theme.map(str::to_owned),
                titles,
            }),
        )
    })
}

/// Обложка рубрики: заголовок в две строки, постеры тайтлов, подпись под ними и маскот.
pub(super) async fn cover(
    bin: &str,
    author: Mascot,
    headline: [&str; 2],
    label: &str,
    titles: &[Title],
) -> anyhow::Result<Vec<u8>> {
    let data = posters::frames(titles.iter().map(|t| t.poster.as_deref())).await;
    let args = ["--rubric", author.name(), headline[0], headline[1], label];
    crate::services::channel_runtime::cover(bin, &args, &data).await
}

/// Пост рубрики: заголовок, реплика, черта, тайтлы, пометка и подпись маскота — та же раскладка, что у утреннего выпуска.
pub(super) struct Post<'a> {
    pub headline: &'a str,
    pub remark: &'a str,
    pub titles: &'a [Title],
    pub with_year: bool,
    pub note: &'a str,
    pub author: Mascot,
    pub site: Option<&'a str>,
}

impl Post<'_> {
    /// Простой текст для истории и Rich Markdown для Telegram.
    pub fn render(&self) -> (String, String) {
        let mut plain = format!("{}\n{}", self.headline, self.remark);
        let mut rich = format!(
            "![](tg://photo?id=cover)\n\n**{}**\n\n{}\n\n---",
            escape(self.headline),
            escape(self.remark)
        );
        for t in self.titles {
            let (p, r) = t.block(self.site, self.with_year);
            plain.push_str(&format!("\n\n{p}"));
            rich.push_str(&format!("\n\n{r}"));
        }
        if !self.note.is_empty() {
            plain.push_str(&format!("\n\n{}", self.note));
            rich.push_str(&format!("\n\n{}", escape(self.note)));
        }
        let (sign, table) = signature(self.author);
        plain.push_str(&format!("\n\n{sign}"));
        rich.push_str(&format!("\n\n{table}"));
        (plain, rich)
    }
}

/// Сверка поста с прикреплённым тайтлом или без него: снимается, только если тайтл скрыли.
pub(super) async fn still_visible(
    conn: &mut PgConnection,
    id: i64,
) -> Result<rubric::Check, sqlx::Error> {
    let ids = Facts::load(conn, id).await?.ids();
    let visible: i64 = sqlx::query_scalar(concat!(
        "select count(*) from catalog.titles t where t.id=any($1) and ",
        visible!("t")
    ))
    .bind(&ids)
    .fetch_one(conn)
    .await?;
    Ok(if visible == ids.len() as i64 {
        rubric::Check::Valid
    } else {
        rubric::Check::Invalid
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn title(name: &str) -> Title {
        Title {
            id: 1,
            name: name.into(),
            orig: "Steins;Gate".into(),
            episodes: Some(12),
            duration: Some(23),
            poster: None,
            score: Some(8.44),
            year: Some(2011),
            kind: Some("tv".into()),
            about: Some("Учёный шлёт письма в прошлое.".into()),
            genres: vec!["Драма".into(), "Фантастика".into()],
            example: false,
            event: Event::default(),
        }
    }

    #[test]
    fn an_event_opens_the_line_and_a_moved_one_is_dropped() {
        let mut t = title("Т");
        t.event = Event {
            day: NaiveDate::from_ymd_opt(2026, 12, 22),
            premiere: true,
        };
        assert!(
            t.line(false)
                .starts_with("Премьера во вторник, 22 декабря · Драма")
        );
        t.event.premiere = false;
        assert!(t.line(false).starts_with("Финал во вторник"));
    }

    #[test]
    fn the_snapshot_keeps_its_theme_when_a_title_is_lost() {
        let mut second = title("Второй");
        second.id = 2;
        let raw = snapshot(Some("think"), vec![title("Первый"), second])
            .unwrap()
            .facts;
        let rubric::Check::Shrunk { facts, lost } = Facts::read(&raw).unwrap().keep(|t| t.id == 2)
        else {
            panic!("a title must be lost");
        };
        assert_eq!(lost, [(1, "Первый".to_owned())]);
        let left = Facts::read(&facts).unwrap();
        assert_eq!(
            (left.theme.as_deref(), left.ids()),
            (Some("think"), vec![2])
        );
        // список без темы — снимок до миграции 0064
        let old = serde_json::json!([{"id":7,"name":"Т","episodes":3,"duration":24,"poster":null}]);
        assert_eq!(Facts::read(&old).unwrap().ids(), [7]);
    }

    #[test]
    fn the_post_links_titles_and_escapes_data() {
        let titles = [title("А *[ссылка](url)\n|")];
        let post = |site| Post {
            headline: "Заголовок",
            remark: "Ещё одна?",
            titles: &titles,
            with_year: true,
            note: "Пометка.",
            author: Mascot::Aya,
            site,
        };
        let (plain, rich) = post(Some("https://site.example")).render();
        assert!(
            plain.contains(
                "Драма, Фантастика · 2011 · 12 серий · ≈ 4 ч 36 мин · оценка 8,4\nУчёный шлёт"
            ),
            "{plain}"
        );
        assert!(
            rich.contains(
                r"**[А \*\[ссылка\]\(url\) \|](https://site.example/anime/1-steins-gate)**"
            ),
            "{rich}"
        );
        assert!(rich.contains("**Заголовок**\n\nЕщё одна?\n\n---"));
        assert!(rich.ends_with("Пометка.\n\n| 💜 Ая |\n|:---|"), "{rich}");
        assert!(!post(None).render().1.contains("https://"));
    }

    #[test]
    fn unknown_facts_are_left_out() {
        let mut t = title("Т");
        (t.duration, t.score, t.genres, t.episodes) = (None, None, vec![], Some(2));
        assert_eq!(t.line(false), "2 серии");
        t.kind = Some("movie".into());
        (t.duration, t.episodes) = (Some(120), Some(1));
        assert_eq!(t.line(false), "фильм · ≈ 2 ч");
        // снимок, сохранённый до новых полей, по-прежнему читается
        let old: Title =
            serde_json::from_str(r#"{"id":1,"name":"Т","episodes":3,"duration":24,"poster":null}"#)
                .unwrap();
        assert_eq!(old.line(true), "3 серии · ≈ 1 ч 12 мин");
    }

    #[test]
    fn numerals_agree_with_nouns() {
        for (n, word) in [
            (1, "серия"),
            (3, "серии"),
            (11, "серий"),
            (21, "серия"),
            (112, "серий"),
            (25, "серий"),
        ] {
            assert_eq!(plural(n, "серия", "серии", "серий"), word, "{n}");
        }
    }
}
