//! Откуда пришли и что открыли. Из адресов берём только имя сайта и шаблон страницы: в пути и запросе бывает личное.
use url::Url;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origin {
    pub source: &'static str,
    pub referrer: String,
    pub tag: String,
}

const SEARCH: [&str; 11] = [
    "google",
    "yandex",
    "ya",
    "bing",
    "duckduckgo",
    "ecosia",
    "startpage",
    "yahoo",
    "baidu",
    "qwant",
    "rambler",
];
const AI: [&str; 7] = [
    "chatgpt.com",
    "openai.com",
    "perplexity.ai",
    "claude.ai",
    "gemini.google.com",
    "copilot.microsoft.com",
    "chat.deepseek.com",
];
const SOCIAL: [&str; 14] = [
    "vk.com",
    "vk.ru",
    "ok.ru",
    "youtube.com",
    "x.com",
    "t.co",
    "twitter.com",
    "facebook.com",
    "instagram.com",
    "reddit.com",
    "discord.com",
    "tiktok.com",
    "pinterest.com",
    "dzen.ru",
];
const TELEGRAM: [&str; 3] = ["t.me", "telegram.org", "org.telegram.messenger"];

/// Сайт или его поддомен.
fn within(host: &str, sites: &[&str]) -> bool {
    sites.iter().any(|s| {
        host.strip_suffix(s)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    })
}

/// Приложения поисковиков на Android: вместо адреса приходит `android-app://<имя пакета>/`.
const SEARCH_APPS: [&str; 3] = [
    "com.google.android.googlequicksearchbox",
    "ru.yandex.searchplugin",
    "com.yandex.searchapp",
];

/// `google.ru`, `www.google.com`, `yandex.kz`, `search.brave.com`: у поисковиков много доменов, сверяем предпоследнюю часть.
fn searches(host: &str) -> bool {
    let mut parts = host.rsplit('.');
    parts.next();
    let mut name = parts.next().unwrap_or_default();
    // google.co.uk, google.com.tr
    if matches!(name, "co" | "com") {
        name = parts.next().unwrap_or_default();
    }
    SEARCH.contains(&name)
        || SEARCH_APPS.contains(&host)
        || within(host, &["search.brave.com", "go.mail.ru"])
}

/// Метка из ссылки (`?from=channel-news`): короткий код без пробелов.
fn clean_tag(raw: &str) -> String {
    let tag = raw.trim().to_lowercase();
    let ok = (1..=40).contains(&tag.len())
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if ok { tag } else { String::new() }
}

/// Метка точнее адреса: Telegram обычно не сообщает, откуда перешли. `own` — имя нашего сайта, переход с него источником не считается.
pub fn origin(referrer: Option<&str>, tag: Option<&str>, own: Option<&str>) -> Origin {
    let host = referrer
        .and_then(|r| Url::parse(r).ok())
        .and_then(|u| u.host_str().map(str::to_lowercase))
        .map(|h| h.strip_prefix("www.").unwrap_or(&h).to_owned())
        .filter(|h| h.len() <= 100 && own.is_none_or(|o| !h.eq_ignore_ascii_case(o)))
        .unwrap_or_default();
    let tag = tag.map(clean_tag).unwrap_or_default();
    let source = if tag == "login" || host == "oauth.telegram.org" {
        "login"
    } else if tag == "miniapp" {
        "telegram"
    } else if tag.starts_with("channel") {
        "channel"
    } else if tag.starts_with("bot") {
        "bot"
    } else if !tag.is_empty() {
        "campaign"
    } else if host.is_empty() {
        "direct"
    } else if within(&host, &TELEGRAM) {
        "telegram"
    } else if within(&host, &AI) {
        "ai"
    } else if within(&host, &SOCIAL) {
        "social"
    } else if searches(&host) {
        "search"
    } else {
        "site"
    };
    Origin {
        source,
        referrer: host,
        tag,
    }
}

const PAGES: [&str; 16] = [
    "/",
    "/diary",
    "/schedule",
    "/recommendations",
    "/search",
    "/identify",
    "/stats",
    "/profile",
    "/friends",
    "/pro",
    "/privacy",
    "/sources",
    "/login",
    "/anime",
    "/manga",
    "/anime/schedule",
];

/// Полки каталога и персонажи: начало адреса и шаблон. Какая именно полка или какой персонаж, не храним.
const SHELVES: [(&str, &str); 7] = [
    ("/character/", "/character"),
    ("/anime/genre/", "/anime/genre"),
    ("/anime/season/", "/anime/season"),
    ("/anime/franchise/", "/anime/franchise"),
    ("/manga/genre/", "/manga/genre"),
    ("/manga/season/", "/manga/season"),
    ("/manga/franchise/", "/manga/franchise"),
];

/// Шаблон страницы и тайтл, если это страница тайтла. Неизвестный путь (и админку) не считаем.
pub fn page(path: &str) -> Option<(&'static str, Option<i64>)> {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let path = match path.trim_end_matches('/') {
        "" => "/",
        "/login.html" => "/login",
        p => p,
    };
    if let Some(page) = PAGES.iter().find(|p| **p == path) {
        return Some((page, None));
    }
    if let Some(id) = path.strip_prefix("/friends/") {
        return (!id.is_empty() && !id.contains('/')).then_some(("/friends/:id", None));
    }
    if let Some((prefix, page)) = SHELVES.iter().find(|(prefix, _)| path.starts_with(prefix)) {
        let slug = &path[prefix.len()..];
        return (!slug.is_empty() && !slug.contains('/')).then_some((*page, None));
    }
    let (page, rest) = [("/anime/:id", "/anime/"), ("/manga/:id", "/manga/")]
        .into_iter()
        .find_map(|(page, prefix)| Some((page, path.strip_prefix(prefix)?)))?;
    let id = rest.split('-').next()?;
    Some((page, Some(id.parse().ok()?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(referrer: &str, tag: &str) -> &'static str {
        origin(Some(referrer), Some(tag), Some("site.example")).source
    }

    #[test]
    fn the_source_is_told_by_the_tag_first_and_then_by_the_site() {
        for (referrer, tag, expected) in [
            ("", "", "direct"),
            ("https://site.example/diary", "", "direct"),
            ("https://www.google.co.uk/", "", "search"),
            ("https://yandex.kz/search?text=secret", "", "search"),
            ("https://ya.ru/", "", "search"),
            (
                "android-app://com.google.android.googlequicksearchbox/",
                "",
                "search",
            ),
            ("https://search.brave.com/", "", "search"),
            ("https://gemini.google.com/app", "", "ai"),
            ("https://web.telegram.org/k/", "", "telegram"),
            ("android-app://org.telegram.messenger/", "", "telegram"),
            ("https://oauth.telegram.org/auth", "", "login"),
            ("https://m.vk.com/feed", "", "social"),
            ("https://notvk.com/", "", "site"),
            ("https://web.telegram.org/", "channel-news", "channel"),
            ("", "bot-diary", "bot"),
            ("", "login", "login"),
            ("", "miniapp", "telegram"),
            ("https://forum.example/", "winter", "campaign"),
            ("not a url", "<script>", "direct"),
        ] {
            assert_eq!(source(referrer, tag), expected, "{referrer} {tag}");
        }
    }

    #[test]
    fn only_the_name_of_the_site_is_kept() {
        let o = origin(Some("https://www.forum.example/u/ivan?token=1"), None, None);
        assert_eq!(o.referrer, "forum.example");
    }

    #[test]
    fn pages_lose_everything_personal() {
        assert_eq!(page("/"), Some(("/", None)));
        assert_eq!(page("/login.html"), Some(("/login", None)));
        assert_eq!(page("/diary/?q=secret"), Some(("/diary", None)));
        assert_eq!(page("/friends/a1b2"), Some(("/friends/:id", None)));
        assert_eq!(
            page("/anime/42-steins-gate"),
            Some(("/anime/:id", Some(42)))
        );
        assert_eq!(page("/manga/7-berserk"), Some(("/manga/:id", Some(7))));
        for (shelf, expected) in [
            ("/anime", "/anime"),
            ("/manga/", "/manga"),
            ("/anime/schedule", "/anime/schedule"),
            ("/anime/season/winter-2027", "/anime/season"),
            ("/manga/genre/fantasy", "/manga/genre"),
            ("/anime/franchise/366-death-note", "/anime/franchise"),
            ("/character/71-okabe", "/character"),
        ] {
            assert_eq!(page(shelf), Some((expected, None)), "{shelf}");
        }
        for unknown in [
            "/anime/genre/a/b",
            "/admin",
            "/admin/users",
            "/anime/x",
            "/.env",
            "diary",
        ] {
            assert_eq!(page(unknown), None, "{unknown}");
        }
    }
}
