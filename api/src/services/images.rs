//! Картинки источников каталога (постеры, кадры): только с известных CDN, без переходов на другие адреса и без ключей API.
use std::time::Duration;

/// Столько же принимает `digest-cover` (`digestcover.PosterLimit`).
const LIMIT: usize = 5 * 1024 * 1024;

pub fn client(timeout: Duration) -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(timeout)
        .build()
}

fn known(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && (["shikimori.one", "shikimori.io", "shikiimg.com"]
            .iter()
            .any(|h| {
                host.strip_suffix(h)
                    .is_some_and(|p| p.is_empty() || p.ends_with('.'))
            })
            || matches!(host, "s4.anilist.co" | "anilibria.top"))
}

/// Картинка по адресу из каталога; `None` — адрес чужой, картинки нет или она слишком большая.
pub async fn fetch(client: reqwest::Client, src: String) -> Option<Vec<u8>> {
    fetch_from(client, src, None).await
}

/// То же, но доверяем ещё и адресу самого источника из настроек (`base`): картинки лежат рядом с его API.
pub async fn fetch_from(
    client: reqwest::Client,
    src: String,
    base: Option<&str>,
) -> Option<Vec<u8>> {
    let own = base.and_then(|b| reqwest::Url::parse(b).ok());
    let url = reqwest::Url::parse(&src)
        .ok()
        .filter(|u| known(u) || own.as_ref().is_some_and(|o| o.origin() == u.origin()))?;
    let mut response = client.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if data.len() + chunk.len() > LIMIT {
            return None;
        }
        data.extend_from_slice(&chunk);
    }
    (!data.is_empty()).then_some(data)
}

#[cfg(test)]
mod tests {
    use super::known;

    #[test]
    fn only_known_https_hosts_are_fetched() {
        let ok = |s: &str| known(&reqwest::Url::parse(s).unwrap());
        assert!(ok("https://shikimori.one/uploads/poster/1.jpg"));
        assert!(ok("https://desu.shikimori.io/a.webp"));
        // постеры и кадры Shikimori отдаёт с отдельного домена
        assert!(ok("https://img.shikiimg.com/uploads/poster/1.webp"));
        assert!(ok("https://anilibria.top/a.jpg"));
        for bad in [
            "http://shikimori.one/a.jpg",
            "https://evilshikimori.one/a.jpg",
            "https://shikimori.one:8443/a.jpg",
            "https://user:pw@shikimori.one/a.jpg",
            "https://shikimori.one.example/a.jpg",
            "https://evilshikiimg.com/a.jpg",
            "https://127.0.0.1/a.jpg",
        ] {
            assert!(!ok(bad), "{bad}");
        }
    }
}
