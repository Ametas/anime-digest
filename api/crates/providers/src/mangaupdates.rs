//! MangaUpdates (`https://api.mangaupdates.com/v1`): какие главы манги вышли на английском. Ни поиска для людей, ни карточек, ни обложек отсюда не берём.
//!
//! Решение владельца (25.12.2026, `docs/manga/README.md`): источник подключаем, условия приняты (`docs/sources-policy.md`, раздел 12). Они требуют назвать в User-Agent
//! приложение и как с нами связаться, поэтому без `MANGAUPDATES_CONTACT` источник не включается.
//!
//! **Лента** `releases/days` отдаёт сразу все релизы двух дней со всего сайта, поэтому опрашивать каждую мангу не нужно. Официальные и любительские переводы идут в ней вперемешку:
//! берём только релизы издателей из [`OFFICIAL`]. Номер серии — это часть адреса страницы (`/series/pb8uwds`) в базе 36.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};

use super::{
    Call, Capabilities, Gate, Provider, ProviderError, config::ProviderSettings, read_json,
};

/// Издатели, которые публикуют главы законно: номер группы на MangaUpdates, сверен по адресу сайта группы 25.12.2026. Название в ленте меняется, номер — нет.
const OFFICIAL: [i64; 20] = [
    45_251_742_061, // Viz
    49_204_242_348, // MANGA Plus
    20_977_306_229, // K Manga
    3_657_285_706,  // LINE Webtoon
    67_085_909_306, // Kodansha USA
    56_980_946_982, // Yen Press
    20_621_979_492, // Comikey
    4_290_065_293,  // Tapas
    20_199_673_456, // TappyToon
    47_244_143_696, // Lezhin
    67_707_797_807, // Manta
    10_140_796_635, // Pocket Comics
    11_282_539_598, // INKR Comics
    28_647_132_879, // Crunchyroll
    57_876_542_041, // Alpha Manga
    30_180_411_996, // Webcomics App
    11_603_388_824, // NetComics
    2_050_241_780,  // Manga Planet
    49_354_242_976, // Webnovel
    31_439_080_110, // J-Novel Club
];
/// Номер главы больше этого — ошибка ввода (и предел колонки `schedule_events.episode`).
const MAX_CHAPTER: f64 = 99_999.0;

/// Официальный релиз на английском.
#[derive(Debug, Clone, PartialEq)]
pub struct ChapterRelease {
    /// Номер серии у источника.
    pub series_id: String,
    /// Последняя глава релиза («12-13» → 13, «57b» → 57).
    pub chapter: f64,
    pub at: DateTime<Utc>,
}

/// Серия из поиска по названию.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesHit {
    pub series_id: String,
    /// Основное название и то, по которому нашлась.
    pub titles: Vec<String>,
    pub kind: String,
    pub year: Option<i32>,
}

/// Что источник пишет об экранизации серии: до каких глав дошло аниме. Заметки людей, разбирает их каталог.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnimeNotes {
    pub start: String,
    pub end: String,
    /// Последняя глава, о которой источник знает (в том числе по любительским переводам).
    pub latest_chapter: Option<i32>,
    /// Состояние дословно: сколько глав и томов вышло, у манхвы ещё и по сезонам.
    pub status: String,
}

/// Лента вышедших глав ([`Provider::chapters`]).
#[async_trait]
pub trait ChapterFeed: Send + Sync {
    /// Официальные релизы, страница `page` (1 — сегодня и вчера, дальше по два дня назад).
    async fn releases(&self, call: Call, page: u32) -> Result<Vec<ChapterRelease>, ProviderError>;

    /// Последние официальные релизы одной серии.
    async fn series_releases(
        &self,
        call: Call,
        series_id: &str,
    ) -> Result<Vec<ChapterRelease>, ProviderError>;

    /// Серии по названию.
    async fn find_series(&self, call: Call, name: &str) -> Result<Vec<SeriesHit>, ProviderError>;

    /// Экранизация серии.
    async fn anime_notes(&self, call: Call, series_id: &str) -> Result<AnimeNotes, ProviderError>;
}

pub struct MangaUpdatesProvider {
    settings: ProviderSettings,
    gate: Gate,
    http: reqwest::Client,
}

impl MangaUpdatesProvider {
    pub fn new(settings: ProviderSettings, gate: Gate) -> anyhow::Result<Self> {
        let http = super::http_client(&settings)?;
        Ok(Self {
            settings,
            gate,
            http,
        })
    }

    /// Запрос: с телом — POST (поиск), без него — GET.
    async fn call(
        &self,
        call: Call,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, ProviderError> {
        let url = format!("{}{path}", self.settings.base_url);
        let response = self
            .gate
            .execute(call.class, call.wait, || match &body {
                Some(b) => self.http.post(&url).json(b),
                None => self.http.get(&url),
            })
            .await?;
        match response.status().as_u16() {
            400 | 404 => Err(ProviderError::NotFound),
            401 | 403 => Err(ProviderError::Forbidden),
            s if !(200..300).contains(&s) => {
                let msg = format!("status {s}");
                self.gate.report_failure(&msg).await;
                Err(ProviderError::Unavailable(msg))
            }
            _ => read_json(&self.gate, response).await,
        }
    }
}

#[async_trait]
impl Provider for MangaUpdatesProvider {
    fn chapters(&self) -> Option<&dyn ChapterFeed> {
        Some(self)
    }

    fn code(&self) -> &'static str {
        "mangaupdates"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn gate(&self) -> &Gate {
        &self.gate
    }
}

#[async_trait]
impl ChapterFeed for MangaUpdatesProvider {
    async fn releases(&self, call: Call, page: u32) -> Result<Vec<ChapterRelease>, ProviderError> {
        let path = format!("/releases/days?page={}&include_metadata=true", page.max(1));
        parse_releases(&self.call(call, &path, None).await?, None)
    }

    async fn series_releases(
        &self,
        call: Call,
        series_id: &str,
    ) -> Result<Vec<ChapterRelease>, ProviderError> {
        let body = json!({"search": series_id, "search_type": "series", "orderby": "date", "asc": "desc", "per_page": 25});
        parse_releases(
            &self.call(call, "/releases/search", Some(body)).await?,
            Some(series_id),
        )
    }

    async fn find_series(&self, call: Call, name: &str) -> Result<Vec<SeriesHit>, ProviderError> {
        let body = json!({"search": name, "per_page": 10});
        parse_series(&self.call(call, "/series/search", Some(body)).await?)
    }

    async fn anime_notes(&self, call: Call, series_id: &str) -> Result<AnimeNotes, ProviderError> {
        let series = self
            .call(call, &format!("/series/{series_id}"), None)
            .await?;
        let note = |key: &str| {
            let text = series["anime"][key].as_str().unwrap_or_default();
            text.trim().to_string()
        };
        Ok(AnimeNotes {
            start: note("start"),
            end: note("end"),
            latest_chapter: series["latest_chapter"]
                .as_i64()
                .filter(|n| (1..=MAX_CHAPTER as i64).contains(n))
                .map(|n| n as i32),
            status: series["status"].as_str().unwrap_or_default().trim().into(),
        })
    }
}

/// Номер серии из ссылки на её страницу. Старые ссылки (`series.html?id=33`) источник больше не понимает — `None`.
pub fn series_id_of(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("mangaupdates.com/series/")?;
    let slug = rest.split(['/', '?', '#']).next()?;
    let id = i64::from_str_radix(slug, 36).ok().filter(|i| *i > 0)?;
    Some(id.to_string())
}

/// Страница серии по номеру: её показываем рядом с данными, этого требуют условия источника.
pub fn series_url(series_id: &str) -> Option<String> {
    let mut n: u64 = series_id.parse().ok().filter(|n| *n > 0)?;
    let mut slug = Vec::new();
    while n > 0 {
        slug.push(char::from_digit((n % 36) as u32, 36)?);
        n /= 36;
    }
    let slug: String = slug.into_iter().rev().collect();
    Some(format!("https://www.mangaupdates.com/series/{slug}"))
}

/// Последняя глава из записи релиза. Экстры, спин-оффы и «2 сезон, 3 глава» номером основной истории не являются: подходит только запись, которая начинается с числа.
fn chapter_number(label: &str) -> Option<f64> {
    let number = |s: &str| -> Option<(f64, usize)> {
        let len = s
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b'.')
            .count();
        let n: f64 = s[..len].trim_end_matches('.').parse().ok()?;
        Some((n, len))
    };
    let label = label.trim();
    let (first, len) = number(label)?;
    // «57b-58a»: после числа может стоять буква части
    let rest = label[len..].trim_start_matches(|c: char| c.is_ascii_lowercase() && c != 'v');
    let last = rest
        .strip_prefix('-')
        .and_then(|r| number(r.trim_start()))
        .map_or(first, |(n, _)| n.max(first));
    (last <= MAX_CHAPTER).then_some(last)
}

fn is_official(record: &Value) -> bool {
    record["groups"].as_array().is_some_and(|g| {
        g.iter()
            .filter_map(|g| g["group_id"].as_i64())
            .any(|id| OFFICIAL.contains(&id))
    })
}

/// Официальные релизы с понятным номером; `series` — серия, если источник в ответе её не повторяет.
fn parse_releases(
    body: &Value,
    series: Option<&str>,
) -> Result<Vec<ChapterRelease>, ProviderError> {
    let rows = body["results"]
        .as_array()
        .ok_or_else(|| ProviderError::BadResponse("mangaupdates: no results".into()))?;
    Ok(rows
        .iter()
        .filter(|r| is_official(&r["record"]))
        .filter_map(|r| {
            let id = r.pointer("/metadata/series/series_id");
            Some(ChapterRelease {
                series_id: match series {
                    Some(s) => s.to_string(),
                    None => id?.as_i64()?.to_string(),
                },
                chapter: chapter_number(r["record"]["chapter"].as_str()?)?,
                at: DateTime::from_timestamp(
                    r.pointer("/record/time_added/timestamp")?.as_i64()?,
                    0,
                )?,
            })
        })
        .collect())
}

fn parse_series(body: &Value) -> Result<Vec<SeriesHit>, ProviderError> {
    let rows = body["results"]
        .as_array()
        .ok_or_else(|| ProviderError::BadResponse("mangaupdates: no results".into()))?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let rec = &r["record"];
            let titles = [&rec["title"], &r["hit_title"]];
            Some(SeriesHit {
                series_id: rec["series_id"].as_i64()?.to_string(),
                titles: titles
                    .iter()
                    .filter_map(|t| t.as_str())
                    .map(str::to_string)
                    .collect(),
                kind: rec["type"].as_str().unwrap_or_default().to_string(),
                year: rec["year"]
                    .as_str()
                    .and_then(|y| y.get(..4))
                    .and_then(|y| y.parse().ok()),
            })
        })
        .collect())
}

/// Название для сравнения: без регистра, знаков и пробелов.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Та же ли это манга: точное название (уточнение в скобках не считается), год с точностью до одного и не новелла или додзинси. Подходит не одна серия или год
/// неизвестен — `None`: чужие главы хуже, чем никаких. На 38 мангах с известным ответом (25.12.2026) правило нашло 31 и ни разу не ошиблось.
pub fn pick_series(names: &[String], year: Option<i32>, hits: &[SeriesHit]) -> Option<String> {
    let names: Vec<String> = names
        .iter()
        .map(|n| plain(n))
        .filter(|n| !n.is_empty())
        .collect();
    let same = |t: &String| {
        let bare = t.rsplit_once(" (").filter(|(_, tail)| tail.ends_with(')'));
        names.contains(&plain(t)) || bare.is_some_and(|(b, _)| names.contains(&plain(b)))
    };
    let year = year?;
    let mut found: Vec<&str> = hits
        .iter()
        .filter(|h| !matches!(h.kind.as_str(), "Novel" | "Doujinshi" | "Artbook"))
        .filter(|h| h.year.is_some_and(|y| (y - year).abs() <= 1))
        .filter(|h| h.titles.iter().any(same))
        .map(|h| h.series_id.as_str())
        .collect();
    found.dedup();
    match found.as_slice() {
        [one] => Some(one.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_series_number_is_the_page_slug_in_base_36() {
        let id = |u| series_id_of(u);
        let one_piece = Some("55099564912".to_string());
        assert_eq!(id("https://www.mangaupdates.com/series/pb8uwds"), one_piece);
        assert_eq!(
            id("http://www.mangaupdates.com/series/pb8uwds/one-piece?x=1"),
            one_piece
        );
        assert_eq!(id("https://www.mangaupdates.com/series.html?id=33"), None);
        assert_eq!(id("https://evil.example/series/pb8uwds"), None);
        assert_eq!(
            series_url("55099564912").as_deref(),
            Some("https://www.mangaupdates.com/series/pb8uwds")
        );
        assert_eq!(series_url("x"), None);
    }

    #[test]
    fn the_chapter_is_the_last_number_of_the_main_story() {
        for (label, want) in [
            ("1202", Some(1202.0)),
            ("57.5", Some(57.5)),
            ("12-13", Some(13.0)),
            ("57b", Some(57.0)),
            ("57b-58a (end)", Some(58.0)),
            ("10 (end)", Some(10.0)),
            ("4v2", Some(4.0)),
            ("8 + Afterword", Some(8.0)),
            ("Oneshot", None),
            ("Side Story 3", None),
            ("S2 5", None),
            ("", None),
            ("20261225", None),
        ] {
            assert_eq!(chapter_number(label), want, "{label:?}");
        }
    }

    /// Живой ответ `releases/days` от 25.12.2026, сокращённый.
    #[test]
    fn only_official_releases_with_a_known_series_are_taken() {
        let row = |series: Value, chapter: &str, group: i64| {
            json!({"record": {"title": "x", "chapter": chapter, "groups": [{"name": "g", "group_id": group}],
                              "time_added": {"timestamp": 1_797_784_226}},
                   "metadata": {"series": {"series_id": series}}})
        };
        let body = json!({"results": [
            row(json!(55_099_564_912_i64), "1202", 49_204_242_348),
            row(json!(60_158_298_025_i64), "57", 3_575_725_045),
            row(json!(null), "3", 45_251_742_061),
            row(json!(5), "Oneshot", 45_251_742_061),
        ]});
        let got = parse_releases(&body, None).unwrap();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(
            (got[0].series_id.as_str(), got[0].chapter),
            ("55099564912", 1202.0)
        );
        assert_eq!(got[0].at.to_rfc3339(), "2026-12-20T16:30:26+00:00");
        // поиск по серии её номера не повторяет
        assert_eq!(parse_releases(&body, Some("7")).unwrap().len(), 2);
        assert!(parse_releases(&json!({}), None).is_err());
    }

    #[test]
    fn a_series_is_matched_only_when_there_is_no_doubt() {
        let hit = |id: &str, title: &str, kind: &str, year: i32| SeriesHit {
            series_id: id.into(),
            titles: vec![title.into()],
            kind: kind.into(),
            year: Some(year),
        };
        let names = ["Wind Breaker".to_string()];
        let hits = [
            hit("1", "Wind Breaker", "Manhwa", 2013),
            hit("2", "Wind Breaker (NII Satoru)", "Manga", 2021),
            hit("3", "Wind Heart Breaker", "Manga", 2021),
            hit("4", "Wind Breaker (Novel)", "Novel", 2021),
        ];
        assert_eq!(pick_series(&names, Some(2021), &hits).as_deref(), Some("2"));
        assert_eq!(pick_series(&names, Some(2013), &hits).as_deref(), Some("1"));
        assert_eq!(pick_series(&names, Some(2018), &hits), None);
        assert_eq!(pick_series(&names, None, &hits), None);
        let twins = [
            hit("5", "Loop", "Manga", 2020),
            hit("6", "LOOP!", "Manga", 2020),
        ];
        assert_eq!(pick_series(&["Loop".to_string()], Some(2020), &twins), None);
    }
}
