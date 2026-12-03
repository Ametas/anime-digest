//! Kitsu (JSON:API, `https://kitsu.io/api/edge`): только публичный список пользователя для импорта. Каталог, поиск и расписание Kitsu не используются.
//!
//! Решение владельца (03.12.2026): допуск `owner_accepted`, опубликованных условий API найти не удалось (`docs/sources-policy.md`, раздел 9).
//!
//! Список читается по нику без токена: `users?filter[slug]` даёт id, затем `library-entries?filter[userId]&include=anime.mappings`. Тайтл ищется по id MyAnimeList
//! из `mappings` (он совпадает с id Shikimori), поэтому записи списка ключуются в пространстве Shikimori (`Provider::list_id_space`). Записи без такого
//! сопоставления уходят в `Page::bad`. Флаг `nsfw` шире понятия «хентай», поэтому голосом о 18+ не считается: решает итоговый тайтл каталога.

use async_trait::async_trait;
use serde_json::Value;
use std::collections::HashMap;

use super::{
    BadRecord, Call, Capabilities, Gate, ListEntry, ListStatus, Page, Provider, ProviderError,
    config::ProviderSettings, read_json,
};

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

    async fn get(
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
            user_lists: true,
            ..Capabilities::default()
        }
    }

    fn gate(&self) -> &Gate {
        &self.gate
    }

    fn list_id_space(&self) -> &'static str {
        "shikimori"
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
                        ("include", "anime.mappings".into()),
                        (
                            "fields[libraryEntries]",
                            "status,progress,ratingTwenty,notes,anime".into(),
                        ),
                        ("fields[anime]", "mappings".into()),
                        ("fields[mappings]", "externalSite,externalId".into()),
                        ("page[limit]", PAGE.to_string()),
                        ("page[offset]", (page * PAGE).to_string()),
                    ],
                )
                .await?;
            let rows = json
                .get("data")
                .and_then(Value::as_array)
                .ok_or_else(|| ProviderError::BadResponse("library-entries without data".into()))?;
            let included = Included::new(&json);
            for row in rows {
                match parse_entry(row, &included) {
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

/// Id MyAnimeList тайтла из его `mappings` (`externalSite = myanimelist/anime`).
fn mal_id(row: &Value, included: &Included) -> Option<String> {
    let (kind, id) = link(row.pointer("/relationships/anime/data")?)?;
    let anime = included.get(kind, id)?;
    anime
        .pointer("/relationships/mappings/data")?
        .as_array()?
        .iter()
        .filter_map(link)
        .filter_map(|(k, i)| included.get(k, i))
        .find(|m| {
            m.pointer("/attributes/externalSite")
                .and_then(Value::as_str)
                == Some("myanimelist/anime")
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

fn parse_entry(row: &Value, included: &Included) -> Result<ListEntry, String> {
    let attrs = row.get("attributes").ok_or("entry without attributes")?;
    let raw = attrs
        .get("status")
        .and_then(Value::as_str)
        .ok_or("entry without status")?;
    let status = status_of(raw).ok_or_else(|| format!("unknown status {raw:?}"))?;
    let external_id = mal_id(row, included).ok_or("title has no MyAnimeList mapping")?;
    Ok(ListEntry {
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
                 "relationships": {"anime": {"data": {"type": "anime", "id": "300"}}}},
                {"id": "4", "type": "libraryEntries",
                 "attributes": {"status": "weird", "progress": 1},
                 "relationships": {"anime": {"data": {"type": "anime", "id": "100"}}}}
            ],
            "included": [
                {"id": "100", "type": "anime", "relationships": {"mappings": {"data": [
                    {"type": "mappings", "id": "a"}, {"type": "mappings", "id": "b"}]}}},
                {"id": "200", "type": "anime", "relationships": {"mappings": {"data": [
                    {"type": "mappings", "id": "c"}]}}},
                {"id": "300", "type": "anime", "relationships": {"mappings": {"data": []}}},
                {"id": "a", "type": "mappings", "attributes": {"externalSite": "anidb", "externalId": "9"}},
                {"id": "b", "type": "mappings", "attributes": {"externalSite": "myanimelist/anime", "externalId": "52299"}},
                {"id": "c", "type": "mappings", "attributes": {"externalSite": "myanimelist/anime", "externalId": 1535}}
            ]
        })
    }

    #[test]
    fn entries_are_read_with_the_mal_id_from_mappings() {
        let json = page();
        let inc = Included::new(&json);
        let rows = json["data"].as_array().unwrap();
        let first = parse_entry(&rows[0], &inc).unwrap();
        assert_eq!(first.external_id, "52299");
        assert_eq!(first.status, ListStatus::Watching);
        assert_eq!((first.progress, first.rating), (5, Some(8)));
        assert_eq!(first.note.as_deref(), Some("n"));
        assert_eq!(first.adult, None, "флаг nsfw Kitsu не голос о 18+");
        let second = parse_entry(&rows[1], &inc).unwrap();
        assert_eq!(
            second.external_id, "1535",
            "id в виде числа тоже принимается"
        );
        assert_eq!((second.status, second.rating), (ListStatus::Planned, None));
    }

    #[test]
    fn a_title_without_a_mal_mapping_or_with_an_unknown_status_is_a_bad_record() {
        let json = page();
        let inc = Included::new(&json);
        let rows = json["data"].as_array().unwrap();
        assert!(parse_entry(&rows[2], &inc).unwrap_err().contains("mapping"));
        assert!(parse_entry(&rows[3], &inc).unwrap_err().contains("status"));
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
}
