//! Статьи Википедии как источник фактов. Читаем через API, по одной за раз: нам нужно несколько статей в день.
//! Правила: https://www.mediawiki.org/wiki/Wikimedia_APIs/Rate_limits — в `User-Agent` нужен контакт, им служит адрес сайта.
use std::time::Duration;

/// Сколько текста показываем модели: статья почти всегда помещается целиком, список серий на сотню страниц — нет.
const LIMIT: usize = 60_000;

pub struct Wikipedia {
    http: reqwest::Client,
    /// Замена `https://{язык}.wikipedia.org` в тестах.
    base: Option<String>,
    /// Пауза перед каждым запросом: представившимся клиентам Wikimedia даёт сотни запросов в минуту, безымянным — десять.
    pace: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Article {
    pub url: String,
    sections: Vec<Section>,
}

/// Кусок статьи между соседними заголовками любого уровня.
#[derive(Debug, Clone, PartialEq)]
struct Section {
    /// Заголовки строчными буквами, от верхнего уровня к своему; у вступления пусто.
    path: Vec<String>,
    /// Текст; подраздел начинается со своего заголовка.
    body: String,
}

/// Плашки о плохих источниках: такую статью не берём.
const DOUBTFUL: &str = "Template:Multiple issues|Template:More citations needed|Template:Unreferenced|Template:Original research|\
Template:Disputed|Template:Hoax|Шаблон:Нет источников|Шаблон:Плохие источники|Шаблон:Мало источников|Шаблон:Достоверность под сомнением";

impl Wikipedia {
    /// `site` — публичный адрес сайта: контакт для Wikimedia. Без него действует жёсткий предел для неизвестных клиентов.
    pub fn new(site: Option<&str>, base: Option<String>) -> reqwest::Result<Self> {
        let agent = match site {
            Some(site) => format!("AnimeDigestBot/1.0 ({site})"),
            None => "AnimeDigestBot/1.0".to_owned(),
        };
        let pace = match (&base, site) {
            (Some(_), _) => Duration::ZERO,
            (None, Some(_)) => Duration::from_secs(1),
            (None, None) => Duration::from_millis(6500),
        };
        Ok(Self {
            pace,
            http: reqwest::Client::builder()
                .user_agent(agent)
                .timeout(Duration::from_secs(20))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            base,
        })
    }

    /// Статья по адресу вида `https://en.wikipedia.org/wiki/…`; другие языки и сайты не читаем.
    pub(super) async fn by_url(&self, url: &str) -> anyhow::Result<Option<Article>> {
        match parse_url(url) {
            Some((lang, title)) => self.article(lang, &title).await,
            None => Ok(None),
        }
    }

    /// `None` — статьи нет, это страница значений или у неё плохо с источниками. Ошибка — Википедия сейчас не отвечает.
    pub(super) async fn article(&self, lang: &str, title: &str) -> anyhow::Result<Option<Article>> {
        tokio::time::sleep(self.pace).await;
        let host = format!("https://{lang}.wikipedia.org");
        let base = self.base.as_deref().unwrap_or(&host);
        let response = self
            .http
            .get(format!("{base}/w/api.php"))
            .query(&[
                ("action", "query"),
                ("format", "json"),
                ("formatversion", "2"),
                ("redirects", "1"),
                ("prop", "extracts|templates|pageprops|info"),
                ("inprop", "url"),
                ("explaintext", "1"),
                ("exsectionformat", "wiki"),
                ("ppprop", "disambiguation"),
                ("tltemplates", DOUBTFUL),
                ("tllimit", "20"),
                ("maxlag", "5"),
                ("titles", title),
            ])
            .send()
            .await?
            .error_for_status()?;
        let json: serde_json::Value = response.json().await?;
        if let Some(code) = json["error"]["code"].as_str() {
            anyhow::bail!("wikipedia: {code}");
        }
        Ok(parse_page(&json["query"]["pages"][0], &host))
    }
}

fn parse_url(url: &str) -> Option<(&'static str, String)> {
    let url = reqwest::Url::parse(url).ok()?;
    let lang = match url.host_str()? {
        "en.wikipedia.org" => "en",
        "ru.wikipedia.org" => "ru",
        _ => return None,
    };
    let title = url.path().strip_prefix("/wiki/")?;
    let title = percent_encoding::percent_decode_str(title)
        .decode_utf8()
        .ok()?
        .replace('_', " ");
    (!title.is_empty() && !title.contains('|')).then_some((lang, title))
}

fn parse_page(page: &serde_json::Value, host: &str) -> Option<Article> {
    if page["missing"].as_bool() == Some(true)
        || page["pageprops"].get("disambiguation").is_some()
        || page["templates"].as_array().is_some_and(|t| !t.is_empty())
    {
        return None;
    }
    let text = page["extract"].as_str().filter(|t| !t.trim().is_empty())?;
    let url = page["canonicalurl"]
        .as_str()
        .filter(|u| u.starts_with("https://"))
        .unwrap_or(host);
    Some(Article {
        url: url.to_owned(),
        sections: sections(text),
    })
}

/// Уровень и текст заголовка: `=== Conception ===` — (3, «Conception»).
fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim();
    let level = line.chars().take_while(|c| *c == '=').count();
    let title = line.get(level..line.len().checked_sub(level)?)?;
    let same = line.ends_with(&"=".repeat(level)) && !title.contains('=');
    ((2..=6).contains(&level) && same && !title.trim().is_empty()).then_some((level, title.trim()))
}

/// Режет текст по всем заголовкам: раздел о создании часто лежит внутри «Media» или «Anime».
fn sections(text: &str) -> Vec<Section> {
    let mut path: Vec<(usize, String)> = vec![];
    let mut out = vec![Section {
        path: vec![],
        body: String::new(),
    }];
    for line in text.lines() {
        if let Some((level, title)) = heading(line) {
            path.retain(|(l, _)| *l < level);
            path.push((level, title.to_lowercase()));
            out.push(Section {
                path: path.iter().map(|(_, t)| t.clone()).collect(),
                body: if level > 2 {
                    format!("{title}\n")
                } else {
                    String::new()
                },
            });
        } else if let Some(section) = out.last_mut() {
            section.body.push_str(line.trim());
            section.body.push('\n');
        }
    }
    out
}

/// Разделы о том, как тайтл делали.
const PRODUCTION: &[&str] = &[
    "production",
    "development",
    "conception",
    "background",
    "creation",
    "writing",
    "design",
    "making",
    "music",
    "создани",
    "производств",
    "разработк",
    "музык",
];
/// Пересказ сюжета.
const PLOT: &[&str] = &["plot", "synopsis", "premise", "сюжет"];
/// Служебные разделы, в которых нет текста.
const SERVICE: &[&str] = &[
    "see also",
    "references",
    "external links",
    "further reading",
    "notes",
    "bibliography",
    "works cited",
    "примечания",
    "литература",
    "ссылки",
    "см. также",
];

impl Article {
    /// Статья целиком: сначала разделы о создании, чтобы длинный хвост их не вытеснил. Без пересказа сюжета (спойлеры) и служебных разделов.
    /// `None` — заготовка, выписывать нечего.
    pub fn full(&self) -> Option<String> {
        let named = |s: &Section, words: &[&str]| {
            s.path.iter().any(|t| words.iter().any(|w| t.contains(w)))
        };
        let (first, rest): (Vec<_>, Vec<_>) = self
            .sections
            .iter()
            .filter(|s| !s.path.iter().any(|t| SERVICE.contains(&t.as_str())) && !named(s, PLOT))
            .filter(|s| !s.body.trim().is_empty())
            .partition(|s| named(s, PRODUCTION));
        let text = first
            .into_iter()
            .chain(rest)
            .map(|s| s.body.trim())
            .collect::<Vec<_>>()
            .join("\n\n");
        (text.chars().count() >= 1200).then(|| text.chars().take(LIMIT).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_known_wikipedias_are_read() {
        assert_eq!(
            parse_url("https://en.wikipedia.org/wiki/Steins%3BGate_(TV_series)"),
            Some(("en", "Steins;Gate (TV series)".into()))
        );
        assert_eq!(
            parse_url("https://ru.wikipedia.org/wiki/Союз_Серокрылых"),
            Some(("ru", "Союз Серокрылых".into()))
        );
        for bad in [
            "https://ja.wikipedia.org/wiki/X",
            "https://en.wikipedia.org.example/wiki/X",
            "https://en.wikipedia.org/w/index.php?title=X",
            "https://en.wikipedia.org/wiki/A%7CB",
            "мусор",
        ] {
            assert_eq!(parse_url(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_whole_article_is_read_starting_with_production() {
        let long = "Сценарий дописывали во время показа. ".repeat(40);
        let text = format!(
            "Lead.\n\n== Plot ==\nSecret.\n=== Arcs ===\nTwist.\n== Media ==\n=== Anime ===\nEpisodes.\n==== Production ====\n{long}\n\
==== Broadcast ====\nChannel.\n\n== References ==\nList."
        );
        let page = json!({"extract": text, "canonicalurl": "https://en.wikipedia.org/wiki/X"});
        let full = parse_page(&page, "h").unwrap().full().unwrap();
        // раздел о создании найден внутри другого и стоит первым
        assert!(full.starts_with("Production\nСценарий"), "{full}");
        assert!(full.contains("Lead.") && full.contains("Channel."));
        for hidden in ["Secret", "Twist", "List."] {
            assert!(!full.contains(hidden), "{hidden}");
        }
        let short = json!({"extract": "Lead.\n== Production ==\nКоротко."});
        assert_eq!(parse_page(&short, "h").unwrap().full(), None);
    }

    #[test]
    fn missing_ambiguous_and_poorly_sourced_pages_are_skipped() {
        for page in [
            json!({"missing": true}),
            json!({"extract": "x", "pageprops": {"disambiguation": ""}}),
            json!({"extract": "x", "templates": [{"title": "Template:Multiple issues"}]}),
            json!({"extract": " "}),
        ] {
            assert_eq!(parse_page(&page, "h"), None, "{page}");
        }
    }
}
