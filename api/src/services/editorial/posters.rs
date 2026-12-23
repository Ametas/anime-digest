//! Постеры для обложки рубрики. Берём только с известных CDN, без переходов на другие адреса и без ключей API.
//! Недоступный постер не мешает выпуску: обложка рисуется из остальных или только с маскотом.
use std::time::Duration;

/// Столько же принимает `digest-cover` (`digestcover.PosterLimit`).
const LIMIT: usize = 5 * 1024 * 1024;
/// Больше на обложку не помещается (`digestcover.PosterCount`).
const COUNT: usize = 5;

fn known(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && (["shikimori.one", "shikimori.io"].iter().any(|h| {
            host.strip_suffix(h)
                .is_some_and(|p| p.is_empty() || p.ends_with('.'))
        }) || matches!(host, "s4.anilist.co" | "anilibria.top"))
}

async fn fetch(client: reqwest::Client, src: String) -> Option<Vec<u8>> {
    let url = reqwest::Url::parse(&src).ok().filter(known)?;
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

/// Кадры для стандартного ввода `digest-cover`: длина (4 байта, big-endian) и картинка, в порядке тайтлов.
pub(super) async fn frames<'a>(sources: impl Iterator<Item = Option<&'a str>>) -> Vec<u8> {
    let Ok(client) = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(6))
        .build()
    else {
        return Vec::new();
    };
    let tasks: Vec<_> = sources
        .flatten()
        .take(COUNT)
        .map(|src| tokio::spawn(fetch(client.clone(), src.to_owned())))
        .collect();
    let mut out = Vec::new();
    for task in tasks {
        let Ok(Some(image)) = task.await else {
            continue;
        };
        out.extend_from_slice(&(image.len() as u32).to_be_bytes());
        out.extend(image);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::known;

    #[test]
    fn only_known_https_hosts_are_fetched() {
        let ok = |s: &str| known(&reqwest::Url::parse(s).unwrap());
        assert!(ok("https://shikimori.one/uploads/poster/1.jpg"));
        assert!(ok("https://desu.shikimori.io/a.webp"));
        assert!(ok("https://anilibria.top/a.jpg"));
        for bad in [
            "http://shikimori.one/a.jpg",
            "https://evilshikimori.one/a.jpg",
            "https://shikimori.one:8443/a.jpg",
            "https://user:pw@shikimori.one/a.jpg",
            "https://shikimori.one.example/a.jpg",
            "https://127.0.0.1/a.jpg",
        ] {
            assert!(!ok(bad), "{bad}");
        }
    }
}
