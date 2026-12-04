//! YummyAnime (`https://api.yani.tv`): поиск по названию и публичный список пользователя для импорта. Постраничный обход каталога, расписание
//! и онгоинги не используются, тайтлы сам не создаёт (как AniLiberty): запись принимается, только если её id Shikimori или MyAnimeList уже
//! связал её с тайтлом каталога.
//!
//! Решение владельца (03.12.2026 и 04.12.2026): допуск `owner_accepted`, условие API «only for personal use» принято (`docs/sources-policy.md`, раздел 10).
//!
//! Токен не нужен. **Список:** ник превращается в числовой id запросом `users/{ник}`, затем `users/{id}/lists` отдаёт все списки профиля одним
//! массивом; закрытый профиль отвечает 401; записи ключуются в пространстве Shikimori (`Provider::list_id_space`), серий, заметок и дат в списке нет.
//! **Поиск:** `search?q=` (запрос от 3 символов, не больше 30 записей на страницу) и пакет `anime?ids=`. В записи есть русское название, год, вид, статус
//! выхода и `remote_ids` (id Shikimori и MyAnimeList): по ним тайтл сливается с каталогом. Оригинального названия и числа серий в этих ответах нет,
//! картинки не берём. Хентая на сайте не замечено; запись с жанром «хентай» всё равно голосует «18+».

use async_trait::async_trait;
use serde_json::Value;

use super::{
    BadRecord, Call, Capabilities, CrossId, Gate, ListEntry, ListStatus, NameEntry, NameKind, Page,
    Provider, ProviderError, ReleaseStatus, SourceTitle,
    config::ProviderSettings,
    read_json,
    text::{clean_description, numeric_ids},
    types::canonical_kind,
};

/// Записей на страницу: сервер принимает не больше 30.
const PAGE: u32 = 30;
/// Короче запрос сервер отвергает (400); пустой ответ честнее ошибки.
const MIN_QUERY_CHARS: usize = 3;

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

    /// GET по сегментам пути (каждый кодируется сам: ник может содержать пробелы, юникод и косую черту) и параметрам запроса.
    async fn get(
        &self,
        call: Call,
        segments: &[&str],
        query: &[(&str, String)],
    ) -> Result<Value, ProviderError> {
        let mut url = reqwest::Url::parse(&self.settings.base_url)
            .map_err(|e| ProviderError::BadResponse(format!("bad base url: {e}")))?;
        url.path_segments_mut()
            .map_err(|()| ProviderError::BadResponse("base url cannot have a path".into()))?
            .pop_if_empty()
            .extend(segments);
        let response = self
            .gate
            .execute(call.class, call.wait, || {
                self.http.get(url.clone()).query(query)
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

    /// Числовой id профиля по нику. Только цифры — сначала как id (так выглядит адрес профиля), при неудаче — как ник из цифр.
    async fn user_id(&self, call: Call, user: &str) -> Result<i64, ProviderError> {
        if user.bytes().all(|b| b.is_ascii_digit()) {
            let by_id = format!("id{user}");
            match self.get(call, &["users", &by_id], &[]).await {
                Ok(json) => return profile_id(&json),
                Err(ProviderError::NotFound) => {}
                Err(e) => return Err(e),
            }
        }
        profile_id(&self.get(call, &["users", user], &[]).await?)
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
            search: true,
            batch_get: true,
            user_lists: true,
            russian_titles: true,
            adult_flag: true,
            cross_ids: true,
            ..Capabilities::default()
        }
    }

    fn gate(&self) -> &Gate {
        &self.gate
    }

    fn list_id_space(&self) -> &'static str {
        "shikimori"
    }

    async fn search_page(
        &self,
        call: Call,
        query: &str,
        page: u32,
        limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let query = query.trim();
        if query.chars().count() < MIN_QUERY_CHARS {
            return Ok(Page::default());
        }
        let limit = limit.clamp(1, PAGE);
        let offset = page.saturating_sub(1).saturating_mul(limit);
        let json = self
            .get(
                call,
                &["search"],
                &[
                    ("q", query.to_string()),
                    ("limit", limit.to_string()),
                    ("offset", offset.to_string()),
                ],
            )
            .await?;
        let mut out = parse_titles(&json)?;
        // сервер не говорит, есть ли следующая страница: полная страница — вероятно, есть
        out.has_more = out.items.len() + out.bad.len() >= limit as usize;
        Ok(out)
    }

    async fn get_many(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let ids = numeric_ids(ids, PAGE as usize);
        if ids.is_empty() {
            return Ok(Page::default());
        }
        let json = self
            .get(
                call,
                &["anime"],
                &[("ids", ids.join(",")), ("limit", PAGE.to_string())],
            )
            .await?;
        parse_titles(&json)
    }

    async fn user_list(&self, call: Call, user: &str) -> Result<Page<ListEntry>, ProviderError> {
        let id = self.user_id(call, user).await?;
        let json = self
            .get(call, &["users", &id.to_string(), "lists"], &[])
            .await?;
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

/// Ответ поиска и пакета: `{"response": [запись, …]}`. Запись, которая не разобралась, уходит в `Page::bad`.
fn parse_titles(json: &Value) -> Result<Page<SourceTitle>, ProviderError> {
    let rows = json
        .get("response")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("anime list without response".into()))?;
    let mut page = Page::default();
    for row in rows {
        match parse_title(row) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: row.get("anime_id").map(Value::to_string),
                error,
                payload: row.clone(),
            }),
        }
    }
    Ok(page)
}

fn parse_title(el: &Value) -> Result<SourceTitle, String> {
    let id = el
        .get("anime_id")
        .and_then(Value::as_i64)
        .filter(|i| *i > 0)
        .ok_or("title without anime_id")?;
    let title = el
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| format!("title {id} without a name"))?;
    let release_status = match el.pointer("/anime_status/alias").and_then(Value::as_str) {
        Some("released") => Some(ReleaseStatus::Released),
        Some("ongoing") => Some(ReleaseStatus::Ongoing),
        Some("announcement") => Some(ReleaseStatus::Anons),
        _ => None,
    };
    let mut cross_ids = Vec::new();
    if let Some(ids) = el.get("remote_ids") {
        for (key, provider) in [("shikimori_id", "shikimori"), ("myanimelist_id", "mal")] {
            if let Some(id) = remote_id(ids, key) {
                cross_ids.push(CrossId {
                    provider: provider.into(),
                    id,
                });
            }
        }
    }
    // Хентая на сайте не замечено, но голос «18+» отдаём, если жанр его называет; иначе «не 18+» (без флага живой поиск скрыл бы запись).
    let hentai = el
        .get("genres")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|g| {
            let alias = g.get("alias").and_then(Value::as_str).unwrap_or("");
            let name = g.get("title").and_then(Value::as_str).unwrap_or("");
            alias.to_lowercase().contains("hentai") || name.to_lowercase().contains("хентай")
        });
    Ok(SourceTitle {
        provider: "yummyanime".into(),
        external_id: id.to_string(),
        names: vec![NameEntry {
            name: title.into(),
            kind: NameKind::Main,
            lang: Some("ru".into()),
        }],
        kind: el
            .pointer("/type/alias")
            .and_then(Value::as_str)
            .and_then(kind_of),
        release_status,
        year: el
            .get("year")
            .and_then(Value::as_i64)
            .filter(|y| (1900..=2100).contains(y))
            .and_then(|y| i32::try_from(y).ok()),
        description: el
            .get("description")
            .and_then(Value::as_str)
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        age_rating: el
            .pointer("/min_age/title")
            .and_then(Value::as_str)
            .map(|t| t.trim().to_lowercase().replace(['-', ' '], "_"))
            .filter(|t| !t.is_empty()),
        adult: Some(hentai),
        cross_ids,
        ..SourceTitle::default()
    })
}

/// Вид сайта → канонический (`short-movie` — короткометражный фильм).
fn kind_of(alias: &str) -> Option<String> {
    match alias {
        "short-movie" => canonical_kind("movie"),
        other => canonical_kind(other),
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

    fn found() -> Value {
        json!({"response": [
            {"anime_id": 111, "title": "Наруто", "year": 2002, "description": "Про ниндзя.<br>Хокаге.",
             "type": {"alias": "tv"}, "anime_status": {"alias": "released"}, "min_age": {"title": "PG-13", "value": 2},
             "remote_ids": {"shikimori_id": 20, "myanimelist_id": 20, "kp_id": 3},
             "genres": [{"alias": "senen", "title": "Сёнэн"}]},
            {"anime_id": 5, "title": "Короткий", "type": {"alias": "short-movie"}, "anime_status": {"alias": "announcement"},
             "remote_ids": {}, "genres": []},
            {"anime_id": 6, "title": "Другое", "type": {"alias": "tv"}, "anime_status": {"alias": "ongoing"},
             "remote_ids": {"shikimori_id": "z9"}, "genres": [{"alias": "hentai", "title": "Хентай"}]},
            {"title": "Без id"}
        ]})
    }

    #[test]
    fn search_results_become_titles_with_cross_ids_kind_status_and_the_adult_vote() {
        let page = parse_titles(&found()).unwrap();
        assert_eq!(page.items.len(), 3);
        assert_eq!(page.bad.len(), 1, "запись без id уходит в bad");
        let naruto = &page.items[0];
        assert_eq!(
            (naruto.provider.as_str(), naruto.external_id.as_str()),
            ("yummyanime", "111")
        );
        assert_eq!(naruto.names[0].name, "Наруто");
        assert_eq!(naruto.names[0].kind, NameKind::Main);
        assert_eq!(naruto.kind.as_deref(), Some("tv"));
        assert_eq!(naruto.release_status, Some(ReleaseStatus::Released));
        assert_eq!(naruto.year, Some(2002));
        assert_eq!(naruto.cross_id("shikimori"), Some("20"));
        assert_eq!(naruto.cross_id("mal"), Some("20"));
        assert_eq!(naruto.age_rating.as_deref(), Some("pg_13"));
        assert_eq!(
            naruto.adult,
            Some(false),
            "флаг «не 18+» нужен: без него живой поиск скрывает запись"
        );
        assert_eq!(naruto.poster_url, None, "картинки сайта не берём");
        assert!(!naruto.description.as_deref().unwrap_or("").contains('<'));
        let short = &page.items[1];
        assert_eq!(short.kind.as_deref(), Some("movie"));
        assert_eq!(short.release_status, Some(ReleaseStatus::Anons));
        assert!(short.cross_ids.is_empty());
        let odd = &page.items[2];
        assert_eq!(odd.adult, Some(true), "жанр «хентай» голосует 18+");
        assert!(
            odd.cross_ids.is_empty(),
            "id Shikimori не из цифр отбрасывается"
        );
        assert!(parse_titles(&json!({"error": "x"})).is_err());
    }
}
