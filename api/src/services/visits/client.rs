//! Чем человек открыл сайт: устройство, браузер, система, страна. Саму строку браузера не храним: по ней узнают конкретный компьютер.
use axum::http::HeaderMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub device: &'static str,
    pub browser: &'static str,
    pub os: &'static str,
    pub country: Option<String>,
}

/// Приметы роботов и программ. Точного списка не бывает, поэтому ловим только тех, кто называет себя сам.
const ROBOTS: [&str; 21] = [
    "inspectiontool",
    "googleother",
    "bot",
    "crawl",
    "spider",
    "slurp",
    "headless",
    "preview",
    "lighthouse",
    "facebookexternalhit",
    "whatsapp",
    "python",
    "curl",
    "wget",
    "java/",
    "go-http",
    "axios",
    "node-fetch",
    "okhttp",
    "monitor",
    "scanner",
];

/// Порядок важен: Яндекс, Edge и Opera называют себя ещё и Chrome, а Chrome — Safari.
const BROWSERS: [(&str, &str); 12] = [
    ("yabrowser", "Yandex"),
    ("edg", "Edge"),
    ("opr/", "Opera"),
    ("opera", "Opera"),
    ("samsungbrowser", "Samsung"),
    ("vivaldi", "Vivaldi"),
    ("firefox", "Firefox"),
    ("fxios", "Firefox"),
    ("crios", "Chrome"),
    ("chrome", "Chrome"),
    ("chromium", "Chrome"),
    ("safari", "Safari"),
];

/// Android называет себя Linux, а iPhone — Mac OS X.
const SYSTEMS: [(&str, &str); 8] = [
    ("windows", "Windows"),
    ("android", "Android"),
    ("iphone", "iOS"),
    ("ipad", "iOS"),
    ("cros", "ChromeOS"),
    ("mac os", "macOS"),
    ("macintosh", "macOS"),
    ("linux", "Linux"),
];

fn find(agent: &str, table: &[(&str, &'static str)]) -> &'static str {
    table
        .iter()
        .find(|(mark, _)| agent.contains(mark))
        .map_or("other", |(_, name)| name)
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}

/// `None` — робот: его посещения не считаем.
pub fn client(headers: &HeaderMap) -> Option<Client> {
    let agent = text(headers, "user-agent").to_lowercase();
    if agent.is_empty() || ROBOTS.iter().any(|r| agent.contains(r)) {
        return None;
    }
    let tablet = agent.contains("ipad")
        || agent.contains("tablet")
        || (agent.contains("android") && !agent.contains("mobile"));
    let device = if tablet {
        "tablet"
    } else if agent.contains("mobi") {
        "phone"
    } else {
        "desktop"
    };
    // Brave прячется за Chrome, но называет себя в подсказках браузера
    let browser = if text(headers, "sec-ch-ua").contains("\"Brave\"") {
        "Brave"
    } else {
        find(&agent, &BROWSERS)
    };
    Some(Client {
        device,
        browser,
        os: find(&agent, &SYSTEMS),
        country: country(headers),
    })
}

/// Страну определяет Cloudflare. `XX` — не знает, `T1` — Tor.
fn country(headers: &HeaderMap) -> Option<String> {
    let code = text(headers, "cf-ipcountry");
    let known = code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()) && code != "XX";
    known.then(|| code.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(k, v)| (k.parse().unwrap(), v.parse().unwrap()))
            .collect()
    }

    #[test]
    fn browsers_that_pretend_to_be_chrome_are_told_apart() {
        const CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";
        const YANDEX: &str = "Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 Chrome/142.0.0.0 YaBrowser/25.10 Mobile Safari/537.36";
        const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) AppleWebKit/605.1.15 Version/19.0 Mobile/15E148 Safari/604.1";
        const TABLET: &str = "Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 Chrome/142.0.0.0 Safari/537.36";
        const MAC: &str =
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:146.0) Gecko/20100101 Firefox/146.0";
        for (agent, device, browser, os) in [
            (CHROME, "desktop", "Chrome", "Windows"),
            (YANDEX, "phone", "Yandex", "Android"),
            (IPHONE, "phone", "Safari", "iOS"),
            (TABLET, "tablet", "Chrome", "Android"),
            (MAC, "desktop", "Firefox", "macOS"),
        ] {
            let c = client(&headers(&[("user-agent", agent)])).unwrap();
            assert_eq!((c.device, c.browser, c.os), (device, browser, os));
        }
        let brave = headers(&[
            ("user-agent", CHROME),
            ("sec-ch-ua", "\"Brave\";v=\"143\", \"Chromium\";v=\"143\""),
        ]);
        assert_eq!(client(&brave).unwrap().browser, "Brave");
    }

    #[test]
    fn robots_and_silent_programs_are_not_visitors() {
        for agent in [
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
            "Mozilla/5.0 (compatible; Google-InspectionTool/1.0;)",
            "TelegramBot (like TwitterBot)",
            "curl/8.5.0",
            "Mozilla/5.0 (X11; Linux x86_64) HeadlessChrome/143.0.0.0 Safari/537.36",
        ] {
            assert_eq!(client(&headers(&[("user-agent", agent)])), None, "{agent}");
        }
        assert_eq!(client(&headers(&[])), None);
    }

    #[test]
    fn the_country_is_taken_only_when_it_is_known() {
        let of = |code: &str| country(&headers(&[("cf-ipcountry", code)]));
        assert_eq!(of("RU").as_deref(), Some("RU"));
        for bad in ["XX", "T1", "ru", "RUS", ""] {
            assert_eq!(of(bad), None, "{bad}");
        }
    }
}
