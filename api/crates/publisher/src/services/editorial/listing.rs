//! Пост со списком тайтлов: общая сборка для всех таких рубрик. Своими остаются отбор, заголовок, пометка и задача для реплики.
use super::{
    blurbs,
    card::{DIVIDER, Site},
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
        site: Option<Site<'_>>,
        job: &Job,
    ) -> anyhow::Result<Edition> {
        let author = job.mascot()?;
        let Facts { theme, titles } = self.snapshot;
        let (cover, remark, titles) = tokio::join!(
            titles::cover(bin, job, self.cover, self.label, &titles),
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
            generated: remark.is_some() || titles.iter().any(|t| t.blurb.is_some()),
            remark,
            essay: None,
            facts: Some(serde_json::json!(Facts { theme, titles })),
        })
    }
}

/// Что в посте не от модели: иначе запасной текст не отличить от написанного. `None` — всё написала модель или рубрика без списка.
pub(super) fn written(
    rubric: EditorialRubric,
    facts: &serde_json::Value,
    model: Option<&str>,
    remarked: bool,
) -> Option<String> {
    use EditorialRubric::{Binge, Focus, Hidden, MangaAfter, MangaHidden, MangaWeekend, Weekend};
    if !matches!(
        rubric,
        Binge | Focus | Hidden | Weekend | MangaAfter | MangaHidden | MangaWeekend
    ) {
        return None;
    }
    let Some(model) = model else {
        return Some(
            "⚠️ Модель для рубрики не выбрана: реплика запасная, описания из каталога.".into(),
        );
    };
    let titles = Facts::read(facts).ok()?.titles;
    let own = titles.iter().filter(|t| t.blurb.is_some()).count();
    let catalogue = titles
        .iter()
        .filter(|t| t.about.is_some() && t.blurb.is_none())
        .count();
    match (remarked, catalogue) {
        (true, 0) => None,
        (false, 0) => Some(format!(
            "⚠️ Реплика запасная: {model} не ответила или ответ не прошёл проверку."
        )),
        (true, n) => Some(format!(
            "⚠️ Описаний из каталога: {n}. Ответ {model} для них не прошёл проверку."
        )),
        (false, _) if own == 0 => Some(format!(
            "⚠️ {model} не ответила или ответ не прошёл проверку: реплика запасная, описания из каталога."
        )),
        (false, n) => Some(format!(
            "⚠️ Реплика запасная, описаний из каталога: {n}. Остальное написала {model}."
        )),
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
    site: Option<Site<'a>>,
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
    fn the_moderator_learns_what_the_model_did_not_write() {
        use EditorialRubric::{Focus, News};
        let note = |own: usize, model, remarked| {
            let mut titles = vec![title("Первый"), title("Второй")];
            for t in titles.iter_mut().take(own) {
                t.blurb = Some(blurbs::Blurb {
                    author: "Ая".into(),
                    text: "Своё.".into(),
                });
            }
            let facts = serde_json::json!(Facts {
                theme: None,
                titles
            });
            written(Focus, &facts, model, remarked).unwrap_or_default()
        };
        assert_eq!(note(2, Some("m"), true), "");
        assert!(note(0, None, false).contains("не выбрана"));
        assert!(note(0, Some("m"), false).contains("m не ответила"));
        assert!(note(2, Some("m"), false).contains("Реплика запасная: m"));
        assert!(note(1, Some("m"), true).contains("из каталога: 1."));
        assert!(note(1, Some("m"), false).contains("запасная, описаний из каталога: 1"));
        assert_eq!(written(News, &serde_json::json!({}), None, false), None);
    }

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
        assert_eq!(rich.matches("\n\n---\n\n<table").count(), 2);
        assert!(
            rich.ends_with("Учёный шлёт письма в прошлое.\n\nПометка.\n\n| 💜 Ая |\n|:---|"),
            "{rich}"
        );
        assert!(plain.contains("Первый\nДрама") && plain.ends_with("Пометка.\n\n💜 Ая"));
    }
}
