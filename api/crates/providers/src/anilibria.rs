//! AniLiberty (бывш. AniLibria), API v1 `https://anilibria.top/api/v1` (зеркало `https://aniliberty.top/api/v1`).
//!
//! Берём **только метаданные и расписание**. Потоковые ссылки (`hls_*`, `external_player`, `rutube_id`, `youtube_id`) и торренты не запрашиваются
//! (параметр `include` перечисляет нужные поля), не читаются адаптером и не могут попасть в `SourceTitle`, а значит в базу. Публичных списков
//! пользователей у AniLiberty нет. Условия использования не подтверждены (docs/providers-research.md): источник выключен по умолчанию и не создаёт тайтлы
//! в каталоге — отсутствующее в каталоге уходит в карточку неопознанных, пока тайтл не появится из другого источника по перекрёстному id.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;

use super::{
    BadRecord, Call, Capabilities, CrossId, Franchise, FranchiseMember, Gate, GenreEntry,
    NameEntry, NameKind, Page, Provider, ProviderError, ProviderSettings, ReleaseStatus,
    ScheduleEvent, ScheduleKind, SourceTitle, TimePrecision, read_json,
    text::{clean_description, is_numeric_id, numeric_ids},
    types::canonical_kind,
};

/// Оценка зрителей AniLiberty (`rating.average`, шкала 0–10). Без голосов оценки нет: пустой рейтинг не должен выглядеть как «0».
fn site_score(el: &Value) -> Option<f64> {
    let votes = el.pointer("/rating/votes").and_then(Value::as_i64)?;
    el.pointer("/rating/average")
        .and_then(Value::as_f64)
        .filter(|x| votes > 0 && *x > 0.0 && *x <= 10.0)
}

/// Поля релиза, которые мы читаем. Эпизоды целиком не запрашиваются: нужны только номер и время публикации последнего.
const INCLUDE: &str = "id,type,year,name,alias,season,shikimori,mal,poster,is_ongoing,age_rating,publish_day,description,episodes_total,\
    average_duration_of_episode,is_in_production,genres,rating.average,rating.votes,latest_episode.ordinal,latest_episode.published_at";
const SCHEDULE_INCLUDE: &str = "release.id,release.type,release.year,release.name,release.alias,release.shikimori,release.mal,release.poster,\
    release.is_ongoing,release.age_rating,release.publish_day,release.description,release.episodes_total,release.average_duration_of_episode,\
    release.is_in_production,release.genres,release.rating.average,release.rating.votes,published_release_episode.ordinal,published_release_episode.published_at,next_release_episode_number";
const PAGE: u32 = 50;

pub struct AniLibertyProvider {
    settings: ProviderSettings,
    gate: Gate,
    http: reqwest::Client,
    /// Схема и хост для относительных ссылок на постеры.
    origin: String,
}

impl AniLibertyProvider {
    pub fn new(settings: ProviderSettings, gate: Gate) -> anyhow::Result<Self> {
        let http = super::http_client(&settings)?;
        let origin = match settings.base_url.split_once("://") {
            Some((scheme, rest)) => {
                format!("{scheme}://{}", rest.split('/').next().unwrap_or(rest))
            }
            None => settings.base_url.clone(),
        };
        Ok(Self {
            settings,
            gate,
            http,
            origin,
        })
    }

    async fn get(
        &self,
        call: Call,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Value, ProviderError> {
        let url = format!("{}{path}", self.settings.base_url);
        let response = self
            .gate
            .execute(call.class, call.wait, || self.http.get(&url).query(query))
            .await?;
        match response.status().as_u16() {
            404 => Err(ProviderError::NotFound),
            // 410 у старого API v3: адрес больше не обслуживается, это отказ источника, а не пустой результат.
            s if !(200..300).contains(&s) => {
                let msg = format!("status {s}");
                self.gate.report_failure(&msg).await;
                Err(ProviderError::Unavailable(msg))
            }
            _ => read_json(&self.gate, response).await,
        }
    }

    async fn releases(
        &self,
        call: Call,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let json = self.get(call, path, query).await?;
        match parse_release_list(&json, &self.origin) {
            Ok(p) => Ok(p),
            Err(e) => {
                self.gate.report_failure(&e.to_string()).await;
                Err(e)
            }
        }
    }
}

#[async_trait]
impl Provider for AniLibertyProvider {
    fn code(&self) -> &'static str {
        "anilibria"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            search: true,
            batch_get: true,
            list_ongoing: true,
            bulk_crawl: self.settings.bulk_crawl,
            schedule_jp: false,
            schedule_ru_dub: true,
            user_lists: false,
            russian_titles: true,
            images: true,
            adult_flag: true,
            cross_ids: true,
            franchises: true,
            franchise_in_search: false,
            search_japanese_only: false,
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
        // Поиск AniLiberty отдаёт один список без страниц: вторая и следующие страницы пусты.
        if page > 1 {
            return Ok(Page::default());
        }
        let mut p = self
            .releases(
                call,
                "/app/search/releases",
                &[
                    ("query", query.to_string()),
                    ("include", INCLUDE.to_string()),
                ],
            )
            .await?;
        p.items.truncate(limit.clamp(1, PAGE) as usize);
        Ok(p)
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
        self.releases(
            call,
            "/anime/releases/list",
            &[
                ("ids", ids.join(",")),
                ("limit", PAGE.to_string()),
                ("include", INCLUDE.to_string()),
            ],
        )
        .await
    }

    async fn dub_history(
        &self,
        call: Call,
        external_id: &str,
    ) -> Result<Vec<ScheduleEvent>, ProviderError> {
        if !is_numeric_id(external_id, 12) {
            return Err(ProviderError::NotFound);
        }
        let release = self
            .get(
                call,
                &format!("/anime/releases/{external_id}"),
                &[(
                    "include",
                    "id,episodes.ordinal,episodes.published_at".into(),
                )],
            )
            .await?;
        let id = release["id"]
            .as_i64()
            .filter(|id| id.to_string() == external_id);
        let (Some(id), Some(episodes)) = (id, release["episodes"].as_array()) else {
            let msg = "anilibria: invalid episode history or release id";
            self.gate.report_failure(msg).await;
            return Err(ProviderError::Unavailable(msg.into()));
        };
        Ok(episodes.iter().filter_map(|ep| dub_event(id, ep)).collect())
    }

    async fn franchise(&self, call: Call, external_id: &str) -> Result<Franchise, ProviderError> {
        // только числовой id релиза: он подставляется в путь запроса
        if !is_numeric_id(external_id, 12) {
            return Err(ProviderError::NotFound);
        }
        let json = self
            .get(
                call,
                &format!("/anime/franchises/release/{external_id}"),
                &[],
            )
            .await?;
        match parse_franchise(&json, &self.origin) {
            Ok(f) => Ok(f),
            Err(e) => {
                self.gate.report_failure(&e).await;
                Err(ProviderError::BadResponse(e))
            }
        }
    }

    async fn list_ongoing(
        &self,
        call: Call,
        page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        self.releases(
            call,
            "/anime/catalog/releases",
            &[
                ("page", page.max(1).to_string()),
                ("limit", PAGE.to_string()),
                ("f[publish_statuses]", "IS_ONGOING".to_string()),
                ("include", INCLUDE.to_string()),
            ],
        )
        .await
    }

    /// События `dub_ru`: выход русской озвучки по недельному расписанию и по последним вышедшим релизам.
    async fn schedule(&self, call: Call) -> Result<Vec<ScheduleEvent>, ProviderError> {
        let week = self
            .get(
                call,
                "/anime/schedule/week",
                &[("include", SCHEDULE_INCLUDE.to_string())],
            )
            .await?;
        let mut events = parse_schedule(&week)?;
        let latest = self
            .get(
                call,
                "/anime/releases/latest",
                &[
                    ("limit", PAGE.to_string()),
                    ("include", INCLUDE.to_string()),
                ],
            )
            .await?;
        events.extend(parse_latest_events(&latest));
        Ok(events)
    }
}

fn s<'a>(v: &'a Value, ptr: &str) -> Option<&'a str> {
    v.pointer(ptr)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|x| !x.is_empty())
}

fn absolute(origin: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        path.to_string()
    } else if path.starts_with('/') {
        format!("{origin}{path}")
    } else {
        format!("{origin}/{path}")
    }
}

/// Список релизов: либо массив (поиск), либо `{data: [...], meta: {pagination}}` (каталог, пакет, последние).
pub fn parse_release_list(json: &Value, origin: &str) -> Result<Page<SourceTitle>, ProviderError> {
    let (list, has_more) = match json {
        Value::Array(a) => (a, false),
        Value::Object(_) => {
            let list = json.get("data").and_then(Value::as_array).ok_or_else(|| {
                ProviderError::Unavailable("anilibria: no data in response".into())
            })?;
            let cur = json
                .pointer("/meta/pagination/current_page")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            let total = json
                .pointer("/meta/pagination/total_pages")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            (list, cur < total)
        }
        _ => {
            return Err(ProviderError::Unavailable(
                "anilibria: unexpected response shape".into(),
            ));
        }
    };
    let mut page = Page {
        has_more,
        ..Page::default()
    };
    for el in list {
        match parse_release(el, origin) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: el.get("id").map(|v| v.to_string()),
                error,
                payload: strip_streams(el),
            }),
        }
    }
    Ok(page)
}

/// Ответ `GET /anime/franchises/release/{id}`: массив франшиз (у релиза обычно одна, у релиза без франшизы массив пуст). Берётся первая; её
/// `franchise_releases[]` идут в порядке `sort_order` (порядок просмотра), каждый несёт полный релиз, который разбирается как обычная запись:
/// отдельный пакетный запрос не нужен. Релиз, который не разобрался, пропускается (в карантин живой запрос не пишет).
pub fn parse_franchise(json: &Value, origin: &str) -> Result<Franchise, String> {
    let list = json
        .as_array()
        .ok_or("anilibria: franchises is not a list")?;
    let Some(first) = list.first() else {
        return Ok(Franchise::default());
    };
    let items = first
        .get("franchise_releases")
        .and_then(Value::as_array)
        .ok_or("anilibria: no franchise_releases")?;
    let mut sorted: Vec<&Value> = items.iter().collect();
    sorted.sort_by_key(|i| {
        i.get("sort_order")
            .and_then(Value::as_i64)
            .unwrap_or(i64::MAX)
    });
    let mut out = Franchise {
        key: first
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .map(str::to_string),
        name: first
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string),
        ..Franchise::default()
    };
    for (n, item) in sorted.into_iter().enumerate() {
        let Some(release) = item.get("release") else {
            continue;
        };
        let Ok(title) = parse_release(release, origin) else {
            continue;
        };
        out.members.push(FranchiseMember {
            external_id: title.external_id.clone(),
            // у AniLiberty нет «главной» работы: вес убывает по порядку просмотра, название франшизы берётся из `name`
            weight: -(n as i64),
            at: None,
        });
        out.records.push(title);
    }
    Ok(out)
}

/// Копия фрагмента для карантина без полей, которые нельзя хранить (потоки, торренты, плееры).
fn strip_streams(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| {
                    let k = k.to_lowercase();
                    !(k.contains("hls")
                        || k.contains("torrent")
                        || k.contains("magnet")
                        || k.contains("player")
                        || k.contains("rutube")
                        || k.contains("youtube")
                        || k.contains("episodes"))
                })
                .map(|(k, v)| (k.clone(), strip_streams(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(strip_streams).collect()),
        other => other.clone(),
    }
}

pub fn parse_release(el: &Value, origin: &str) -> Result<SourceTitle, String> {
    let id = el
        .get("id")
        .and_then(Value::as_i64)
        .filter(|i| *i > 0)
        .ok_or("release without id")?;
    let main = s(el, "/name/main");
    let english = s(el, "/name/english");
    let orig = english
        .or(main)
        .ok_or_else(|| format!("release {id} without name"))?;
    let mut names = Vec::new();
    if let Some(ru) = main {
        names.push(NameEntry {
            name: ru.into(),
            kind: NameKind::Main,
            lang: Some("ru".into()),
        });
    }
    names.push(NameEntry {
        name: orig.into(),
        kind: NameKind::Orig,
        lang: None,
    });
    // alternative — одна строка со значениями через запятую
    if let Some(alt) = s(el, "/name/alternative") {
        for syn in alt.split(',').map(str::trim).filter(|x| !x.is_empty()) {
            names.push(NameEntry {
                name: syn.into(),
                kind: NameKind::Synonym,
                lang: None,
            });
        }
    }
    let is_ongoing = el.get("is_ongoing").and_then(Value::as_bool);
    // Флаг записи — как у источника (`R18_PLUS` и `is_adult`). Считается ли он голосом «18+», решает единственное место правила — `merge::adult_vote`
    // (AniLiberty голосом не считается: этим рейтингом помечают и этти, и насилие).
    let age_value = s(el, "/age_rating/value");
    let adult = match (
        el.pointer("/age_rating/is_adult").and_then(Value::as_bool),
        age_value,
    ) {
        (Some(true), _) | (_, Some("R18_PLUS")) => Some(true),
        (Some(false), _) => Some(false),
        _ => None,
    };
    let mut cross_ids = Vec::new();
    for (ptr, provider) in [("/shikimori/id", "shikimori"), ("/mal/id", "mal")] {
        if let Some(n) = el.pointer(ptr).and_then(Value::as_i64).filter(|n| *n > 0) {
            cross_ids.push(CrossId {
                provider: provider.into(),
                id: n.to_string(),
            });
        }
    }
    let genres = el
        .get("genres")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(|g| {
                    Some(GenreEntry {
                        key: g.get("id").and_then(Value::as_i64)?.to_string(),
                        name_ru: s(g, "/name").map(str::to_string),
                        name_en: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SourceTitle {
        provider: "anilibria".into(),
        external_id: id.to_string(),
        names,
        kind: s(el, "/type/value").and_then(canonical_kind),
        // is_ongoing — «выходит в стране производства»: японский статус; озвучка (`is_in_production`) к нему не относится.
        release_status: is_ongoing.map(|o| {
            if o {
                ReleaseStatus::Ongoing
            } else {
                ReleaseStatus::Released
            }
        }),
        episodes_total: el
            .get("episodes_total")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from(n).ok()),
        episodes_aired: None,
        duration_min: el
            .get("average_duration_of_episode")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from(n).ok()),
        aired_on: None,
        year: el
            .get("year")
            .and_then(Value::as_i64)
            .filter(|y| (1900..=2100).contains(y))
            .and_then(|y| i32::try_from(y).ok()),
        next_episode_at: None,
        next_episode: None,
        score: site_score(el),
        description: s(el, "/description")
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        poster_url: s(el, "/poster/src")
            .or_else(|| s(el, "/poster/optimized/src"))
            .map(|p| absolute(origin, p)),
        age_rating: age_value.map(str::to_string),
        adult,
        genres,
        popularity: None,
        cross_ids,
        franchise: None,
        url: None,
        ..SourceTitle::default()
    })
}

fn dub_event(release_id: i64, episode: &Value) -> Option<ScheduleEvent> {
    let ordinal = episode
        .get("ordinal")
        .and_then(Value::as_f64)
        .filter(|o| *o >= 0.0)?;
    let at = s(episode, "/published_at")
        .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
        .map(|d| d.with_timezone(&Utc))?;
    Some(ScheduleEvent {
        provider: "anilibria".into(),
        external_id: release_id.to_string(),
        kind: ScheduleKind::DubRu,
        episode: ordinal,
        at,
        precision: TimePrecision::Exact,
    })
}

/// `/anime/schedule/week` → события `dub_ru` по уже опубликованным эпизодам. Будущие эпизоды без точного времени не придумываем.
pub fn parse_schedule(json: &Value) -> Result<Vec<ScheduleEvent>, ProviderError> {
    let list = json
        .as_array()
        .ok_or_else(|| ProviderError::Unavailable("anilibria: schedule is not an array".into()))?;
    Ok(list
        .iter()
        .filter_map(|i| {
            let rid = i.pointer("/release/id").and_then(Value::as_i64)?;
            dub_event(
                rid,
                i.get("published_release_episode")
                    .filter(|e| !e.is_null())?,
            )
        })
        .collect())
}

/// Последние релизы: у каждого `latest_episode` с номером и временем публикации.
pub fn parse_latest_events(json: &Value) -> Vec<ScheduleEvent> {
    let list = match json {
        Value::Array(a) => a.as_slice(),
        _ => json
            .get("data")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]),
    };
    list.iter()
        .filter_map(|r| {
            dub_event(
                r.get("id").and_then(Value::as_i64)?,
                r.get("latest_episode").filter(|e| !e.is_null())?,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SEARCH: &str = include_str!("../../../tests/fixtures/providers/anilibria_search.json");
    const LATEST: &str = include_str!("../../../tests/fixtures/providers/anilibria_latest.json");
    const SCHEDULE: &str =
        include_str!("../../../tests/fixtures/providers/anilibria_schedule.json");
    const ORIGIN: &str = "https://anilibria.top";

    #[test]
    fn live_search_fixture_is_mapped_with_cross_ids_and_russian_names() {
        let page = parse_release_list(&serde_json::from_str(SEARCH).unwrap(), ORIGIN).unwrap();
        assert_eq!(page.items.len(), 2);
        let t = &page.items[0];
        assert_eq!(t.provider, "anilibria");
        assert_eq!(t.cross_id("shikimori"), Some("52299"));
        assert_eq!(t.cross_id("mal"), Some("52299"));
        assert!(
            t.names
                .iter()
                .any(|n| n.kind == NameKind::Main && n.name == "Поднятие уровня в одиночку")
        );
        assert!(
            t.names
                .iter()
                .any(|n| n.kind == NameKind::Orig && n.name == "Ore dake Level Up na Ken")
        );
        assert!(
            t.names.iter().any(|n| n.name == "Solo Leveling"),
            "alternative разобран по запятым"
        );
        assert_eq!(t.kind.as_deref(), Some("tv"));
        assert_eq!(t.release_status, Some(ReleaseStatus::Released));
        assert_eq!(t.episodes_total, Some(12));
        assert_eq!(t.score, Some(9.49), "оценка зрителей AniLiberty");
        assert_eq!(t.adult, Some(false));
        assert_eq!(t.age_rating.as_deref(), Some("R16_PLUS"));
        assert!(
            t.poster_url
                .as_deref()
                .is_some_and(|p| p.starts_with("https://anilibria.top/")),
            "{:?}",
            t.poster_url
        );
        assert!(t.description.is_some());
    }

    #[test]
    fn paged_fixture_reports_more_pages_and_latest_episode_becomes_a_russian_dub_event() {
        let json: Value = serde_json::from_str(LATEST).unwrap();
        let events = parse_latest_events(&json);
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| e.kind == ScheduleKind::DubRu
            && e.provider == "anilibria"
            && e.precision == TimePrecision::Exact));
        assert!(
            events
                .iter()
                .any(|e| e.external_id == "10290" && e.episode == 42.0)
        );
    }

    #[test]
    fn paginated_wrapper_sets_has_more() {
        let wrapped =
            json!({"data": [], "meta": {"pagination": {"current_page": 1, "total_pages": 3}}});
        assert!(parse_release_list(&wrapped, ORIGIN).unwrap().has_more);
        let last =
            json!({"data": [], "meta": {"pagination": {"current_page": 3, "total_pages": 3}}});
        assert!(!parse_release_list(&last, ORIGIN).unwrap().has_more);
        assert!(parse_release_list(&json!("oops"), ORIGIN).is_err());
        assert!(parse_release_list(&json!({"error": 1}), ORIGIN).is_err());
    }

    #[test]
    fn schedule_fixture_never_invents_future_episodes() {
        let events = parse_schedule(&serde_json::from_str(SCHEDULE).unwrap()).unwrap();
        // в сохранённом срезе ни у одного релиза нет уже опубликованного эпизода, выдумывать время нельзя
        assert!(events.is_empty());
        let with = json!([{"release": {"id": 5, "age_rating": {"is_adult": false}}, "published_release_episode": {"ordinal": 3, "published_at": "2026-11-20T10:00:00+00:00"}, "next_release_episode_number": 4},
                          {"release": {"id": 6, "age_rating": {"is_adult": true}}, "published_release_episode": {"ordinal": 1, "published_at": "2026-11-20T10:00:00+00:00"}},
                          {"release": {"id": 7}, "published_release_episode": null},
                          {"release": {"id": 8}, "published_release_episode": {"ordinal": 2, "published_at": "garbage"}}]);
        let events = parse_schedule(&with).unwrap();
        // релиз с рейтингом 18+ (этти, насилие) событие даёт так же, как остальные: скрывает тайтлы только хентай, а он ловится при слиянии
        assert_eq!(events.len(), 2);
        assert_eq!(
            (events[0].external_id.as_str(), events[0].episode),
            ("5", 3.0)
        );
        assert_eq!(events[1].external_id.as_str(), "6");
        assert!(parse_schedule(&json!({"data": []})).is_err());
    }

    #[test]
    fn the_site_score_needs_votes_and_a_sane_value() {
        let sc = |v: Value| site_score(&v);
        assert_eq!(
            sc(json!({"rating": {"average": 8.43, "votes": 178}})),
            Some(8.43)
        );
        assert_eq!(
            sc(json!({"rating": {"average": 0.0, "votes": 0}})),
            None,
            "пустой рейтинг — не оценка «0»"
        );
        assert_eq!(sc(json!({"rating": {"average": 9.0, "votes": 0}})), None);
        assert_eq!(sc(json!({"rating": {"average": 11.0, "votes": 5}})), None);
        assert_eq!(sc(json!({})), None);
    }

    #[test]
    fn adult_votes_from_the_age_rating() {
        let rel = |age: Value| {
            let mut v =
                json!({"id": 1, "name": {"main": "Т", "english": "T"}, "is_ongoing": false});
            v["age_rating"] = age;
            parse_release(&v, ORIGIN).unwrap().adult
        };
        // флаг записи — как у источника; голосом «18+» он не считается (см. merge::adult_vote)
        assert_eq!(
            rel(json!({"value": "R18_PLUS", "is_adult": true})),
            Some(true)
        );
        assert_eq!(rel(json!({"value": "R18_PLUS"})), Some(true));
        assert_eq!(
            rel(json!({"value": "R16_PLUS", "is_adult": false})),
            Some(false)
        );
        assert_eq!(rel(json!(null)), None);
    }

    #[test]
    fn broken_releases_go_to_bad_without_stream_fields() {
        let json = json!([
            {"id": 1, "name": {"main": "Ок"}, "unexpected": [1]},
            {"id": 2},
            {"name": {"main": "без id"}, "episodes": [{"hls_480": "https://x/y.m3u8"}], "torrents": [{"magnet": "magnet:?x"}]}
        ]);
        let page = parse_release_list(&json, ORIGIN).unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.bad.len(), 2);
        let dump = serde_json::to_string(&page.bad.iter().map(|b| &b.payload).collect::<Vec<_>>())
            .unwrap();
        assert!(
            !dump.contains("hls") && !dump.contains("magnet") && !dump.contains("m3u8"),
            "{dump}"
        );
    }

    #[test]
    fn normalized_records_carry_no_stream_or_torrent_data() {
        for fixture in [SEARCH, LATEST] {
            let page = parse_release_list(&serde_json::from_str(fixture).unwrap(), ORIGIN).unwrap();
            let dump = serde_json::to_string(&page.items).unwrap().to_lowercase();
            for forbidden in [
                "hls",
                "m3u8",
                "magnet",
                "torrent",
                "rutube",
                "youtube",
                "external_player",
            ] {
                assert!(!dump.contains(forbidden), "{forbidden}");
            }
        }
        // запрос перечисляет нужные поля: эпизоды и плееры в него не входят
        for field in ["hls", "torrent", "external_player", "rutube", "youtube"] {
            assert!(
                !INCLUDE.contains(field) && !SCHEDULE_INCLUDE.contains(field),
                "{field}"
            );
        }
    }
}
