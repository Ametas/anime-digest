//! Kitsu (JSON:API, `https://kitsu.io/api/edge`): поиск по названию, пакет по id и публичный список пользователя для импорта. Обход каталога, онгоинги
//! и расписание не используются.
//!
//! Решение владельца (03.12.2026 и 04.12.2026): допуск `owner_accepted`, опубликованных условий API найти не удалось (`docs/sources-policy.md`, раздел 9).
//!
//! **Поиск и пакет:** `anime?filter[text]` / `filter[id]` с `include=mappings`, не больше 20 записей на страницу (сервер отвергает больше). В записи есть
//! названия (английское, ромадзи, японское), вид, статус, дата и число серий, описание и `mappings` с id MyAnimeList и AniList: по ним тайтл сливается
//! с каталогом. Русских названий нет. Флаг `nsfw` шире понятия «хентай», поэтому голосом о 18+ не считается: голос даёт только рейтинг `R18`, а `nsfw`
//! при другом рейтинге оставляет вердикт «не подтверждён» (запись скрыта, пока MAL-id не позволит проверить её по другому источнику).
//!
//! **Франшиза:** по связям `anime/{id}/media-relationships?include=destination` (`kitsu_franchise.rs`), один запрос на аниме, не больше 25 участников;
//! манга и роли `character`/`other`/`adaptation` отбрасываются. Ключ франшизы — наименьший id Kitsu, так что тайтлы без id других источников тоже собираются.
//!
//! **Список:** по нику без токена: `users?filter[slug]` даёт id, затем `library-entries?filter[userId]` с id тайтла Kitsu в связи `anime`. Записи ключуются
//! в собственном пространстве Kitsu: недостающие тайтлы импорт подгружает этим же провайдером пакетом (`get_many`), а сопоставление с каталогом идёт по
//! перекрёстным id (MAL, AniList), поэтому тайтл без id MyAnimeList тоже импортируется.

use async_trait::async_trait;
use serde_json::Value;
use std::collections::HashMap;

use super::{
    BadRecord, Call, Capabilities, CrossId, Franchise, Gate, ListEntry, ListStatus, MediaType,
    NameEntry, NameKind, Page, Provider, ProviderError, ReleaseStatus, SourceTitle,
    config::ProviderSettings,
    kitsu_texts::TitleText,
    read_json,
    text::{clean_description, numeric_ids},
    types::canonical_kind,
};

/// Записей на страницу поиска и пакета: больше сервер не отдаёт (400).
pub(super) const SEARCH_PAGE: usize = 20;

/// Записей на страницу (сервер принимает и больше, но 100 — документированный размер).
const PAGE: usize = 100;
/// Предохранитель от бесконечного обхода: 150 страниц — 15 тысяч записей, больше в аккаунтах не бывает.
const MAX_PAGES: usize = 150;
const ACCEPT: &str = "application/vnd.api+json";

pub struct KitsuProvider {
    settings: ProviderSettings,
    gate: Gate,
    http: reqwest::Client,
}

impl KitsuProvider {
    pub fn new(settings: ProviderSettings, gate: Gate) -> anyhow::Result<Self> {
        let http = super::http_client(&settings)?;
        Ok(Self {
            settings,
            gate,
            http,
        })
    }

    pub(super) async fn get(
        &self,
        call: Call,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Value, ProviderError> {
        let url = format!("{}/api/edge/{path}", self.settings.base_url);
        let response = self
            .gate
            .execute(call.class, call.wait, || {
                self.http
                    .get(&url)
                    .header(reqwest::header::ACCEPT, ACCEPT)
                    .query(query)
            })
            .await?;
        match response.status().as_u16() {
            404 => Err(ProviderError::NotFound),
            403 => Err(ProviderError::Forbidden),
            s if !(200..300).contains(&s) => {
                let msg = format!("status {s}");
                self.gate.report_failure(&msg).await;
                Err(ProviderError::Unavailable(msg))
            }
            _ => read_json(&self.gate, response).await,
        }
    }

    /// Id пользователя по нику: сначала `slug` (адрес профиля), затем отображаемое имя.
    async fn user_id(&self, call: Call, nick: &str) -> Result<String, ProviderError> {
        for field in ["filter[slug]", "filter[name]"] {
            let json = self
                .get(
                    call,
                    "users",
                    &[
                        (field, nick.to_string()),
                        ("fields[users]", "name,slug".into()),
                        ("page[limit]", "1".into()),
                    ],
                )
                .await?;
            if let Some(id) = json
                .pointer("/data/0/id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
            {
                return Ok(id.to_string());
            }
        }
        Err(ProviderError::NotFound)
    }
}

#[async_trait]
impl Provider for KitsuProvider {
    fn code(&self) -> &'static str {
        "kitsu"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            search: true,
            batch_get: true,
            user_lists: true,
            adult_flag: true,
            cross_ids: true,
            franchises: true,
            ..Capabilities::default()
        }
    }

    fn gate(&self) -> &Gate {
        &self.gate
    }

    async fn franchise(&self, call: Call, external_id: &str) -> Result<Franchise, ProviderError> {
        self.franchise_of(call, external_id).await
    }

    async fn texts_by_mal(
        &self,
        media: MediaType,
        call: Call,
        mal_ids: &[String],
    ) -> Result<Vec<TitleText>, ProviderError> {
        self.texts(media, call, mal_ids).await
    }

    async fn search_page(
        &self,
        call: Call,
        query: &str,
        page: u32,
        limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(Page::default());
        }
        let limit = (limit as usize).clamp(1, SEARCH_PAGE);
        let offset = (page.saturating_sub(1) as usize).saturating_mul(limit);
        let json = self
            .get(
                call,
                "anime",
                &[
                    ("filter[text]", query.to_string()),
                    ("page[limit]", limit.to_string()),
                    ("page[offset]", offset.to_string()),
                    ("include", "mappings".into()),
                    ("fields[anime]", ANIME_FIELDS.into()),
                    ("fields[mappings]", "externalSite,externalId".into()),
                ],
            )
            .await?;
        let mut out = parse_titles(&json)?;
        out.has_more = json.pointer("/links/next").is_some_and(|n| n.is_string());
        Ok(out)
    }

    async fn get_many(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let mut out = Page::default();
        for chunk in numeric_ids(ids, ids.len().max(1)).chunks(SEARCH_PAGE) {
            let json = self
                .get(
                    call,
                    "anime",
                    &[
                        ("filter[id]", chunk.join(",")),
                        ("page[limit]", SEARCH_PAGE.to_string()),
                        ("include", "mappings".into()),
                        ("fields[anime]", ANIME_FIELDS.into()),
                        ("fields[mappings]", "externalSite,externalId".into()),
                    ],
                )
                .await?;
            let page = parse_titles(&json)?;
            out.items.extend(page.items);
            out.bad.extend(page.bad);
        }
        Ok(out)
    }

    async fn user_list(&self, call: Call, user: &str) -> Result<Page<ListEntry>, ProviderError> {
        let user_id = self.user_id(call, user).await?;
        let mut out = Page::default();
        for page in 0..MAX_PAGES {
            let json = self
                .get(
                    call,
                    "library-entries",
                    &[
                        ("filter[userId]", user_id.clone()),
                        ("filter[kind]", "anime".into()),
                        ("include", "anime".into()),
                        (
                            "fields[libraryEntries]",
                            "status,progress,ratingTwenty,notes,anime".into(),
                        ),
                        ("fields[anime]", "canonicalTitle".into()),
                        ("page[limit]", PAGE.to_string()),
                        ("page[offset]", (page * PAGE).to_string()),
                    ],
                )
                .await?;
            let rows = json
                .get("data")
                .and_then(Value::as_array)
                .ok_or_else(|| ProviderError::BadResponse("library-entries without data".into()))?;
            for row in rows {
                match parse_entry(row) {
                    Ok(e) => out.items.push(e),
                    Err(error) => out.bad.push(BadRecord {
                        external_id: row.get("id").and_then(Value::as_str).map(str::to_string),
                        error,
                        payload: row.clone(),
                    }),
                }
            }
            if rows.len() < PAGE {
                return Ok(out);
            }
        }
        Ok(out)
    }
}

/// Раздел `included` ответа JSON:API: объекты по паре (тип, id).
struct Included<'a>(HashMap<(&'a str, &'a str), &'a Value>);

impl<'a> Included<'a> {
    fn new(json: &'a Value) -> Self {
        let map = json
            .get("included")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|o| Some(((o.get("type")?.as_str()?, o.get("id")?.as_str()?), o)))
                    .collect()
            })
            .unwrap_or_default();
        Self(map)
    }

    fn get(&self, kind: &str, id: &str) -> Option<&'a Value> {
        self.0.get(&(kind, id)).copied()
    }
}

/// Ссылка JSON:API `{"type": …, "id": …}`.
fn link(v: &Value) -> Option<(&str, &str)> {
    Some((v.get("type")?.as_str()?, v.get("id")?.as_str()?))
}

/// Id тайтла в другом каталоге из его `mappings` (`site` — `myanimelist/anime`, `anilist/anime`): только цифры.
fn mapping_id(anime: &Value, included: &Included, site: &str) -> Option<String> {
    anime
        .pointer("/relationships/mappings/data")?
        .as_array()?
        .iter()
        .filter_map(link)
        .filter_map(|(k, i)| included.get(k, i))
        .find(|m| {
            m.pointer("/attributes/externalSite")
                .and_then(Value::as_str)
                == Some(site)
        })
        .and_then(|m| m.pointer("/attributes/externalId"))
        .and_then(|v| match v {
            Value::String(s) => Some(s.trim().to_string()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

/// Статус Kitsu → наш. Неизвестный — ошибка записи (запись пропускается и попадает в журнал).
fn status_of(s: &str) -> Option<ListStatus> {
    match s {
        "current" => Some(ListStatus::Watching),
        "planned" => Some(ListStatus::Planned),
        "completed" => Some(ListStatus::Completed),
        "on_hold" => Some(ListStatus::OnHold),
        "dropped" => Some(ListStatus::Dropped),
        _ => None,
    }
}

/// Оценка `ratingTwenty` (2–20, шаг 0.5 звезды) → 1–10. `null` и 0 — без оценки.
fn rating_of(twenty: Option<i64>) -> Option<i16> {
    twenty
        .filter(|r| *r > 0)
        .map(|r| (r + 1) / 2)
        .map(|r| r.clamp(1, 10) as i16)
}

/// Поля записи тайтла, которые мы читаем (ответ без лишнего: описание и так самое тяжёлое).
const ANIME_FIELDS: &str = "titles,canonicalTitle,abbreviatedTitles,subtype,status,startDate,episodeCount,episodeLength,synopsis,ageRating,nsfw,posterImage,averageRating,userCount,slug,mappings";

/// Ответ поиска и пакета: `data` — тайтлы, `included` — их `mappings`. Запись, которая не разобралась, уходит в `Page::bad`.
fn parse_titles(json: &Value) -> Result<Page<SourceTitle>, ProviderError> {
    let rows = json
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("anime list without data".into()))?;
    let included = Included::new(json);
    let mut page = Page::default();
    for row in rows {
        match parse_title(row, &included) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: row.get("id").and_then(Value::as_str).map(str::to_string),
                error,
                payload: row.clone(),
            }),
        }
    }
    Ok(page)
}

fn parse_title(row: &Value, included: &Included) -> Result<SourceTitle, String> {
    let id = row
        .get("id")
        .and_then(Value::as_str)
        .filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))
        .ok_or("title without id")?;
    let attrs = row.get("attributes").ok_or("title without attributes")?;
    let text = |p: &str| {
        attrs
            .pointer(p)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
    };
    // ромадзи — «оригинальное» латиницей (как у AniList), английское и японское — синонимы с языком
    let romaji = text("/titles/en_jp").or_else(|| text("/canonicalTitle"));
    let english = text("/titles/en");
    let japanese = text("/titles/ja_jp");
    let orig = romaji
        .or(english)
        .or(japanese)
        .ok_or_else(|| format!("title {id} without a name"))?;
    let mut names = vec![NameEntry {
        name: orig.into(),
        kind: NameKind::Orig,
        lang: None,
    }];
    for (name, lang) in [(english, "en"), (japanese, "ja")] {
        if let Some(name) = name.filter(|n| *n != orig) {
            names.push(NameEntry {
                name: name.into(),
                kind: NameKind::Synonym,
                lang: Some(lang.into()),
            });
        }
    }
    let abbreviations: Vec<&str> = attrs
        .get("abbreviatedTitles")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .collect();
    for abbr in abbreviations {
        if names.iter().all(|n| !n.name.eq_ignore_ascii_case(abbr)) {
            names.push(NameEntry {
                name: abbr.into(),
                kind: NameKind::Synonym,
                lang: None,
            });
        }
    }
    let release_status = match text("/status") {
        Some("current") => Some(ReleaseStatus::Ongoing),
        Some("finished") => Some(ReleaseStatus::Released),
        Some("tba" | "unreleased" | "upcoming") => Some(ReleaseStatus::Anons),
        _ => None,
    };
    let aired_on =
        text("/startDate").and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    let mut cross_ids = Vec::new();
    for (site, provider) in [("myanimelist/anime", "mal"), ("anilist/anime", "anilist")] {
        if let Some(id) = mapping_id(row, included, site) {
            cross_ids.push(CrossId {
                provider: provider.into(),
                id,
            });
        }
    }
    let rating = text("/ageRating");
    let nsfw = attrs.get("nsfw").and_then(Value::as_bool).unwrap_or(false);
    let adult = match (rating, nsfw) {
        (Some("R18"), _) => Some(true),
        (Some(_), false) => Some(false),
        _ => None,
    };
    let int = |p: &str| {
        attrs
            .pointer(p)
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from(n).ok())
    };
    Ok(SourceTitle {
        provider: "kitsu".into(),
        external_id: id.into(),
        names,
        kind: text("/subtype").and_then(canonical_kind),
        release_status,
        episodes_total: int("/episodeCount"),
        duration_min: int("/episodeLength"),
        aired_on,
        year: aired_on.map(|d| chrono::Datelike::year(&d)),
        description: text("/synopsis")
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        poster_url: text("/posterImage/large").map(str::to_string),
        age_rating: rating.map(|r| r.to_lowercase()),
        adult,
        score: text("/averageRating")
            .and_then(|r| r.parse::<f64>().ok())
            .filter(|r| *r > 0.0)
            .map(|r| (r / 10.0 * 100.0).round() / 100.0),
        popularity: int("/userCount"),
        cross_ids,
        url: text("/slug").map(|s| format!("https://kitsu.app/anime/{s}")),
        ..SourceTitle::default()
    })
}

fn parse_entry(row: &Value) -> Result<ListEntry, String> {
    let attrs = row.get("attributes").ok_or("entry without attributes")?;
    let raw = attrs
        .get("status")
        .and_then(Value::as_str)
        .ok_or("entry without status")?;
    let status = status_of(raw).ok_or_else(|| format!("unknown status {raw:?}"))?;
    let external_id = row
        .pointer("/relationships/anime/data/id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .ok_or("entry without a title id")?
        .to_string();
    Ok(ListEntry {
        volumes: 0,
        external_id,
        status,
        progress: attrs
            .get("progress")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .clamp(0, i64::from(i32::MAX)) as i32,
        rating: rating_of(attrs.get("ratingTwenty").and_then(Value::as_i64)),
        note: attrs
            .get("notes")
            .and_then(Value::as_str)
            .map(str::to_string),
        adult: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn page() -> Value {
        json!({
            "data": [
                {"id": "1", "type": "libraryEntries",
                 "attributes": {"status": "current", "progress": 5, "ratingTwenty": 15, "notes": "n"},
                 "relationships": {"anime": {"data": {"type": "anime", "id": "100"}}}},
                {"id": "2", "type": "libraryEntries",
                 "attributes": {"status": "planned", "progress": 0, "ratingTwenty": null, "notes": null},
                 "relationships": {"anime": {"data": {"type": "anime", "id": "200"}}}},
                {"id": "3", "type": "libraryEntries",
                 "attributes": {"status": "completed", "progress": 12, "ratingTwenty": 20},
                 "relationships": {"anime": {"links": {"self": "x"}}}},
                {"id": "4", "type": "libraryEntries",
                 "attributes": {"status": "weird", "progress": 1},
                 "relationships": {"anime": {"data": {"type": "anime", "id": "100"}}}}
            ]
        })
    }

    #[test]
    fn entries_are_keyed_by_the_kitsu_title_id() {
        let json = page();
        let rows = json["data"].as_array().unwrap();
        let first = parse_entry(&rows[0]).unwrap();
        assert_eq!(first.external_id, "100");
        assert_eq!(first.status, ListStatus::Watching);
        assert_eq!((first.progress, first.rating), (5, Some(8)));
        assert_eq!(first.note.as_deref(), Some("n"));
        assert_eq!(first.adult, None, "флаг nsfw Kitsu не голос о 18+");
        let second = parse_entry(&rows[1]).unwrap();
        assert_eq!(
            second.external_id, "200",
            "id MyAnimeList для записи не нужен"
        );
        assert_eq!((second.status, second.rating), (ListStatus::Planned, None));
    }

    #[test]
    fn an_entry_without_a_title_id_or_with_an_unknown_status_is_a_bad_record() {
        let json = page();
        let rows = json["data"].as_array().unwrap();
        assert!(parse_entry(&rows[2]).unwrap_err().contains("title id"));
        assert!(parse_entry(&rows[3]).unwrap_err().contains("status"));
    }

    #[test]
    fn rating_twenty_maps_to_ten_points() {
        assert_eq!(rating_of(None), None);
        assert_eq!(rating_of(Some(0)), None);
        assert_eq!(rating_of(Some(2)), Some(1));
        assert_eq!(rating_of(Some(3)), Some(2));
        assert_eq!(rating_of(Some(15)), Some(8));
        assert_eq!(rating_of(Some(20)), Some(10));
        assert_eq!(rating_of(Some(99)), Some(10));
    }

    fn catalog_page() -> Value {
        json!({
            "data": [
                {"id": "46474", "type": "anime", "attributes": {
                    "canonicalTitle": "Sousou no Frieren",
                    "titles": {"en": "Frieren: Beyond Journey's End", "en_jp": "Sousou no Frieren", "ja_jp": "葬送のフリーレン"},
                    "abbreviatedTitles": ["Frieren", "SOUSOU NO FRIEREN"],
                    "subtype": "TV", "status": "finished", "startDate": "2023-09-29", "episodeCount": 28, "episodeLength": 24,
                    "synopsis": "The mage Frieren.<br>Journey.", "ageRating": "PG", "nsfw": false, "averageRating": "88.51",
                    "userCount": 1000, "slug": "sousou-no-frieren", "posterImage": {"large": "https://media.kitsu.app/p/large.jpg"}},
                 "relationships": {"mappings": {"data": [
                    {"type": "mappings", "id": "m1"}, {"type": "mappings", "id": "m2"}, {"type": "mappings", "id": "m3"}]}}},
                {"id": "7", "type": "anime", "attributes": {
                    "canonicalTitle": "Edgy", "titles": {"en_jp": "Edgy"}, "subtype": "OVA", "status": "upcoming",
                    "ageRating": "R", "nsfw": true},
                 "relationships": {"mappings": {"data": []}}},
                {"id": "8", "type": "anime", "attributes": {
                    "canonicalTitle": "Explicit", "titles": {"en_jp": "Explicit"}, "subtype": "OVA", "status": "finished",
                    "ageRating": "R18", "nsfw": true},
                 "relationships": {"mappings": {"data": []}}},
                {"id": "9", "type": "anime", "attributes": {"canonicalTitle": "Nameless status", "status": "weird"}},
                {"type": "anime", "attributes": {"canonicalTitle": "No id"}}
            ],
            "included": [
                {"id": "m1", "type": "mappings", "attributes": {"externalSite": "myanimelist/anime", "externalId": "52991"}},
                {"id": "m2", "type": "mappings", "attributes": {"externalSite": "anilist/anime", "externalId": "154587"}},
                {"id": "m3", "type": "mappings", "attributes": {"externalSite": "thetvdb", "externalId": "424536"}}
            ],
            "links": {"next": "https://kitsu.io/api/edge/anime?page%5Boffset%5D=20"}
        })
    }

    #[test]
    fn search_results_become_titles_with_names_cross_ids_status_and_the_adult_vote() {
        let page = parse_titles(&catalog_page()).unwrap();
        assert_eq!(page.items.len(), 4, "запись без id в items не попадает");
        assert_eq!(page.bad.len(), 1);
        let t = &page.items[0];
        assert_eq!(
            (t.provider.as_str(), t.external_id.as_str()),
            ("kitsu", "46474")
        );
        assert_eq!(t.names[0].name, "Sousou no Frieren");
        assert_eq!(t.names[0].kind, NameKind::Orig);
        let names: Vec<&str> = t.names.iter().map(|n| n.name.as_str()).collect();
        assert!(
            names.contains(&"葬送のフリーレン") && names.contains(&"Frieren: Beyond Journey's End")
        );
        assert_eq!(
            names
                .iter()
                .filter(|n| n.eq_ignore_ascii_case("sousou no frieren"))
                .count(),
            1,
            "повтор аббревиатуры не добавляется"
        );
        assert_eq!(t.kind.as_deref(), Some("tv"));
        assert_eq!(t.release_status, Some(ReleaseStatus::Released));
        assert_eq!(
            (t.episodes_total, t.duration_min, t.year),
            (Some(28), Some(24), Some(2023))
        );
        assert_eq!(t.cross_id("mal"), Some("52991"));
        assert_eq!(t.cross_id("anilist"), Some("154587"));
        assert_eq!(t.score, Some(8.85));
        assert_eq!(t.adult, Some(false));
        assert!(!t.description.as_deref().unwrap().contains('<'));
        assert_eq!(
            t.url.as_deref(),
            Some("https://kitsu.app/anime/sousou-no-frieren")
        );
        // upcoming → анонс; nsfw при рейтинге R — не голос и не «не 18+»: вердикт не подтверждён
        assert_eq!(page.items[1].release_status, Some(ReleaseStatus::Anons));
        assert_eq!(page.items[1].adult, None);
        assert_eq!(page.items[2].adult, Some(true), "рейтинг R18 голосует 18+");
        // неизвестный статус не мешает разобрать запись, но показывать её нельзя (нет статуса выхода)
        assert!(!page.items[3].is_displayable());
        assert!(parse_titles(&json!({"errors": []})).is_err());
    }
}
