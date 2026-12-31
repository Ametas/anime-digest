//! «Свой пост»: владелец пишет готовый текст или заметки, которые модель пересказывает голосом маскота. Обложка, подпись и модерация — общие.
//! Закрывает рубрики, для которых нет проверенного источника фактов: особенности тайтлов, разборы и новости.
use super::ChannelRules;
use super::{
    card::{DIVIDER, Site},
    preparation::{Edition, Job},
    prose::{self, MARKS},
    rubric::Snapshot,
    titles::{Facts, Title, editorial_title_cols},
    *,
};
use crate::services::channel_role;
use crate::services::channel_voice::{Essay, Memory, RETELL, escape, signature};

/// Раздел: заголовок обложки.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoteSection {
    Details,
    Microscope,
    News,
    Other,
}

impl NoteSection {
    pub(super) fn cover(self, channel: EditorialChannel) -> [&'static str; 2] {
        let manga = channel == EditorialChannel::Manga;
        match self {
            Self::Details => ["Особенности", "тайтлов"],
            Self::Microscope => [if manga { "Манга" } else { "Аниме" }, "под микроскопом"],
            Self::News => ["Новости", if manga { "манги" } else { "аниме" }],
            Self::Other => ["Заметка", "редакции"],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialNote {
    /// В какой канал.
    #[serde(default)]
    pub channel: EditorialChannel,
    pub section: NoteSection,
    pub headline: String,
    /// Готовый текст с разметкой Telegram или, если `voice`, заметки с фактами.
    pub text: String,
    /// Первоисточник: `https://…`.
    pub source: Option<String>,
    /// Тайтл каталога: постер на обложку и ссылка на страницу.
    pub title_id: Option<i64>,
    /// Пересказать голосом маскота выбранной в настройках моделью. Без модели выходит исходный текст.
    pub voice: bool,
    pub author: Option<String>,
    pub test: bool,
}

/// Снимок в `editorial_posts.facts`. Тайтл лежит в `titles`, как у остальных рубрик.
#[derive(Serialize, Deserialize)]
struct Draft {
    section: NoteSection,
    headline: String,
    text: String,
    source: Option<String>,
    voice: bool,
}

const TEXT: usize = 3000;

impl EditorialNote {
    fn validate(&self) -> Result<(), ApiError> {
        let printable = |s: &str| !s.chars().any(|c| c.is_control() && c != '\n' && c != '\t');
        let headline = self.headline.trim().chars().count();
        let text = self.text.trim().chars().count();
        let ok = (3..=120).contains(&headline)
            && !self.headline.contains('\n')
            && (20..=TEXT).contains(&text)
            && printable(&self.headline)
            && printable(&self.text)
            // служебные ссылки Telegram: вложения и упоминания по id
            && !self.text.to_lowercase().contains("tg://")
            && self.source.as_deref().is_none_or(|s| source(s).is_some())
            && self
                .author
                .as_deref()
                .is_none_or(|a| Mascot::from_name(a).is_some());
        ok.then_some(())
            .ok_or_else(|| ApiError::invalid("invalid editorial note"))
    }

    async fn snapshot(&self, conn: &mut PgConnection) -> Result<Snapshot, ApiError> {
        let mut titles: Vec<Title> = Vec::new();
        if let Some(id) = self.title_id {
            titles = sqlx::query_as(concat!(
                "select ",
                editorial_title_cols!(),
                " from catalog.titles t where t.id=$1 and t.media_type=$2 and ",
                visible_any!("t")
            ))
            .bind(id)
            .bind(self.channel)
            .fetch_all(conn)
            .await?;
            if titles.is_empty() {
                return Err(ApiError::invalid("unknown title"));
            }
            // описание тайтла рядом с текстом владельца лишнее
            titles.iter_mut().for_each(|t| t.about = None);
        }
        let mut facts = serde_json::json!(Draft {
            section: self.section,
            headline: self.headline.trim().into(),
            text: self.text.trim().into(),
            source: self.source.clone(),
            voice: self.voice,
        });
        facts["titles"] = serde_json::json!(titles);
        // тайтл не занимаем: о нём можно писать сколько угодно
        Ok(Snapshot::new(vec![], facts))
    }
}

/// Адрес первоисточника и имя сайта для подписи.
fn source(raw: &str) -> Option<(String, String)> {
    let url = reqwest::Url::parse(raw.trim())
        .ok()
        .filter(|u| u.scheme() == "https" && raw.len() <= 500)?;
    let host = url.domain()?.trim_start_matches("www.").to_owned();
    // скобки закрыли бы ссылку в разметке раньше времени
    let link = url.as_str().replace('(', "%28").replace(')', "%29");
    Some((link, host))
}

/// Ставит свой пост в очередь: тест — в тестовую тему, иначе черновик на модерацию за сегодня.
pub async fn submit(
    db: &PgPool,
    actor: &str,
    body: EditorialNote,
    channels: Channels,
) -> Result<(), ApiError> {
    body.validate()?;
    let channel = channels.of(body.channel);
    let rubric = body.channel.note();
    if !body.test && channel.is_none() {
        return Err(ApiError::invalid("live editions require a channel"));
    }
    let day = (Utc::now() + chrono::Duration::hours(3)).date_naive();
    let mut tx = db.begin().await?;
    let mut settings = lock_settings(&mut tx, rubric).await?;
    if body.author.is_some() {
        settings.author = body.author.clone();
    }
    let snapshot = body.snapshot(&mut tx).await?;
    let target = channel
        .filter(|_| !body.test)
        .map_or(Target::Preview, Target::Live);
    let id = insert(&mut tx, rubric, day, target, snapshot, &settings)
        .await?
        .ok_or_else(|| ApiError::Conflict("cannot create the edition".into()))?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.note",
        "post",
        &id.to_string(),
        None,
        Some(serde_json::json!({"section":body.section,"test":body.test,"voice":body.voice})),
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Переписывать есть что, только если текст пересказывает модель.
pub(super) fn retold(facts: &serde_json::Value) -> bool {
    facts["voice"].as_bool().unwrap_or(false)
}

pub(super) async fn prepare(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<Site<'_>>,
    job: &Job,
) -> anyhow::Result<Edition> {
    let draft = Draft::deserialize(&job.facts)?;
    let titles = Facts::read(&job.facts)?.titles;
    let author = job.mascot()?;
    let told = async {
        if !draft.voice {
            return None;
        }
        let (llm, model) = job.model(db, llm).await?;
        Essay {
            author,
            wishes: &job.prompt,
            task: &job
                .rubric
                .channel()
                .task(&format!("{}{RETELL}{MARKS}", channel_role::tells(author))),
            facts: &format!("Заметки редактора:\n{}", draft.text),
            note: &job.note,
            // владелец пишет сам: коллег в его пост не зовём
            memory: Memory {
                echo: None,
                today: job.day,
                colleague: None,
            },
        }
        .write(&llm, &model, |_| true)
        .await
    };
    let cover = titles::cover(
        bin,
        job,
        draft.section.cover(job.rubric.channel()),
        &draft.headline,
        &titles,
    );
    let (cover, told) = tokio::join!(cover, told);
    let (plain, rich) = render(&draft, told.as_deref(), titles.first(), author, site);
    Ok(Edition {
        cover: Some(cover?),
        plain,
        rich,
        generated: told.is_some(),
        remark: None,
        essay: None,
        facts: None,
    })
}

fn render(
    draft: &Draft,
    told: Option<&str>,
    title: Option<&Title>,
    author: Mascot,
    site: Option<Site<'_>>,
) -> (String, String) {
    // Текст владельца уходит с его разметкой, ответ модели размечен частями.
    let (text, body) = match told {
        Some(told) => prose::render(told),
        None => (draft.text.clone(), draft.text.clone()),
    };
    let mut plain = format!("{}\n\n{text}", draft.headline);
    let mut rich = format!(
        "![](tg://photo?id=cover)\n\n**{}**\n\n{body}",
        escape(&draft.headline)
    );
    if let Some(title) = title {
        let (p, r) = title.card(site, true);
        plain.push_str(&format!("\n\n{p}"));
        rich.push_str(&format!("{DIVIDER}{r}"));
    }
    if let Some((link, host)) = draft.source.as_deref().and_then(source) {
        plain.push_str(&format!("\n\nИсточник: {link}"));
        rich.push_str(&format!("\n\nИсточник: [{}]({link})", escape(&host)));
    }
    let (sign, table) = signature(author);
    plain.push_str(&format!("\n\n{sign}"));
    rich.push_str(&format!("\n\n{table}"));
    (plain, rich)
}

#[cfg(test)]
mod tests {
    use super::{super::titles::tests::title, *};

    fn note() -> EditorialNote {
        EditorialNote {
            channel: EditorialChannel::Anime,
            section: NoteSection::Details,
            headline: "Почему *это* работает".into(),
            text: "Первый **абзац** с фактом.\n\nВторой абзац.".into(),
            source: Some("https://www.example.org/a_(b)".into()),
            title_id: None,
            voice: false,
            author: None,
            test: true,
        }
    }

    #[test]
    fn broken_input_is_refused() {
        assert!(note().validate().is_ok());
        let cases: [fn(&mut EditorialNote); 7] = [
            |n| n.headline = "  ".into(),
            |n| n.headline = "Две\nстроки".into(),
            |n| n.text = "коротко".into(),
            |n| n.text = "а".repeat(TEXT + 1),
            |n| n.text = "Вложение ![](TG://photo?id=cover) внутри".into(),
            |n| n.source = Some("http://example.org".into()),
            |n| n.author = Some("Никто".into()),
        ];
        for (i, spoil) in cases.into_iter().enumerate() {
            let mut n = note();
            spoil(&mut n);
            assert!(n.validate().is_err(), "{i}");
        }
    }

    #[test]
    fn the_owner_keeps_markup_and_the_model_does_not() {
        let n = note();
        let draft = Draft {
            section: n.section,
            headline: n.headline,
            text: n.text,
            source: n.source,
            voice: false,
        };
        let t = title("Тайтл");
        let (plain, rich) = render(
            &draft,
            None,
            Some(&t),
            Mascot::Rei,
            Some(Site {
                base: "https://site.example",
                app: None,
                rubric: "news",
            }),
        );
        assert!(rich.contains(r"**Почему \*это\* работает**"), "{rich}");
        assert!(rich.contains("Первый **абзац** с фактом.\n\nВторой абзац."));
        assert!(rich.contains("---\n\n<table bordered><tr><td colspan=\"3\" align=\"center\"><b><a href=\"https://site.example/anime/1-steins-gate?from=channel-news\">Тайтл</a></b>"));
        assert!(rich.contains("Источник: [example.org](https://www.example.org/a_%28b%29)"));
        assert!(rich.ends_with("| 🖊️ Рэй |\n|:---|"));
        assert!(plain.contains("Источник: https://www.example.org/"));
        let (_, rich) = render(
            &draft,
            Some("Раз [два](x).\n\nТри."),
            None,
            Mascot::Rei,
            None,
        );
        assert!(rich.contains(r"Раз \[два\]\(x\)."), "{rich}");
        assert!(rich.contains("\n\nТри.\n\nИсточник"));
    }
}
