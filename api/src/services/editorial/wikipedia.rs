//! Статьи Википедии как источник фактов. Читаем через API, по одной за раз: нам нужно несколько статей в день.
//! Правила: https://www.mediawiki.org/wiki/Wikimedia_APIs/Rate_limits — в `User-Agent` нужен контакт, им служит адрес сайта.
use std::time::Duration;

/// Сколько текста показываем модели.
const LIMIT: usize = 14_000;

pub struct Wikipedia {
    http: reqwest::Client,
    /// Замена `https://{язык}.wikipedia.org` в тестах.
    base: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Article {
    pub url: String,
    /// Разделы верхнего уровня: заголовок (у вступления пустой) и текст.
    sections: Vec<(String, String)>,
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
        Ok(Self {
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

/// Режет текст по заголовкам `== … ==`; подзаголовки остаются внутри раздела.
fn sections(text: &str) -> Vec<(String, String)> {
    let mut out = vec![(String::new(), String::new())];
    for line in text.lines() {
        let title = line
            .trim()
            .strip_prefix("== ")
            .and_then(|l| l.strip_suffix(" =="));
        if let Some(title) = title {
            out.push((title.to_lowercase(), String::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push_str(line.trim_matches('=').trim());
            body.push('\n');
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
    fn collect(&self, keep: impl Fn(&str) -> bool) -> String {
        let text = self
            .sections
            .iter()
            .filter(|(title, _)| keep(title))
            .map(|(_, body)| body.trim())
            .filter(|body| !body.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        text.chars().take(LIMIT).collect()
    }

    /// Только разделы о производстве; короче полутора абзацев — считаем, что их нет.
    pub fn production(&self) -> Option<String> {
        Some(self.collect(|t| PRODUCTION.iter().any(|k| t.contains(k))))
            .filter(|t| t.chars().count() >= 600)
    }

    /// Статья целиком без служебных разделов.
    pub fn full(&self) -> Option<String> {
        Some(self.collect(|t| !SERVICE.contains(&t))).filter(|t| t.chars().count() >= 1200)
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
    fn production_is_cut_out_of_the_article() {
        let long = "Сценарий дописывали во время показа. ".repeat(30);
        let text = format!(
            "Lead.\n\n== Plot ==\nSecret.\n\n== Background and production ==\n=== Conception ===\n{long}\n\n== References ==\nList."
        );
        let page = json!({"extract": text, "canonicalurl": "https://en.wikipedia.org/wiki/X"});
        let article = parse_page(&page, "h").unwrap();
        let production = article.production().unwrap();
        assert!(production.starts_with("Conception\nСценарий") && !production.contains("Secret"));
        let full = article.full();
        assert!(
            full.as_deref()
                .is_none_or(|t| t.contains("Secret") && !t.contains("List."))
        );
        let short = json!({"extract": "Lead.\n== Production ==\nКоротко."});
        assert_eq!(parse_page(&short, "h").unwrap().production(), None);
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
