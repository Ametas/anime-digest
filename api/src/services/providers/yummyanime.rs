//! YummyAnime (`https://api.yani.tv`): только публичный список пользователя для импорта. Каталог, поиск и расписание сайта не используются.
//!
//! Решение владельца (03.12.2026): допуск `owner_accepted`, условие API «only for personal use» принято (`docs/sources-policy.md`, раздел 10).
//!
//! Токен не нужен: ник превращается в числовой id запросом `users/{ник}`, затем `users/{id}/lists` отдаёт все списки профиля одним массивом.
//! Закрытый профиль отвечает 401. В записи есть id Shikimori и MyAnimeList (`remote_ids`), поэтому записи ключуются в пространстве Shikimori
//! (`Provider::list_id_space`). Серий, заметок и дат в списке нет. Записи без таких id уходят в `Page::bad`.

use async_trait::async_trait;
use serde_json::Value;

use super::{
    BadRecord, Call, Capabilities, Gate, ListEntry, ListStatus, Page, Provider, ProviderError,
    config::ProviderSettings, read_json,
};

pub struct YummyAnimeProvider {
    settings: ProviderSettings,
    gate: Gate,
    http: reqwest::Client,
}

impl YummyAnimeProvider {
    pub fn new(settings: ProviderSettings, gate: Gate) -> anyhow::Result<Self> {
        let http = super::http_client(&settings)?;
        Ok(Self {
            settings,
            gate,
            http,
        })
    }

    /// GET по сегментам пути (каждый кодируется сам: ник может содержать пробелы, юникод и косую черту).
    async fn get(&self, call: Call, segments: &[&str]) -> Result<Value, ProviderError> {
        let mut url = reqwest::Url::parse(&self.settings.base_url)
            .map_err(|e| ProviderError::BadResponse(format!("bad base url: {e}")))?;
        url.path_segments_mut()
            .map_err(|()| ProviderError::BadResponse("base url cannot have a path".into()))?
            .pop_if_empty()
            .extend(segments);
        let response = self
            .gate
            .execute(call.class, call.wait, || self.http.get(url.clone()))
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

    /// Числовой id профиля по нику. Только цифры — сначала как id (так выглядит адрес профиля), при неудаче — как ник из цифр.
    async fn user_id(&self, call: Call, user: &str) -> Result<i64, ProviderError> {
        if user.bytes().all(|b| b.is_ascii_digit()) {
            let by_id = format!("id{user}");
            match self.get(call, &["users", &by_id]).await {
                Ok(json) => return profile_id(&json),
                Err(ProviderError::NotFound) => {}
                Err(e) => return Err(e),
            }
        }
        profile_id(&self.get(call, &["users", user]).await?)
    }
}

fn profile_id(json: &Value) -> Result<i64, ProviderError> {
    json.pointer("/response/id")
        .and_then(Value::as_i64)
        .ok_or(ProviderError::NotFound)
}

#[async_trait]
impl Provider for YummyAnimeProvider {
    fn code(&self) -> &'static str {
        "yummyanime"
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
        let id = self.user_id(call, user).await?;
        let json = self.get(call, &["users", &id.to_string(), "lists"]).await?;
        let rows = json
            .get("response")
            .and_then(Value::as_array)
            .ok_or_else(|| ProviderError::BadResponse("lists without response".into()))?;
        let mut out = Page::default();
        for row in rows {
            match parse_entry(row) {
                Ok(e) => out.items.push(e),
                Err(error) => out.bad.push(BadRecord {
                    external_id: row.get("anime_id").map(Value::to_string),
                    error,
                    payload: row.clone(),
                }),
            }
        }
        Ok(out)
    }
}

/// Список сайта (`user.list.list.id`) → наш статус. Неизвестный номер — ошибка записи.
fn status_of(id: i64) -> Option<ListStatus> {
    match id {
        0 => Some(ListStatus::Watching),
        1 => Some(ListStatus::Planned),
        2 => Some(ListStatus::Completed),
        3 => Some(ListStatus::Dropped),
        5 => Some(ListStatus::OnHold),
        _ => None,
    }
}

/// Id из `remote_ids`: число или строка из цифр.
fn remote_id(ids: &Value, key: &str) -> Option<String> {
    match ids.get(key)? {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
    .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

fn parse_entry(row: &Value) -> Result<ListEntry, String> {
    let raw = row
        .pointer("/user/list/list/id")
        .and_then(Value::as_i64)
        .ok_or("entry without list id")?;
    let status = status_of(raw).ok_or_else(|| format!("unknown list id {raw}"))?;
    let ids = row.get("remote_ids").ok_or("entry without remote_ids")?;
    // id Shikimori и MyAnimeList совпадают; берём любой из них
    let external_id = remote_id(ids, "shikimori_id")
        .or_else(|| remote_id(ids, "myanimelist_id"))
        .ok_or("title has no Shikimori or MyAnimeList id")?;
    let rating = row
        .pointer("/user/rating")
        .and_then(Value::as_i64)
        .filter(|r| (1..=10).contains(r))
        .map(|r| r as i16);
    Ok(ListEntry {
        external_id,
        status,
        progress: 0,
        rating,
        note: None,
        adult: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(list: i64, rating: i64, ids: Value) -> Value {
        json!({"anime_id": 7, "title": "T", "remote_ids": ids,
               "user": {"list": {"is_fav": false, "list": {"id": list, "title": "x"}}, "rating": rating}})
    }

    #[test]
    fn a_row_is_read_with_the_shikimori_id_the_status_and_the_rating() {
        let e = parse_entry(&row(
            2,
            9,
            json!({"shikimori_id": "52299", "myanimelist_id": 52299}),
        ))
        .unwrap();
        assert_eq!(e.external_id, "52299");
        assert_eq!(
            (e.status, e.rating, e.progress),
            (ListStatus::Completed, Some(9), 0)
        );
        assert_eq!(e.adult, None);
        // id MyAnimeList подходит, когда Shikimori не указан; число и строка равнозначны
        let e = parse_entry(&row(
            5,
            0,
            json!({"shikimori_id": null, "myanimelist_id": 1535}),
        ))
        .unwrap();
        assert_eq!(e.external_id, "1535");
        assert_eq!((e.status, e.rating), (ListStatus::OnHold, None));
    }

    #[test]
    fn every_site_list_maps_to_a_status() {
        let got: Vec<_> = [0, 1, 2, 3, 5].map(status_of).into_iter().collect();
        assert_eq!(
            got,
            vec![
                Some(ListStatus::Watching),
                Some(ListStatus::Planned),
                Some(ListStatus::Completed),
                Some(ListStatus::Dropped),
                Some(ListStatus::OnHold),
            ]
        );
        assert_eq!(status_of(4), None);
    }

    #[test]
    fn rows_without_ids_or_with_an_unknown_list_are_bad_records() {
        let no_ids = parse_entry(&row(0, 5, json!({"kp_id": 3}))).unwrap_err();
        assert!(no_ids.contains("no Shikimori"), "{no_ids}");
        let bad_id = parse_entry(&row(0, 5, json!({"shikimori_id": "z12"}))).unwrap_err();
        assert!(bad_id.contains("no Shikimori"), "{bad_id}");
        assert!(
            parse_entry(&row(4, 5, json!({"shikimori_id": 1})))
                .unwrap_err()
                .contains("unknown list")
        );
    }
}
