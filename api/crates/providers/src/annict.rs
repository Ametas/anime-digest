//! Annict (REST API v1, `https://api.annict.com`): японская база аниме с английскими названиями и идентификатором MyAnimeList.
//!
//! Условия API (<https://annict.com/terms/api>, проверены): коммерческое использование разрешено без отдельного разрешения, хранение и кеш данных
//! в нужной приложению мере разрешены, изображения нельзя перераспределять и менять (поэтому по умолчанию адрес изображения не отдаётся), атрибуция по желанию.
//! Нужен токен доступа (`Authorization: Bearer`): один личный токен на все запросы допустим, только если приложение читает общие данные (без данных пользователей),
//! токен «только чтение» и его можно заменить. Лимиты: 600 запросов в минуту с токеном (токен + IP), у 429 есть `Retry-After`, его игнорировать нельзя.
//!
//! Что даёт источник: `title` (японское), `title_en` (английское), `title_kana`, `media`, `released_on`, `episodes_count`, `mal_anime_id`, `watchers_count`.
//! Чего не даёт: флага 18+, статуса выхода, описания, оценки. Поэтому запись без проверки «не 18+» в живом поиске скрывается (осторожное правило), а
//! проверка идёт по идентификатору MAL через источник с флагом (см. `catalog::source_search::verify_adult`); тайтлы Annict сами в каталог не создаются.
//!
//! Франшизы — серии Annict, их отдаёт только GraphQL (`POST /graphql`, тот же токен): `Work.seriesList` → `Series.works(orderBy: SEASON)`. Проверено на живом API:
//! поле ребра `node`, описанное в документации, отвечает 500, рабочее — `item`. GraphQL берётся только за составом серии (идентификаторы в порядке сезонов);
//! полные записи участников отдаёт обычный пакет REST (`get_many`), поэтому формат тот же, что у результатов поиска. Один запрос GraphQL — одна единица квоты.

use async_trait::async_trait;
use chrono::NaiveDate;
use serde_json::Value;

use super::{
    BadRecord, Call, Capabilities, CrossId, Franchise, FranchiseMember, Gate, NameEntry, NameKind,
    Page, Provider, ProviderError, SourceTitle,
    cast::CastMember,
    config::ProviderSettings,
    read_json,
    text::{is_numeric_id, numeric_ids},
    types::canonical_kind,
};

const PAGE: u32 = 50;
/// Сколько страниц состава читаем: главные герои в нём первые.
const CAST_PAGES: u32 = 3;

pub struct AnnictProvider {
    settings: ProviderSettings,
    gate: Gate,
    http: reqwest::Client,
    token: String,
}

impl AnnictProvider {
    pub fn new(settings: ProviderSettings, gate: Gate) -> anyhow::Result<Self> {
        let token = settings
            .token
            .as_ref()
            .map(|s| s.0.clone())
            .ok_or_else(|| anyhow::anyhow!("ANNICT_TOKEN is required for the annict provider"))?;
        let http = super::http_client(&settings)?;
        Ok(Self {
            settings,
            gate,
            http,
            token,
        })
    }

    async fn get(
        &self,
        call: Call,
        what: &str,
        query: &[(&str, String)],
    ) -> Result<Value, ProviderError> {
        let url = format!("{}/v1/{what}", self.settings.base_url);
        let response = self
            .gate
            .execute(call.class, call.wait, || {
                self.http.get(&url).bearer_auth(&self.token).query(query)
            })
            .await?;
        match response.status().as_u16() {
            404 => Err(ProviderError::NotFound),
            // 401/403 — токен отозван или не годится: для пользователя это недоступность источника, для владельца — повод заменить токен
            s if !(200..300).contains(&s) => {
                let msg = format!("status {s}");
                self.gate.report_failure(&msg).await;
                Err(ProviderError::Unavailable(msg))
            }
            _ => read_json(&self.gate, response).await,
        }
    }
}

impl AnnictProvider {
    /// Запрос GraphQL (JSON `{"query": …}` без `variables`: с переменными живой сервер отвечает 500). Ответ с `errors` обрабатывает разбор.
    async fn graphql(&self, call: Call, query: &str) -> Result<Value, ProviderError> {
        let url = format!("{}/graphql", self.settings.base_url);
        let response = self
            .gate
            .execute(call.class, call.wait, || {
                self.http
                    .post(&url)
                    .bearer_auth(&self.token)
                    .json(&serde_json::json!({ "query": query }))
            })
            .await?;
        match response.status().as_u16() {
            s if !(200..300).contains(&s) => {
                let msg = format!("graphql status {s}");
                self.gate.report_failure(&msg).await;
                Err(ProviderError::Unavailable(msg))
            }
            _ => read_json(&self.gate, response).await,
        }
    }
}

#[async_trait]
impl Provider for AnnictProvider {
    fn code(&self) -> &'static str {
        "annict"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            search: true,
            batch_get: true,
            list_ongoing: false,
            bulk_crawl: false,
            schedule_jp: false,
            schedule_ru_dub: false,
            user_lists: false,
            russian_titles: false,
            images: false,
            adult_flag: false,
            cross_ids: true,
            franchises: true,
            franchise_in_search: false,
            search_japanese_only: true,
        }
    }

    fn gate(&self) -> &Gate {
        &self.gate
    }

    async fn search_page(
        &self,
        call: Call,
        query: &str,
        page: u32,
        limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let json = self
            .get(
                call,
                "works",
                &[
                    ("filter_title", query.to_string()),
                    ("per_page", limit.clamp(1, PAGE).to_string()),
                    ("page", page.max(1).to_string()),
                    ("sort_watchers_count", "desc".to_string()),
                ],
            )
            .await?;
        parse_works_page(&json)
    }

    async fn franchise(&self, call: Call, external_id: &str) -> Result<Franchise, ProviderError> {
        // идентификатор подставляется в текст запроса: только цифры
        if !is_numeric_id(external_id, 12) {
            return Err(ProviderError::NotFound);
        }
        let json = self.graphql(call, &franchise_query(external_id)).await?;
        match parse_franchise(&json) {
            Ok(Some(f)) => Ok(f),
            Ok(None) => Err(ProviderError::NotFound),
            Err(e) => {
                self.gate.report_failure(&e).await;
                Err(ProviderError::BadResponse(e))
            }
        }
    }

    async fn cast(&self, call: Call, external_id: &str) -> Result<Vec<CastMember>, ProviderError> {
        if !is_numeric_id(external_id, 12) {
            return Err(ProviderError::NotFound);
        }
        let mut cast = Vec::new();
        for page in 1..=CAST_PAGES {
            let query = [
                ("filter_work_id", external_id.to_string()),
                ("fields", CAST_FIELDS.to_string()),
                ("sort_sort_number", "asc".to_string()),
                ("per_page", PAGE.to_string()),
                ("page", page.to_string()),
            ];
            let json = self.get(call, "casts", &query).await?;
            cast.extend(parse_cast(&json)?);
            if json.get("next_page").is_none_or(Value::is_null) {
                break;
            }
        }
        Ok(cast)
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
                "works",
                &[
                    ("filter_ids", ids.join(",")),
                    ("per_page", PAGE.to_string()),
                ],
            )
            .await?;
        parse_works_page(&json)
    }
}

const CAST_FIELDS: &str = "id,name,name_en,character.name,person.name,person.name_en";

/// Ответ `GET /v1/casts` (<https://wikino.app/s/annict/pages/377>); строка без имени персонажа или человека пропускается.
pub fn parse_cast(json: &Value) -> Result<Vec<CastMember>, ProviderError> {
    let list = json
        .get("casts")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("annict: no casts in response".into()))?;
    let member = |c: &Value| {
        let person = c.get("person");
        // `name` — как человека записали в этом тайтле, `person.name` — его основное имя
        let name = person.and_then(|p| s(p, "name")).or_else(|| s(c, "name"))?;
        let en = person
            .and_then(|p| s(p, "name_en"))
            .or_else(|| s(c, "name_en"));
        Some(CastMember {
            character: s(c.get("character")?, "name")?.into(),
            person: name.into(),
            person_en: en.map(Into::into),
        })
    };
    Ok(list.iter().filter_map(member).collect())
}

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|x| !x.is_empty())
}

/// Запрос состава серии по id работы. Порядок — по сезону; id участников и подписи (`summary`: «TV», «劇場版»…). Рабочее поле ребра — `item` (не `node`).
fn franchise_query(id: &str) -> String {
    format!(
        "{{ searchWorks(annictIds: [{id}], first: 1) {{ nodes {{ annictId seriesList(first: 5) {{ nodes {{ annictId name nameEn \
         works(first: {PAGE}, orderBy: {{field: SEASON, direction: ASC}}) {{ edges {{ summary item {{ annictId }} }} }} }} }} }} }} }}"
    )
}

/// Ответ GraphQL на [`franchise_query`]. `None` — такой работы у источника нет; у работы нет серии — пустой состав.
/// Серий может быть несколько (редко): берётся первая. Название франшизы — английское название серии, если оно есть, иначе японское.
pub fn parse_franchise(json: &Value) -> Result<Option<Franchise>, String> {
    if json.get("errors").is_some_and(|e| !e.is_null()) {
        return Err("annict: graphql errors".into());
    }
    let nodes = json
        .pointer("/data/searchWorks/nodes")
        .and_then(Value::as_array)
        .ok_or("annict: no searchWorks in response")?;
    let Some(work) = nodes.first() else {
        return Ok(None);
    };
    let series = work
        .pointer("/seriesList/nodes")
        .and_then(Value::as_array)
        .and_then(|s| s.first());
    let Some(series) = series else {
        return Ok(Some(Franchise::default()));
    };
    let name = ["nameEn", "name"]
        .iter()
        .filter_map(|k| s(series, k))
        .next()
        .map(str::to_string);
    let edges = series
        .pointer("/works/edges")
        .and_then(Value::as_array)
        .ok_or("annict: series without works")?;
    let members = edges
        .iter()
        .enumerate()
        .filter_map(|(n, e)| {
            let id = e
                .pointer("/item/annictId")
                .and_then(Value::as_i64)
                .filter(|i| *i > 0)?;
            Some(FranchiseMember {
                external_id: id.to_string(),
                // главной работы у Annict нет: вес убывает по порядку сезонов, название франшизы берётся у серии
                weight: -(n as i64),
                at: None,
            })
        })
        .collect();
    let key = series
        .get("annictId")
        .and_then(Value::as_i64)
        .filter(|i| *i > 0)
        .map(|i| i.to_string());
    Ok(Some(Franchise {
        key,
        name,
        members,
        ..Franchise::default()
    }))
}

/// Одна работа из `works[]`.
pub fn parse_work(w: &Value) -> Result<SourceTitle, String> {
    let id = w
        .get("id")
        .and_then(Value::as_i64)
        .filter(|i| *i > 0)
        .ok_or("work without id")?;
    let ja = s(w, "title");
    let en = s(w, "title_en").filter(|e| Some(*e) != ja);
    let kana = s(w, "title_kana").filter(|k| Some(*k) != ja);
    let mut names = Vec::new();
    match (en, ja) {
        // английское — «оригинальное» латиницей (как ромадзи у других источников), японское — синоним с языком
        (Some(en), Some(ja)) => {
            names.push(NameEntry {
                name: en.into(),
                kind: NameKind::Orig,
                lang: Some("en".into()),
            });
            names.push(NameEntry {
                name: ja.into(),
                kind: NameKind::Synonym,
                lang: Some("ja".into()),
            });
        }
        (Some(en), None) => names.push(NameEntry {
            name: en.into(),
            kind: NameKind::Orig,
            lang: Some("en".into()),
        }),
        (None, Some(ja)) => names.push(NameEntry {
            name: ja.into(),
            kind: NameKind::Orig,
            lang: None,
        }),
        (None, None) => return Err(format!("work {id} without title")),
    }
    if let Some(k) = kana {
        names.push(NameEntry {
            name: k.into(),
            kind: NameKind::Synonym,
            lang: Some("ja".into()),
        });
    }
    let no_episodes = w.get("no_episodes").and_then(Value::as_bool) == Some(true);
    let mal = s(w, "mal_anime_id").filter(|m| is_numeric_id(m, 18) && *m != "0");
    Ok(SourceTitle {
        provider: "annict".into(),
        external_id: id.to_string(),
        names,
        kind: s(w, "media").and_then(canonical_kind),
        release_status: None,
        episodes_total: w
            .get("episodes_count")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0 && !no_episodes)
            .and_then(|n| i32::try_from(n).ok()),
        episodes_aired: None,
        duration_min: None,
        aired_on: s(w, "released_on").and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()),
        // у многих работ дата выхода пуста, а сезон (`2017-winter`) известен: год берётся из него
        year: s(w, "season_name")
            .and_then(|n| n.split('-').next())
            .and_then(|y| y.parse::<i32>().ok())
            .filter(|y| (1900..=2100).contains(y)),
        next_episode_at: None,
        next_episode: None,
        score: None,
        description: None,
        poster_url: None,
        age_rating: None,
        adult: None,
        genres: Vec::new(),
        popularity: w
            .get("watchers_count")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0),
        cross_ids: mal
            .map(|m| {
                vec![CrossId {
                    provider: "mal".into(),
                    id: m.to_string(),
                }]
            })
            .unwrap_or_default(),
        franchise: None,
        url: Some(format!("https://annict.com/works/{id}")),
        ..SourceTitle::default()
    })
}

/// Ответ `GET /v1/works`: `works[]`, `next_page`; битые записи уходят в `bad`.
pub fn parse_works_page(json: &Value) -> Result<Page<SourceTitle>, ProviderError> {
    let list = json
        .get("works")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("annict: no works in response".into()))?;
    let mut page = Page {
        has_more: json.get("next_page").is_some_and(|n| !n.is_null()),
        ..Page::default()
    };
    for w in list {
        match parse_work(w) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: w.get("id").map(|v| v.to_string()),
                error,
                payload: w.clone(),
            }),
        }
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_work_has_english_and_japanese_names_a_kana_synonym_and_the_mal_cross_id() {
        let t = parse_work(&json!({
            "id": 4168, "title": "SHIROBAKO", "title_kana": "しろばこ", "title_en": "SHIROBAKO Anime",
            "media": "tv", "released_on": "2014-10-09", "mal_anime_id": "25835", "episodes_count": 24,
            "watchers_count": 1254, "no_episodes": false
        }))
        .unwrap();
        assert_eq!(t.names[0].name, "SHIROBAKO Anime");
        assert_eq!(
            (t.names[0].kind, t.names[0].lang.as_deref()),
            (NameKind::Orig, Some("en"))
        );
        assert!(
            t.names
                .iter()
                .any(|n| n.name == "SHIROBAKO" && n.lang.as_deref() == Some("ja"))
        );
        assert!(t.names.iter().any(|n| n.name == "しろばこ"));
        assert_eq!(t.cross_id("mal"), Some("25835"));
        assert_eq!(
            (t.kind.as_deref(), t.episodes_total, t.popularity),
            (Some("tv"), Some(24), Some(1254))
        );
        assert_eq!(t.aired_on, NaiveDate::from_ymd_opt(2014, 10, 9));
        assert_eq!(t.adult, None, "у Annict флага 18+ нет");
        assert!(t.release_status.is_none() && t.poster_url.is_none());
    }

    #[test]
    fn missing_english_title_falls_back_to_the_japanese_one_and_empty_values_are_ignored() {
        let t = parse_work(&json!({"id": 1, "title": "進撃の巨人", "title_en": "", "mal_anime_id": "", "media": "other", "episodes_count": 0}))
            .unwrap();
        assert_eq!(t.names.len(), 1);
        assert_eq!(t.names[0].name, "進撃の巨人");
        assert!(t.cross_ids.is_empty() && t.kind.is_none() && t.episodes_total.is_none());
        // фильм без эпизодов не получает число серий
        let m = parse_work(&json!({"id": 2, "title": "Movie", "media": "movie", "episodes_count": 3, "no_episodes": true})).unwrap();
        assert!(m.episodes_total.is_none());
        assert!(parse_work(&json!({"id": 3})).is_err());
        assert!(parse_work(&json!({"title": "x"})).is_err());
    }

    #[test]
    fn pages_report_the_next_page_and_keep_broken_records_apart() {
        let p = parse_works_page(&json!({"works": [{"id": 1, "title": "A"}, {"id": 2}, "junk"], "total_count": 9, "next_page": 2, "prev_page": null})).unwrap();
        assert_eq!((p.items.len(), p.bad.len(), p.has_more), (1, 2, true));
        let last = parse_works_page(&json!({"works": [], "next_page": null})).unwrap();
        assert!(!last.has_more && last.items.is_empty());
        assert!(parse_works_page(&json!({"errors": []})).is_err());
    }

    #[test]
    fn a_cast_keeps_rows_with_both_names() {
        // первая строка — образец из документации
        let cast = parse_cast(&json!({"casts": [
            {"id": 43414, "name": "東山奈央", "name_en": "Touyama, Nao", "sort_number": 10, "character": {"id": 32268, "name": "志摩リン"}, "person": {"id": 1411, "name": "東山奈央"}},
            {"id": 2, "name": "", "character": {"name": "犬"}, "person": null},
            {"id": 3, "name": "花守ゆみり", "character": null}
        ], "next_page": null}))
        .unwrap();
        assert_eq!(
            cast,
            [CastMember {
                character: "志摩リン".into(),
                person: "東山奈央".into(),
                person_en: Some("Touyama, Nao".into())
            }]
        );
        assert!(parse_cast(&json!({"errors": []})).is_err());
    }
}
