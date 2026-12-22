//! Пост со списком тайтлов: общая сборка для всех таких рубрик. Своими остаются отбор, заголовок, пометка и задача для реплики.
use super::{
    blurbs,
    card::DIVIDER,
    preparation::{Edition, Job},
    titles::{self, Facts, Title},
    *,
};
use crate::services::channel_voice::{escape, signature};

pub(super) struct Listing<'a> {
    pub headline: &'a str,
    /// Две строки заголовка на обложке и подпись под постерами.
    pub cover: [&'a str; 2],
    pub label: &'a str,
    /// Задача для реплики и сводка подборки без названий.
    pub task: &'a str,
    pub summary: String,
    pub snapshot: Facts,
    pub with_year: bool,
    pub note: &'a str,
}

impl Listing<'_> {
    /// Обложка, реплика и описания готовятся одновременно. Описания остаются в снимке; новый автор напишет свои.
    pub async fn edition(
        self,
        db: &PgPool,
        llm: &Llm,
        bin: &str,
        site: Option<&str>,
        job: &Job,
    ) -> anyhow::Result<Edition> {
        let author = job.mascot()?;
        let Facts { theme, titles } = self.snapshot;
        let (cover, remark, titles) = tokio::join!(
            titles::cover(bin, author, self.cover, self.label, &titles),
            job.remark(db, llm, self.task, self.summary),
            blurbs::write(db, llm, job, titles.clone())
        );
        let (plain, rich) = Post {
            headline: self.headline,
            remark: remark.as_deref().unwrap_or_else(|| job.fallback(author)),
            titles: &titles,
            with_year: self.with_year,
            note: self.note,
            author,
            site,
        }
        .render();
        Ok(Edition {
            cover: Some(cover?),
            plain,
            rich,
            generated: remark.is_some(),
            remark,
            essay: None,
            facts: Some(serde_json::json!(Facts { theme, titles })),
        })
    }
}

/// Раскладка: заголовок, реплика, черта, карточки через черту, пометка и подпись маскота — как у утреннего выпуска.
struct Post<'a> {
    headline: &'a str,
    remark: &'a str,
    titles: &'a [Title],
    with_year: bool,
    note: &'a str,
    author: Mascot,
    site: Option<&'a str>,
}

impl Post<'_> {
    /// Простой текст для истории и Rich Markdown для Telegram.
    fn render(&self) -> (String, String) {
        let mut plain = format!("{}\n{}", self.headline, self.remark);
        let mut rich = format!(
            "![](tg://photo?id=cover)\n\n**{}**\n\n{}",
            escape(self.headline),
            escape(self.remark)
        );
        for t in self.titles {
            let (p, r) = t.card(self.site, self.with_year);
            plain.push_str(&format!("\n\n{p}"));
            rich.push_str(&format!("{DIVIDER}{r}"));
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
mod tests {
    use super::{super::titles::tests::title, *};

    #[test]
    fn cards_are_separated_and_the_note_and_signature_close_the_post() {
        let titles = [title("Первый"), title("Второй")];
        let post = Post {
            headline: "Заголовок",
            remark: "Ещё *одна*?",
            titles: &titles,
            with_year: false,
            note: "Пометка.",
            author: Mascot::Aya,
            site: None,
        };
        let (plain, rich) = post.render();
        assert!(
            rich.contains("**Заголовок**\n\nЕщё \\*одна\\*?\n\n---\n\n<table bordered>"),
            "{rich}"
        );
        assert_eq!(rich.matches("</table>\n\n---\n\n<table").count(), 1);
        assert!(
            rich.ends_with("</table>\n\nПометка.\n\n| 💜 Ая |\n|:---|"),
            "{rich}"
        );
        assert!(plain.contains("Первый\nДрама") && plain.ends_with("Пометка.\n\n💜 Ая"));
    }
}
