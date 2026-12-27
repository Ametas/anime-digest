//! Shikimori: GraphQL для каталога (рекомендован документацией, одна выдача содержит и список, и детали), REST 1.0 для публичных списков
//! пользователей (ник → id, `anime_rates`). Условия использования не опубликованы; репозиторий проекта архивирован (docs/providers-research.md).

use super::{ScheduleEvent, ScheduleKind, TimePrecision};
use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};

use super::{
    BadRecord, Call, Capabilities, CrossId, Franchise, FranchiseMember, Gate, GenreEntry,
    ListEntry, ListStatus, MangaCatalog, MediaType, NameEntry, NameKind, NewsItem, Page, Provider,
    ProviderError, ProviderSettings, ReleaseStatus, Screenshot, SourceTitle, read_json, story,
    text::clean_description,
    types::{MANGA_KINDS, canonical_kind},
};

const FIELDS: &str = "id malId name russian english japanese synonyms kind rating score status episodes episodesAired duration \
    airedOn { date } nextEpisodeAt isCensored poster { originalUrl mainUrl } genres { id name russian kind } description \
    statusesStats { status count } franchise origin related { relationKind manga { id } }";
/// То же для манги: главы и тома вместо серий, возрастного рейтинга и расписания нет.
const MANGA_FIELDS: &str = "id malId name russian english japanese synonyms kind score status chapters volumes \
    airedOn { date } isCensored poster { originalUrl mainUrl } genres { id name russian kind } description \
    statusesStats { status count } franchise related { relationKind manga { id } } externalLinks { kind url }";
const PAGE: u32 = 50;
const RATES_PAGE: u32 = 5000;
const MAX_RATES_PAGES: u32 = 20;

pub struct ShikimoriProvider {
    settings: ProviderSettings,
    gate: Gate,
    http: reqwest::Client,
}

impl ShikimoriProvider {
    pub fn new(settings: ProviderSettings, gate: Gate) -> anyhow::Result<Self> {
        let http = super::http_client(&settings)?;
        Ok(Self {
            settings,
            gate,
            http,
        })
    }

    /// Запрос GraphQL: общий для всех выборок разбор статуса и учёт отказов.
    async fn query(&self, call: Call, query: &str) -> Result<Value, ProviderError> {
        let url = format!("{}/api/graphql", self.settings.base_url);
        let body = json!({ "query": query });
        let response = self
            .gate
            .execute(call.class, call.wait, || self.http.post(&url).json(&body))
            .await?;
        if !response.status().is_success() {
            let msg = format!("status {}", response.status());
            self.gate.report_failure(&msg).await;
            return Err(ProviderError::Unavailable(msg));
        }
        read_json(&self.gate, response).await
    }

    async fn graphql(&self, call: Call, args: &str) -> Result<Page<SourceTitle>, ProviderError> {
        self.graphql_of(MediaType::Anime, call, args).await
    }

    async fn graphql_of(
        &self,
        media: MediaType,
        call: Call,
        args: &str,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let fields = match media {
            MediaType::Anime => FIELDS,
            MediaType::Manga => MANGA_FIELDS,
        };
        let json = self
            .query(
                call,
                &format!("{{ {}({args}) {{ {fields} }} }}", root(media)),
            )
            .await?;
        match parse_page_of(media, &json, &self.settings.base_url) {
            Ok(page) => Ok(page),
            Err(e) => {
                self.gate.report_failure(&e.to_string()).await;
                Err(e)
            }
        }
    }

    async fn search_of(
        &self,
        media: MediaType,
        call: Call,
        query: &str,
        page: u32,
        limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let limit = limit.clamp(1, PAGE);
        let args = format!(
            "search: {}, page: {}, limit: {limit}, censored: false",
            gql_string(query),
            page.clamp(1, 100)
        );
        let mut p = self.graphql_of(media, call, &args).await?;
        // GraphQL Shikimori не сообщает о следующей странице: полная страница значит, что она, вероятно, есть.
        p.has_more = p.items.len() + p.bad.len() >= limit as usize;
        drop_adult(&mut p);
        Ok(p)
    }

    /// Связи участников франшизы одним запросом GraphQL: вид и соседи по `sequel`/`prequel` (для `providers::story`).
    async fn story_nodes(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Vec<story::StoryNode>, ProviderError> {
        let ids: Vec<String> = clean_ids(ids).into_iter().take(PAGE as usize).collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let query = format!(
            "{{ animes(ids: {}, limit: {PAGE}, censored: false) {{ id kind related {{ relationKind anime {{ id }} }} }} }}",
            gql_string(&ids.join(","))
        );
        let json = self.query(call, &query).await?;
        parse_story_nodes(&json).map_err(ProviderError::BadResponse)
    }

    async fn get_json(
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
            404 => return Err(ProviderError::NotFound),
            // 401/403 с JSON-ответом самого Shikimori — закрытый список; заглушка защиты от ботов приходит HTML.
            401 | 403 => {
                let is_json = response
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v.contains("json"));
                return if is_json {
                    Err(ProviderError::Forbidden)
                } else {
                    self.gate.report_failure("403 without json").await;
                    Err(ProviderError::Unavailable("status 403".into()))
                };
            }
            s if !(200..300).contains(&s) => {
                let msg = format!("status {s}");
                self.gate.report_failure(&msg).await;
                return Err(ProviderError::Unavailable(msg));
            }
            _ => {}
        }
        read_json(&self.gate, response).await
    }
}

/// Ответ `/api/topics?forum=news` → записи, привязанные к тайтлам вида `media`. Остальные, в том числе о ранобэ и без привязки, пропускаем.
pub fn parse_news(json: &Value, media: MediaType, base: &str) -> Result<Vec<NewsItem>, String> {
    let list = json.as_array().ok_or("news is not an array")?;
    Ok(list
        .iter()
        .filter(|t| t["linked_type"] == linked_type(media))
        .filter_map(|t| {
            let id = t["id"].as_i64()?;
            Some(NewsItem {
                id,
                title: t["topic_title"].as_str()?.trim().to_owned(),
                body: clean_description(t["body"].as_str()?),
                tags: t["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_lowercase))
                    .collect(),
                external_id: t["linked_id"].as_i64()?.to_string(),
                comments: t["comments_count"]
                    .as_i64()
                    .and_then(|n| n.try_into().ok())
                    .unwrap_or(0),
                url: format!("{base}/forum/news/{id}"),
                at: DateTime::parse_from_rfc3339(t["created_at"].as_str()?)
                    .ok()?
                    .with_timezone(&Utc),
            })
        })
        .collect())
}

/// Вид тайтла, как его называет новостной раздел.
fn linked_type(media: MediaType) -> &'static str {
    match media {
        MediaType::Anime => "Anime",
        MediaType::Manga => "Manga",
    }
}

/// Номера манги, связанной так, как названо (`related { relationKind manga { id } }`).
fn manga_ids(related: &[Value], kind: &str) -> Vec<String> {
    let mut ids: Vec<String> = related
        .iter()
        .filter(|r| r["relationKind"] == kind)
        .filter_map(|r| s(r.get("manga")?, "id").map(str::to_string))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Имя списка в GraphQL.
fn root(media: MediaType) -> &'static str {
    match media {
        MediaType::Anime => "animes",
        MediaType::Manga => "mangas",
    }
}

/// Убирает 18+ из поиска и списков. Фильтр самого источника (`censored: true`) не годится: он прячет всё с отметкой `isCensored`, а она бывает и у
/// обычных тайтлов («Тетрадь смерти»). Поэтому просим всё и решаем сами, по жанрам ([`adult_vote`]).
fn drop_adult(page: &mut Page<SourceTitle>) {
    page.items.retain(|t| t.adult != Some(true));
}

/// Голос «18+»: взрослый жанр (эротика у аниме — по рейтингу, `adult::hidden_by_genres`) или рейтинг `rx`. Отметке `isCensored` верим, только когда судить не по чему: жанров нет вовсе, а у манги ещё и нет
/// оценок (у свежей манхвы жанры — заглушка вроде «приключения, романтика», среди неё бывает хентай). `r_plus` не голос: его учитывает слияние
/// по настройке. Проверено на 2700 тайтлах 25.12.2026: взрослых жанров без отметки нет, отметка без них — у обычных тайтлов.
fn adult_vote(
    media: MediaType,
    genres: &[GenreEntry],
    rating: Option<&str>,
    censored: bool,
    rated: bool,
) -> bool {
    let explicit = crate::adult::hidden_by_genres(media, genres, rating);
    let unknown = genres.is_empty() || (!media.is_anime() && !rated);
    explicit || rating == Some("rx") || (censored && unknown)
}

/// Аргументы выборки по идентификаторам; `None` — ни одного пригодного. `censored: false` — взрослые тайтлы нужны, чтобы пометить их 18+
/// (иначе они выглядели бы «ненайденными»).
fn ids_args(ids: &[String]) -> Option<String> {
    let ids: Vec<String> = clean_ids(ids).into_iter().take(PAGE as usize).collect();
    (!ids.is_empty()).then(|| {
        format!(
            "ids: {}, page: 1, limit: {PAGE}, censored: false",
            gql_string(&ids.join(","))
        )
    })
}

fn gql_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// Идентификаторы Shikimori: цифры, у части записей без аналога в MAL — с буквенным префиксом. Остальное отбрасывается.
/// Ответ GraphQL `animes { id kind related { relationKind anime { id } } }` → тайтлы для разбора основной истории: вид и соседи по `sequel`/`prequel`.
pub fn parse_story_nodes(json: &Value) -> Result<Vec<story::StoryNode>, String> {
    let list = json
        .pointer("/data/animes")
        .and_then(Value::as_array)
        .ok_or("shikimori: no animes in relations response")?;
    Ok(list
        .iter()
        .filter_map(|a| {
            let id = a.get("id").and_then(Value::as_str)?.to_string();
            let chain = a
                .get("related")
                .and_then(Value::as_array)
                .map(|rel| {
                    rel.iter()
                        .filter(|r| {
                            matches!(
                                r.get("relationKind").and_then(Value::as_str),
                                Some("sequel" | "prequel")
                            )
                        })
                        .filter_map(|r| r.pointer("/anime/id").and_then(Value::as_str))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            // подчинён другому тайтлу (пересказ полной истории): сам называет её `full_story` или `parent_story`
            let side = a
                .get("related")
                .and_then(Value::as_array)
                .is_some_and(|rel| {
                    rel.iter().any(|r| {
                        matches!(
                            r.get("relationKind").and_then(Value::as_str),
                            Some("full_story" | "parent_story")
                        )
                    })
                });
            Some(story::StoryNode {
                id,
                kind: a.get("kind").and_then(Value::as_str).map(str::to_string),
                chain,
                side,
            })
        })
        .collect())
}

/// Ответ `GET /api/animes/{id}/similar`: массив тайтлов, берём их id по порядку.
fn parse_similar(json: &Value) -> Result<Vec<String>, String> {
    let items = json.as_array().ok_or("similar: not an array")?;
    Ok(items
        .iter()
        .filter_map(|x| match x.get("id")? {
            Value::Number(n) => Some(n.to_string()),
            Value::String(s) => Some(s.clone()),
            _ => None,
        })
        .collect())
}

/// Ответ `GET /api/animes/{id}/franchise`: `nodes[]` с `id`, `weight`, `date`; участники в порядке выхода (по дате, затем по идентификатору).
pub fn parse_franchise(json: &Value) -> Result<Franchise, String> {
    let nodes = json
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or("shikimori: no nodes in franchise")?;
    let mut members: Vec<FranchiseMember> = nodes
        .iter()
        .filter_map(|n| {
            let id = n.get("id").and_then(Value::as_i64).filter(|i| *i > 0)?;
            Some(FranchiseMember {
                external_id: id.to_string(),
                weight: n.get("weight").and_then(Value::as_i64).unwrap_or(0),
                at: n.get("date").and_then(Value::as_i64),
            })
        })
        .collect();
    members.sort_by_key(|m| {
        (
            m.at.unwrap_or(i64::MAX),
            m.external_id.parse::<i64>().unwrap_or(0),
        )
    });
    Ok(Franchise {
        members,
        ..Franchise::default()
    })
}

fn clean_ids(ids: &[String]) -> Vec<String> {
    ids.iter()
        .filter(|i| !i.is_empty() && i.len() <= 16 && i.bytes().all(|b| b.is_ascii_alphanumeric()))
        .cloned()
        .collect()
}

/// REST-календарь содержит ближайшие серии. Часовой пояс берём из ISO 8601.
fn parse_calendar(value: &Value) -> Result<Vec<ScheduleEvent>, ProviderError> {
    let entries = value
        .as_array()
        .ok_or_else(|| ProviderError::BadResponse("calendar: expected array".into()))?;
    let events: Vec<_> = entries
        .iter()
        .filter_map(|row| {
            let id = row["anime"]["id"].as_u64()?;
            let episode = row["next_episode"].as_f64()?;
            if id == 0 || !(0.01..100000.0).contains(&episode) {
                return None;
            }
            Some(ScheduleEvent {
                provider: "shikimori".into(),
                external_id: id.to_string(),
                episode,
                kind: ScheduleKind::AirJp,
                precision: TimePrecision::Exact,
                at: row["next_episode_at"]
                    .as_str()?
                    .parse::<DateTime<Utc>>()
                    .ok()?,
            })
        })
        .collect();
    if events.is_empty() && !entries.is_empty() {
        return Err(ProviderError::BadResponse(
            "calendar: no valid events".into(),
        ));
    }
    Ok(events)
}

#[test]
fn calendar_preserves_episode_and_offset() {
    let rows=parse_calendar(&json!([{},{"anime":{"id":61578},"next_episode":11,"next_episode_at":"2026-12-19T18:55:00+03:00"}])).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].external_id, "61578");
    assert_eq!(rows[0].episode, 11.);
    assert_eq!(rows[0].at.to_rfc3339(), "2026-12-19T15:55:00+00:00");
    assert!(parse_calendar(&json!([{}])).is_err());
}

#[async_trait]
impl MangaCatalog for ShikimoriProvider {
    async fn manga_list(&self, call: Call, user: &str) -> Result<Page<ListEntry>, ProviderError> {
        self.list_of(MediaType::Manga, call, user).await
    }

    async fn search_manga(
        &self,
        call: Call,
        query: &str,
        page: u32,
        limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        self.search_of(MediaType::Manga, call, query, page, limit)
            .await
    }

    async fn popular_manga(
        &self,
        call: Call,
        page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        self.popular_of(MediaType::Manga, call, page).await
    }

    async fn get_manga(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Page<SourceTitle>, ProviderError> {
        match ids_args(ids) {
            Some(args) => self.graphql_of(MediaType::Manga, call, &args).await,
            None => Ok(Page::default()),
        }
    }
}

#[async_trait]
impl Provider for ShikimoriProvider {
    fn manga(&self) -> Option<&dyn MangaCatalog> {
        Some(self)
    }

    async fn schedule(&self, call: Call) -> Result<Vec<ScheduleEvent>, ProviderError> {
        parse_calendar(&self.get_json(call, "/api/calendar", &[]).await?)
    }

    fn code(&self) -> &'static str {
        "shikimori"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            search: true,
            batch_get: true,
            list_ongoing: true,
            bulk_crawl: self.settings.bulk_crawl,
            schedule_jp: true,
            schedule_ru_dub: false,
            user_lists: true,
            russian_titles: true,
            images: true,
            adult_flag: true,
            cross_ids: true,
            franchises: true,
            franchise_in_search: true,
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
        self.search_of(MediaType::Anime, call, query, page, limit)
            .await
    }

    /// Состав франшизы: REST `GET /api/animes/{id}/franchise` (граф связей нам не нужен, берём узлы). Участников дальше запрашивают пакетом `get_many`.
    async fn franchise(&self, call: Call, external_id: &str) -> Result<Franchise, ProviderError> {
        let ids = clean_ids(&[external_id.to_string()]);
        let Some(id) = ids
            .first()
            .filter(|i| i.bytes().all(|b| b.is_ascii_digit()))
        else {
            return Err(ProviderError::NotFound);
        };
        let url = format!("{}/api/animes/{id}/franchise", self.settings.base_url);
        let response = self
            .gate
            .execute(call.class, call.wait, || self.http.get(&url))
            .await?;
        match response.status().as_u16() {
            404 => return Err(ProviderError::NotFound),
            s if !(200..300).contains(&s) => {
                let msg = format!("status {s}");
                self.gate.report_failure(&msg).await;
                return Err(ProviderError::Unavailable(msg));
            }
            _ => {}
        }
        let json = read_json(&self.gate, response).await?;
        let mut fr = parse_franchise(&json).map_err(ProviderError::BadResponse)?;
        // связи между участниками (`sequel`/`prequel` и прочие) нужны, чтобы отделить основную историю; без них (сбой запроса) правило по виду
        let order: Vec<String> = fr.members.iter().map(|m| m.external_id.clone()).collect();
        match self.story_nodes(call, &order).await {
            Ok(nodes) => fr.main = story::main_story(&nodes, &order),
            Err(e) => {
                tracing::warn!(error = %e, "shikimori: franchise relations unavailable, using the kind rule")
            }
        }
        Ok(fr)
    }

    /// «С этим смотрят»: REST `GET /api/animes/{id}/similar`, массив тайтлов в порядке Shikimori.
    async fn news(&self, media: MediaType, call: Call) -> Result<Vec<NewsItem>, ProviderError> {
        let query = [
            ("forum", "news".into()),
            ("linked_type", linked_type(media).into()),
            ("limit", "30".into()),
        ];
        let json = self.get_json(call, "/api/topics", &query).await?;
        parse_news(&json, media, &self.settings.base_url).map_err(ProviderError::BadResponse)
    }

    async fn articles(
        &self,
        media: MediaType,
        call: Call,
        external_id: &str,
    ) -> Result<Vec<String>, ProviderError> {
        let ids = clean_ids(&[external_id.to_owned()]);
        let Some(id) = ids.first() else {
            return Err(ProviderError::NotFound);
        };
        let query = format!(
            "{{ {}(ids: {}, limit: 1, censored: false) {{ externalLinks {{ kind url }} }} }}",
            root(media),
            gql_string(id)
        );
        let json = self.query(call, &query).await?;
        let links = json["data"][root(media)][0]["externalLinks"].as_array();
        Ok(links
            .into_iter()
            .flatten()
            .filter(|l| l["kind"] == "wikipedia")
            .filter_map(|l| l["url"].as_str().map(str::to_owned))
            .collect())
    }

    async fn similar(
        &self,
        media: MediaType,
        call: Call,
        external_id: &str,
    ) -> Result<Vec<String>, ProviderError> {
        if external_id.is_empty() || !external_id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(ProviderError::NotFound);
        }
        let json = self
            .get_json(
                call,
                &format!("/api/{}/{external_id}/similar", root(media)),
                &[],
            )
            .await?;
        parse_similar(&json).map_err(ProviderError::BadResponse)
    }

    async fn screenshots(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<HashMap<String, Vec<Screenshot>>, ProviderError> {
        let Some(args) = ids_args(ids) else {
            return Ok(HashMap::new());
        };
        let json = self
            .query(
                call,
                &format!("{{ animes({args}) {{ id screenshots {{ id originalUrl x332Url }} }} }}"),
            )
            .await?;
        Ok(parse_screenshots(graphql_list(MediaType::Anime, &json)?))
    }

    async fn get_many(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Page<SourceTitle>, ProviderError> {
        match ids_args(ids) {
            Some(args) => self.graphql(call, &args).await,
            None => Ok(Page::default()),
        }
    }

    async fn list_ongoing(
        &self,
        call: Call,
        page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let args = format!(
            "status: \"ongoing,anons\", order: popularity, page: {}, limit: {PAGE}, censored: false",
            page.max(1)
        );
        let mut p = self.graphql(call, &args).await?;
        p.has_more = p.items.len() + p.bad.len() >= PAGE as usize;
        drop_adult(&mut p);
        Ok(p)
    }

    async fn list_popular(
        &self,
        call: Call,
        page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        self.popular_of(MediaType::Anime, call, page).await
    }

    async fn user_list(&self, call: Call, user: &str) -> Result<Page<ListEntry>, ProviderError> {
        self.list_of(MediaType::Anime, call, user).await
    }
}

impl ShikimoriProvider {
    /// Страница популярного в разделе, если массовый обход разрешён.
    async fn popular_of(
        &self,
        media: MediaType,
        call: Call,
        page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        if !self.settings.bulk_crawl {
            return Err(ProviderError::Unsupported("bulk_crawl"));
        }
        let args = format!(
            "order: popularity, page: {}, limit: {PAGE}, censored: false",
            page.max(1)
        );
        let mut p = self.graphql_of(media, call, &args).await?;
        p.has_more = p.items.len() + p.bad.len() >= PAGE as usize;
        drop_adult(&mut p);
        Ok(p)
    }

    /// Публичный список раздела по нику.
    async fn list_of(
        &self,
        media: MediaType,
        call: Call,
        user: &str,
    ) -> Result<Page<ListEntry>, ProviderError> {
        // Ник кодируется как сегмент пути; `is_nickname=1` — искать по нику, а не по числовому id.
        let profile = self
            .get_json(
                call,
                &format!("/api/users/{}", encode_segment(user)),
                &[("is_nickname", "1".into())],
            )
            .await?;
        let user_id = profile
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| ProviderError::BadResponse("user without id".into()))?;
        // 18+ среди строк списка решается по деталям тайтла, когда импорт дойдёт до него: в самом списке жанров нет.
        self.rates(media, call, user_id).await
    }

    async fn rates(
        &self,
        media: MediaType,
        call: Call,
        user_id: i64,
    ) -> Result<Page<ListEntry>, ProviderError> {
        let mut out = Page::default();
        for page in 1..=MAX_RATES_PAGES {
            let query = [
                ("page", page.to_string()),
                ("limit", RATES_PAGE.to_string()),
            ];
            let json = self
                .get_json(
                    call,
                    &format!("/api/users/{user_id}/{}_rates", media.as_str()),
                    &query,
                )
                .await?;
            let rows = json
                .as_array()
                .ok_or_else(|| ProviderError::BadResponse("rates is not an array".into()))?;
            for row in rows {
                match parse_rate_of(media, row) {
                    Ok(e) => out.items.push(e),
                    Err(error) => out.bad.push(BadRecord {
                        external_id: row[media.as_str()].get("id").map(|v| v.to_string()),
                        error,
                        payload: row.clone(),
                    }),
                }
            }
            if rows.len() < RATES_PAGE as usize {
                return Ok(out);
            }
        }
        Ok(out)
    }
}

/// Процентное кодирование сегмента пути (ник может содержать пробелы, кириллицу и т. п.).
fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Разбор страницы GraphQL: ошибки GraphQL (HTTP 200 с полем `errors`) — сбой источника; битые записи — в `bad`, остальные принимаются.
pub fn parse_page(json: &Value, base: &str) -> Result<Page<SourceTitle>, ProviderError> {
    parse_page_of(MediaType::Anime, json, base)
}

/// Список тайтлов из ответа GraphQL; ошибки запроса и пустое тело — отказ источника.
fn graphql_list(media: MediaType, json: &Value) -> Result<&Vec<Value>, ProviderError> {
    if let Some(errors) = json
        .get("errors")
        .and_then(Value::as_array)
        .filter(|e| !e.is_empty())
    {
        let msg = errors
            .iter()
            .filter_map(|e| e.get("message").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(ProviderError::Unavailable(format!("graphql: {msg}")));
    }
    json.pointer(&format!("/data/{}", root(media)))
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::Unavailable("graphql: empty data".into()))
}

fn parse_screenshots(list: &[Value]) -> HashMap<String, Vec<Screenshot>> {
    let text = |v: &Value, key: &str| v[key].as_str().map(str::to_owned);
    list.iter()
        .filter_map(|title| {
            let shots = title["screenshots"]
                .as_array()?
                .iter()
                .filter_map(|s| {
                    let url = text(s, "originalUrl")?;
                    Some(Screenshot {
                        id: text(s, "id")?,
                        preview: text(s, "x332Url").unwrap_or_else(|| url.clone()),
                        url,
                    })
                })
                .collect();
            Some((text(title, "id")?, shots))
        })
        .collect()
}

pub fn parse_page_of(
    media: MediaType,
    json: &Value,
    base: &str,
) -> Result<Page<SourceTitle>, ProviderError> {
    let mut page = Page::default();
    for el in graphql_list(media, json)? {
        match parse_title_of(media, el, base) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: el.get("id").and_then(Value::as_str).map(str::to_string),
                error,
                payload: el.clone(),
            }),
        }
    }
    Ok(page)
}

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|x| !x.is_empty())
}

fn int(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(Value::as_i64)
}

/// Число больше нуля: ноль у Shikimori значит «неизвестно» (так отвечают выходящая манга и анонсы).
fn positive(v: &Value, key: &str) -> Option<i32> {
    int(v, key)
        .filter(|n| *n > 0)
        .and_then(|n| i32::try_from(n).ok())
}

fn absolute(base: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        path.to_string()
    } else if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/{path}")
    }
}

/// Одна запись GraphQL → нормализованная. Обязательны только `id` и `name`; всё остальное — по возможности.
pub fn parse_title(el: &Value, base: &str) -> Result<SourceTitle, String> {
    parse_title_of(MediaType::Anime, el, base)
}

pub fn parse_title_of(media: MediaType, el: &Value, base: &str) -> Result<SourceTitle, String> {
    let id = s(el, "id").ok_or("title without id")?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(format!("bad title id {id:?}"));
    }
    let name = s(el, "name").ok_or_else(|| format!("title {id} without name"))?;
    let mut names = Vec::new();
    if let Some(ru) = s(el, "russian") {
        names.push(NameEntry {
            name: ru.into(),
            kind: NameKind::Main,
            lang: Some("ru".into()),
        });
    }
    names.push(NameEntry {
        name: name.into(),
        kind: NameKind::Orig,
        lang: None,
    });
    for (key, lang) in [("english", "en"), ("japanese", "ja")] {
        if let Some(n) = s(el, key).filter(|n| *n != name) {
            names.push(NameEntry {
                name: n.into(),
                kind: NameKind::Synonym,
                lang: Some(lang.into()),
            });
        }
    }
    if let Some(list) = el.get("synonyms").and_then(Value::as_array) {
        for syn in list
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|x| !x.is_empty())
        {
            names.push(NameEntry {
                name: syn.into(),
                kind: NameKind::Synonym,
                lang: None,
            });
        }
    }

    let release_status = match s(el, "status") {
        Some("anons") => Some(ReleaseStatus::Anons),
        Some("ongoing") => Some(ReleaseStatus::Ongoing),
        Some("released") => Some(ReleaseStatus::Released),
        Some("paused") => Some(ReleaseStatus::Paused),
        Some("discontinued") => Some(ReleaseStatus::Discontinued),
        _ => None,
    };
    let rating = s(el, "rating").filter(|r| *r != "none");
    let censored = el.get("isCensored").and_then(Value::as_bool);
    let genres: Vec<GenreEntry> = el
        .get("genres")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|g| {
                    Some(GenreEntry {
                        key: s(g, "id")?.to_string(),
                        name_ru: s(g, "russian").map(str::to_string),
                        name_en: s(g, "name").map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let score = el
        .get("score")
        .and_then(Value::as_f64)
        .filter(|x| *x > 0.0 && *x <= 10.0);
    let adult = Some(adult_vote(
        media,
        &genres,
        rating,
        censored == Some(true),
        score.is_some(),
    ));

    // у манги важны продолжения, у аниме — первоисточник; связи у обоих в одном поле
    let related = |of: MediaType| {
        (media == of)
            .then(|| el.get("related").and_then(Value::as_array))
            .flatten()
    };
    Ok(SourceTitle {
        provider: "shikimori".into(),
        external_id: id.to_string(),
        names,
        media,
        kind: match media {
            MediaType::Anime => s(el, "kind").and_then(canonical_kind),
            MediaType::Manga => s(el, "kind")
                .filter(|k| MANGA_KINDS.contains(k))
                .map(str::to_string),
        },
        release_status,
        episodes_total: positive(el, "episodes"),
        chapters_total: positive(el, "chapters"),
        volumes_total: positive(el, "volumes"),
        episodes_aired: int(el, "episodesAired")
            .and_then(|n| i32::try_from(n).ok())
            .map(|n| n.max(0)),
        duration_min: positive(el, "duration"),
        year: None,
        aired_on: el
            .pointer("/airedOn/date")
            .and_then(Value::as_str)
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()),
        next_episode_at: s(el, "nextEpisodeAt")
            .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
            .map(|d| d.with_timezone(&Utc)),
        // у Shikimori номера следующей серии нет: это вышедшие + 1 (есть, только если известно время)
        next_episode: s(el, "nextEpisodeAt").and_then(|_| {
            int(el, "episodesAired")
                .and_then(|n| i32::try_from(n).ok())
                .map(|n| n.max(0) + 1)
        }),
        score,
        description: s(el, "description")
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        poster_url: el
            .get("poster")
            .and_then(|p| s(p, "originalUrl").or_else(|| s(p, "mainUrl")))
            .filter(|p| !p.contains("missing_original"))
            .map(|p| absolute(base, p)),
        age_rating: rating.map(str::to_string),
        adult,
        genres,
        popularity: el
            .get("statusesStats")
            .and_then(Value::as_array)
            .map(|st| {
                st.iter()
                    .filter_map(|x| x.get("count").and_then(Value::as_i64))
                    .sum::<i64>()
            })
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0),
        cross_ids: s(el, "malId")
            .map(|m| {
                vec![CrossId {
                    provider: "mal".into(),
                    id: m.into(),
                }]
            })
            .unwrap_or_default(),
        franchise: s(el, "franchise").map(str::to_string),
        sequels: related(MediaType::Manga).map(|r| manga_ids(r, "sequel")),
        adapted_from: related(MediaType::Anime).map(|r| manga_ids(r, "adaptation")),
        origin: s(el, "origin").map(str::to_string),
        chapters_id: (media == MediaType::Manga)
            .then(|| el.get("externalLinks").and_then(Value::as_array))
            .flatten()
            .map(|links| {
                let mut ids = links
                    .iter()
                    .filter_map(|l| super::mangaupdates::series_id_of(s(l, "url")?));
                ids.next().unwrap_or_default()
            }),
        url: Some(match media {
            MediaType::Anime => format!("{base}/animes/{id}"),
            MediaType::Manga => format!("{base}/mangas/{id}"),
        }),
    })
}

/// Запись списка пользователя (REST `anime_rates`).
pub fn parse_rate(row: &Value) -> Result<ListEntry, String> {
    parse_rate_of(MediaType::Anime, row)
}

/// То же для раздела: у манги (`manga_rates`, в том же списке и ранобэ) прогресс — главы, тома отдельно.
pub fn parse_rate_of(media: MediaType, row: &Value) -> Result<ListEntry, String> {
    let id = row[media.as_str()]
        .get("id")
        .and_then(|v| {
            v.as_i64()
                .map(|n| n.to_string())
                .or_else(|| v.as_str().map(str::to_string))
        })
        .ok_or("rate without a title id")?;
    let status = match row.get("status").and_then(Value::as_str) {
        Some("planned") => ListStatus::Planned,
        Some("watching" | "rewatching") => ListStatus::Watching,
        Some("completed") => ListStatus::Completed,
        Some("on_hold") => ListStatus::OnHold,
        Some("dropped") => ListStatus::Dropped,
        other => return Err(format!("unknown rate status {other:?}")),
    };
    let score = row.get("score").and_then(Value::as_i64).unwrap_or(0);
    let count = |key: &str| int(row, key).unwrap_or(0).clamp(0, i32::MAX as i64) as i32;
    Ok(ListEntry {
        external_id: id,
        status,
        progress: count(match media {
            MediaType::Anime => "episodes",
            MediaType::Manga => "chapters",
        }),
        volumes: if media.is_anime() {
            0
        } else {
            count("volumes")
        },
        rating: (1..=10).contains(&score).then_some(score as i16),
        note: row
            .get("text")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        adult: None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn similar_keeps_the_source_order_of_ids() {
        let json =
            serde_json::json!([{"id": 11757, "name": "SAO"}, {"id": "z52299"}, {"name": "без id"}]);
        assert_eq!(super::parse_similar(&json).unwrap(), ["11757", "z52299"]);
        assert!(super::parse_similar(&serde_json::json!({"error": 1})).is_err());
    }

    use super::*;

    const SEARCH: &str = include_str!("../../../tests/fixtures/providers/shikimori_search.json");
    const IDS: &str = include_str!("../../../tests/fixtures/providers/shikimori_ids.json");
    const BASE: &str = "https://shikimori.io";

    fn search() -> Page<SourceTitle> {
        parse_page(&serde_json::from_str(SEARCH).unwrap(), BASE).unwrap()
    }

    #[test]
    fn live_search_fixture_is_mapped_to_the_canonical_form() {
        let page = search();
        assert_eq!(page.items.len(), 3);
        assert!(page.bad.is_empty());
        let t = page
            .items
            .iter()
            .find(|t| t.external_id == "52299")
            .unwrap();
        assert_eq!(t.provider, "shikimori");
        assert_eq!(t.kind.as_deref(), Some("tv"));
        assert_eq!(t.release_status, Some(ReleaseStatus::Released));
        assert_eq!(t.episodes_total, Some(12));
        assert_eq!(t.franchise.as_deref(), Some("solo_leveling"));
        assert_eq!(t.cross_id("mal"), Some("52299"));
        assert_eq!(t.adult, Some(false));
        assert!(
            t.names
                .iter()
                .any(|n| n.kind == NameKind::Main && n.name == "Поднятие уровня в одиночку")
        );
        assert!(
            t.poster_url
                .as_deref()
                .is_some_and(|p| p.starts_with("https://"))
        );
        assert!(t.score.is_some() && t.description.is_some() && !t.genres.is_empty());
        assert_eq!(t.url.as_deref(), Some("https://shikimori.io/animes/52299"));
        assert!(t.is_displayable());
    }

    #[test]
    fn ids_fixture_parses_and_every_record_has_a_mal_cross_id() {
        let page = parse_page(&serde_json::from_str(IDS).unwrap(), BASE).unwrap();
        assert_eq!(page.items.len(), 2);
        assert!(
            page.items
                .iter()
                .all(|t| t.cross_id("mal") == Some(t.external_id.as_str()))
        );
    }

    #[test]
    fn graphql_errors_are_a_failure_and_empty_data_too() {
        let err = parse_page(
            &json!({"errors": [{"message": "Field 'x' doesn't exist"}]}),
            BASE,
        )
        .unwrap_err();
        assert!(matches!(err, ProviderError::Unavailable(m) if m.contains("doesn't exist")));
        assert!(parse_page(&json!({"data": {}}), BASE).is_err());
        assert!(parse_page(&json!({}), BASE).is_err());
    }

    #[test]
    fn broken_records_go_to_bad_and_the_rest_survive() {
        let json = json!({"data": {"animes": [
            {"id": "1", "name": "Ok", "status": "released", "brand_new": [1, 2]},
            {"id": "2"},
            {"name": "No id"},
            {"id": "bad id!", "name": "X"},
            {"id": "z3", "name": "Prefixed", "status": "teapot", "episodes": "many", "score": "x"}
        ]}});
        let page = parse_page(&json, BASE).unwrap();
        assert_eq!(
            page.items
                .iter()
                .map(|t| t.external_id.as_str())
                .collect::<Vec<_>>(),
            ["1", "z3"]
        );
        assert_eq!(page.bad.len(), 3);
        let z = &page.items[1];
        assert_eq!(
            z.release_status, None,
            "неизвестный статус не придумывается"
        );
        assert_eq!(z.episodes_total, None);
        assert!(!z.is_displayable());
    }

    #[test]
    fn adult_votes_come_from_censorship_rating_and_genres() {
        let base = json!({"id": "9", "name": "T", "status": "released"});
        let mut censored = base.clone();
        censored["isCensored"] = json!(true);
        assert_eq!(parse_title(&censored, BASE).unwrap().adult, Some(true));
        let mut rx = base.clone();
        rx["rating"] = json!("rx");
        assert_eq!(parse_title(&rx, BASE).unwrap().adult, Some(true));
        let mut genre = base.clone();
        genre["genres"] = json!([{"id": "12", "name": "Hentai", "russian": "Хентай"}]);
        assert_eq!(parse_title(&genre, BASE).unwrap().adult, Some(true));
        let mut r_plus = base.clone();
        r_plus["rating"] = json!("r_plus");
        assert_eq!(
            parse_title(&r_plus, BASE).unwrap().adult,
            Some(false),
            "r_plus учитывает слияние по настройке"
        );
        assert_eq!(
            parse_title(&r_plus, BASE).unwrap().age_rating.as_deref(),
            Some("r_plus")
        );
    }

    #[test]
    fn episodes_zero_means_unknown_and_missing_poster_is_dropped() {
        let t = parse_title(
            &json!({"id": "21", "name": "One Piece", "status": "ongoing", "episodes": 0, "episodesAired": 1100,
                    "poster": {"originalUrl": "/assets/globals/missing_original.jpg"}}),
            BASE,
        )
        .unwrap();
        assert_eq!(t.episodes_total, None);
        assert_eq!(t.episodes_aired, Some(1100));
        assert_eq!(t.poster_url, None);
    }

    #[test]
    fn user_rates_are_mapped_and_unknown_statuses_are_bad() {
        let rate = |v: Value| parse_rate(&v);
        let e = rate(json!({"anime": {"id": 202}, "status": "rewatching", "score": 9, "episodes": 4, "text": " hi "})).unwrap();
        assert_eq!(
            (
                e.external_id.as_str(),
                e.status,
                e.progress,
                e.rating,
                e.note.as_deref()
            ),
            ("202", ListStatus::Watching, 4, Some(9), Some("hi"))
        );
        assert_eq!(
            rate(json!({"anime": {"id": 1}, "status": "planned", "score": 0, "episodes": 0}))
                .unwrap()
                .rating,
            None
        );
        assert!(rate(json!({"anime": {"id": 1}, "status": "weird"})).is_err());
        assert!(rate(json!({"status": "planned"})).is_err());
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/providers/shikimori_user_rates.json"
        ))
        .unwrap();
        assert!(fixture["data"]["userRates"].as_array().is_some());
    }

    #[test]
    fn nicknames_are_percent_encoded_and_ids_are_sanitized() {
        assert_eq!(encode_segment("a b/c?"), "a%20b%2Fc%3F");
        assert_eq!(encode_segment("ё"), "%D1%91");
        assert_eq!(
            clean_ids(&[
                "21".into(),
                "z5".into(),
                "1,2".into(),
                "".into(),
                "a b".into()
            ]),
            ["21", "z5"]
        );
    }

    #[test]
    fn news_keep_only_records_of_the_asked_kind_without_markup() {
        let raw = json!([
            {"id": 5, "topic_title": "Анонс «X»", "linked_type": "Anime", "linked_id": 63751, "comments_count": 38,
             "body": "Сериал «[anime=63751]Кресло[/anime]» получит [b]второй сезон[/b].\n\n[replies=143]",
             "tags": ["Аниме", "анонс"], "created_at": "2026-12-21T11:28:43.300+03:00"},
            {"id": 6, "topic_title": "Манга", "linked_type": "Manga", "linked_id": 1, "body": "x", "created_at": "2026-12-21T11:28:43+03:00"},
            {"id": 7, "topic_title": "Без привязки", "linked_type": null, "body": "x", "created_at": "2026-12-21T11:28:43+03:00"},
        ]);
        let news = parse_news(&raw, MediaType::Anime, "https://source.example").unwrap();
        assert_eq!(news.len(), 1);
        assert_eq!(news[0].body, "Сериал «Кресло» получит второй сезон.");
        assert_eq!(
            (news[0].external_id.as_str(), news[0].comments),
            ("63751", 38)
        );
        assert_eq!(news[0].tags, ["аниме", "анонс"]);
        assert_eq!(news[0].url, "https://source.example/forum/news/5");
        assert_eq!(news[0].at.to_rfc3339(), "2026-12-21T08:28:43.300+00:00");
        let manga = parse_news(&raw, MediaType::Manga, "x").unwrap();
        assert_eq!((manga.len(), manga[0].id), (1, 6));
        assert!(parse_news(&json!({}), MediaType::Anime, "x").is_err());
    }

    /// Живые ответы от 25.12.2026, сокращённые: «Берсерк» выходит (глав 0), «Vagabond» приостановлен, ранобэ приходит тем же списком.
    #[test]
    fn manga_is_parsed_with_chapters_volumes_and_its_own_kinds() {
        let json = json!({"data": {"mangas": [
            {"id": "2", "malId": "2", "name": "Berserk", "russian": "Берсерк", "kind": "manga", "score": 9.46, "status": "ongoing",
             "chapters": 0, "volumes": 0, "airedOn": {"date": "1989-08-25"}, "isCensored": false, "genres": [],
             "related": [{"relationKind": "sequel", "manga": {"id": "7"}}, {"relationKind": "spin_off", "manga": {"id": "8"}}, {"relationKind": "sequel", "manga": null}],
             "externalLinks": [{"kind": "wikipedia", "url": "https://en.wikipedia.org/wiki/Berserk"}, {"kind": "mangaupdates", "url": "https://www.mangaupdates.com/series/njeqwry"}]},
            {"id": "656", "name": "Vagabond", "kind": "manga", "status": "paused", "chapters": 327, "volumes": 37, "isCensored": false},
            {"id": "669", "name": "HOTD", "kind": "tv", "status": "discontinued", "chapters": 33, "volumes": 7, "isCensored": true},
            {"id": "70261", "name": "Mushoku Tensei", "kind": "light_novel", "status": "released", "chapters": 330, "volumes": 26},
        ]}});
        let page = parse_page_of(MediaType::Manga, &json, BASE).unwrap();
        let [berserk, vagabond, hotd, novel] = page.items.as_slice() else {
            panic!("{page:?}");
        };
        assert!(page.items.iter().all(|t| t.media == MediaType::Manga));
        assert_eq!(berserk.sequels.as_deref(), Some(&["7".to_string()][..]));
        assert_eq!(berserk.chapters_id.as_deref(), Some("51239621230"));
        assert_eq!(vagabond.sequels, None, "о связях источник не сказал");
        assert_eq!(
            (berserk.chapters_total, berserk.volumes_total),
            (None, None),
            "ноль значит «неизвестно»"
        );
        assert_eq!(berserk.adult, Some(false));
        assert_eq!(berserk.url, Some(format!("{BASE}/mangas/2")));
        assert_eq!(vagabond.release_status, Some(ReleaseStatus::Paused));
        assert_eq!(
            (vagabond.chapters_total, vagabond.volumes_total),
            (Some(327), Some(37))
        );
        assert_eq!(hotd.release_status, Some(ReleaseStatus::Discontinued));
        assert_eq!((hotd.adult, hotd.kind.as_deref()), (Some(true), None));
        assert_eq!(novel.kind.as_deref(), Some("light_novel"));
        assert_eq!(novel.episodes_total, None);
    }

    /// Поле вида не должно менять отпечаток уже сохранённых записей аниме, а старая запись без поля читается как аниме.
    #[test]
    fn stored_anime_records_do_not_change_because_of_manga() {
        let anime = SourceTitle::default();
        let v = serde_json::to_value(&anime).unwrap();
        assert!(
            v.get("media").is_none() && v.get("chapters_total").is_none(),
            "{v}"
        );
        let back: SourceTitle = serde_json::from_value(v).unwrap();
        assert_eq!(back.media, MediaType::Anime);
    }

    /// Живой ответ `manga_rates` от 25.12.2026, сокращённый: в одном списке с мангой приходит и ранобэ, раздел `anime` пуст.
    #[test]
    fn a_manga_rate_keeps_chapters_and_volumes() {
        let row = json!({"id": 26019, "score": 8, "status": "watching", "episodes": null, "volumes": 3, "chapters": 178, "text": null,
            "anime": null, "manga": {"id": 105, "name": "Kekkaishi", "kind": "light_novel", "chapters": 345}});
        let e = parse_rate_of(MediaType::Manga, &row).unwrap();
        assert_eq!(e.external_id, "105");
        assert_eq!((e.progress, e.volumes, e.rating), (178, 3, Some(8)));
        assert!(
            parse_rate(&row).is_err(),
            "манга в список аниме не попадает"
        );
    }

    /// Живые ответы от 25.12.2026: отметка `isCensored` стоит и у «Тетради смерти», и у «Идеального парня», а решают жанры.
    #[test]
    fn genres_decide_what_is_adult_and_the_censored_mark_only_when_they_are_unknown() {
        let vote = |media, rating: &str, score: f64, genres: &[&str]| {
            let genres: Vec<Value> = genres
                .iter()
                .map(|g| json!({"id": "1", "name": g, "russian": "x", "kind": "genre"}))
                .collect();
            let el = json!({"id": "1535", "name": "T", "kind": "tv", "status": "released", "isCensored": true,
                "rating": rating, "score": score, "genres": genres});
            parse_title_of(media, &el, BASE).unwrap().adult.unwrap()
        };
        use MediaType::{Anime, Manga};
        // «Тетрадь смерти» и «Мурсьелаго» (анонс: ни рейтинга, ни оценок)
        assert!(!vote(Anime, "r", 8.6, &["Shounen", "Suspense"]));
        assert!(!vote(Anime, "none", 0.0, &["Action", "Girls Love", "Gore"]));
        assert!(!vote(Anime, "r_plus", 7.0, &["Ecchi"]));
        assert!(vote(Anime, "pg_13", 8.0, &["Drama", "Yaoi"]));
        assert!(vote(Anime, "rx", 6.0, &["Comedy"]));
        assert!(vote(Anime, "none", 0.0, &[]), "судить не по чему");
        // «Идеальный парень»; эротика; свежая манхва с жанрами-заглушками
        assert!(!vote(Manga, "none", 7.67, &["Comedy", "Shoujo"]));
        assert!(vote(Manga, "none", 7.5, &["Seinen", "Erotica"]));
        assert!(vote(Manga, "none", 0.0, &["Adventure", "Romance"]));
    }
}
