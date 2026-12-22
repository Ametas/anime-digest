//! Тайтлы в посте рубрики: колонки выборки, строка фактов и общая раскладка. Рубрики отличаются отбором, заголовком и пометкой.
use super::*;
use crate::services::{
    catalog::{excerpt, public::page, slug::slug},
    channel_voice::{escape, signature},
};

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
}

impl Title {
    /// Полное время просмотра, минут.
    pub fn minutes(&self) -> Option<i64> {
        let total = i64::from(self.duration?) * i64::from(self.episodes.unwrap_or(1));
        (total > 0).then_some(total)
    }

    /// Строка фактов: жанры, год, объём, оценка — только то, что известно.
    fn line(&self, with_year: bool) -> String {
        let mut parts = Vec::new();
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

/// Снимок для очереди: описание укорачиваем сразу, чтобы не хранить его целиком.
pub(super) fn snapshot(mut titles: Vec<Title>) -> Option<rubric::Snapshot> {
    for t in &mut titles {
        t.about = t
            .about
            .take()
            .map(|a| excerpt::sentences(&a, ABOUT))
            .filter(|a| !a.is_empty());
    }
    (!titles.is_empty()).then(|| rubric::Snapshot {
        ids: titles.iter().map(|t| t.id).collect(),
        facts: serde_json::json!(titles),
    })
}

/// Сверка снимка: `ok` — тайтлы, факты которых по-прежнему верны.
pub(super) async fn recheck(
    conn: &mut PgConnection,
    id: i64,
    ok: &[i64],
) -> Result<rubric::Check, sqlx::Error> {
    let facts: serde_json::Value =
        sqlx::query_scalar("select facts from hub.editorial_posts where id=$1")
            .bind(id)
            .fetch_one(conn)
            .await?;
    let titles = Vec::<Title>::deserialize(facts).unwrap_or_default();
    let (kept, lost): (Vec<_>, Vec<_>) = titles.into_iter().partition(|t| ok.contains(&t.id));
    Ok(if kept.is_empty() {
        rubric::Check::Invalid
    } else if lost.is_empty() {
        rubric::Check::Valid
    } else {
        rubric::Check::Shrunk {
            facts: serde_json::json!(kept),
            lost: lost.into_iter().map(|t| (t.id, t.name)).collect(),
        }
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
            let name = excerpt::cut(&t.name, 140);
            let line = t.line(self.with_year);
            let title = match self.site {
                Some(site) => {
                    format!(
                        "[{}]({site}{})",
                        escape(&name),
                        page::path(t.id, &slug(&t.orig))
                    )
                }
                None => escape(&name),
            };
            plain.push_str(&format!("\n\n{name}"));
            rich.push_str(&format!("\n\n**{title}**"));
            for text in [Some(line.as_str()), t.about.as_deref()]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
            {
                plain.push_str(&format!("\n{text}"));
                rich.push_str(&format!("  \n{}", escape(text)));
            }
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
        }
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
