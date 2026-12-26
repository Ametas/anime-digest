//! AniList: GraphQL `https://graphql.anilist.co`, публичные чтения без токена. Фактический лимит сейчас 30 запросов в минуту
//! (заявлено 90); условия: бесплатно до $150 выручки в месяц, запрет массового сбора и «конкурирующих трекеров»
//! (docs/providers-research.md), поэтому источник работает по требованию (поиск, пакет по id, расписание), без обхода каталога.

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};

use super::{
    BadRecord, Call, Capabilities, CrossId, Franchise, FranchiseMember, Gate, GenreEntry,
    ListEntry, ListStatus, NameEntry, NameKind, Page, Provider, ProviderError, ProviderSettings,
    ReleaseStatus, ScheduleEvent, ScheduleKind, SourceTitle, TimePrecision, read_json, story,
    text::clean_description, types::canonical_kind,
};

const MEDIA_FIELDS: &str = "id idMal title { romaji english native } synonyms format status episodes duration isAdult genres \
    seasonYear startDate { year month day } averageScore popularity description(asHtml: false) coverImage { large } \
    nextAiringEpisode { episode airingAt } siteUrl";
const PAGE: u32 = 50;

/// Связи, по которым аниме считаются одной франшизой. Не берём `CHARACTER` (общие персонажи сшивают несвязанные франшизы), `OTHER`, `ADAPTATION`, `SOURCE` (манга) и `CONTAINS`.
const FRANCHISE_RELATIONS: [&str; 8] = [
    "PREQUEL",
    "SEQUEL",
    "PARENT",
    "SIDE_STORY",
    "SPIN_OFF",
    "ALTERNATIVE",
    "SUMMARY",
    "COMPILATION",
];
/// Предел обхода связей: участников франшизы и запросов (по одному на уровень). У AniList нет запроса «вся франшиза»: граф обходится по уровням,
/// на каждом уровне все новые аниме берутся одним пакетным запросом.
const FRANCHISE_MAX_TITLES: usize = 40;
const FRANCHISE_MAX_LEVELS: usize = 6;

pub struct AniListProvider {
    settings: ProviderSettings,
    gate: Gate,
    http: reqwest::Client,
}

impl AniListProvider {
    pub fn new(settings: ProviderSettings, gate: Gate) -> anyhow::Result<Self> {
        let http = super::http_client(&settings)?;
        Ok(Self {
            settings,
            gate,
            http,
        })
    }

    /// Выполняет GraphQL-запрос. Ошибки GraphQL приходят и с HTTP 200, и с 4xx: 404 — «не найдено», 403 — закрыто или API отключён.
    async fn query(
        &self,
        call: Call,
        query: &str,
        variables: Value,
    ) -> Result<Value, ProviderError> {
        let body = json!({ "query": query, "variables": variables });
        let response = self
            .gate
            .execute(call.class, call.wait, || {
                self.http
                    .post(&self.settings.base_url)
                    .header(reqwest::header::ACCEPT, "application/json")
                    .json(&body)
            })
            .await?;
        let status = response.status();
        let json = read_json(&self.gate, response).await?;
        if let Some(errors) = json
            .get("errors")
            .and_then(Value::as_array)
            .filter(|e| !e.is_empty())
        {
            let code = errors[0]
                .get("status")
                .and_then(Value::as_i64)
                .unwrap_or(status.as_u16() as i64);
            let msg = errors[0]
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("error")
                .to_string();
            return match code {
                404 => Err(ProviderError::NotFound),
                // «Private User» — закрытый список; прочие 403 — сервис отключён из-за сбоев (это отказ источника).
                403 if msg.to_lowercase().contains("private") => Err(ProviderError::Forbidden),
                _ => {
                    let m = format!("graphql {code}: {msg}");
                    self.gate.report_failure(&m).await;
                    Err(ProviderError::Unavailable(m))
                }
            };
        }
        if !status.is_success() {
            let m = format!("status {status}");
            self.gate.report_failure(&m).await;
            return Err(ProviderError::Unavailable(m));
        }
        Ok(json)
    }

    async fn media_page(
        &self,
        call: Call,
        filter: &str,
        extra_vars: Value,
        page: u32,
        per_page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        // AniList отвергает запрос с объявленной, но не использованной переменной (400 «Variable is never used»): объявляем только нужные.
        let mut declared = String::from("$page: Int, $perPage: Int");
        if filter.contains("$search") {
            declared.push_str(", $search: String");
        }
        if filter.contains("$ids") {
            declared.push_str(", $ids: [Int]");
        }
        let q = format!(
            "query({declared}) {{ Page(page: $page, perPage: $perPage) {{ pageInfo {{ hasNextPage }} media({filter}) {{ {MEDIA_FIELDS} }} }} }}"
        );
        let mut vars = json!({ "page": page.max(1), "perPage": per_page.clamp(1, PAGE) });
        if let (Some(v), Some(extra)) = (vars.as_object_mut(), extra_vars.as_object()) {
            v.extend(extra.clone());
        }
        let json = self.query(call, &q, vars).await?;
        match parse_media_page(&json) {
            Ok(p) => Ok(p),
            Err(e) => {
                self.gate.report_failure(&e.to_string()).await;
                Err(e)
            }
        }
    }
}

#[async_trait]
impl Provider for AniListProvider {
    fn code(&self) -> &'static str {
        "anilist"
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
            russian_titles: false,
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
        self.media_page(
            call,
            "search: $search, type: ANIME, isAdult: false, sort: SEARCH_MATCH",
            json!({ "search": query }),
            page,
            limit,
        )
        .await
    }

    async fn get_many(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let ids: Vec<i64> = ids
            .iter()
            .filter_map(|i| i.parse::<i64>().ok())
            .filter(|i| *i > 0)
            .take(PAGE as usize)
            .collect();
        if ids.is_empty() {
            return Ok(Page::default());
        }
        self.media_page(
            call,
            "id_in: $ids, type: ANIME",
            json!({ "ids": ids }),
            1,
            PAGE,
        )
        .await
    }

    async fn franchise(&self, call: Call, external_id: &str) -> Result<Franchise, ProviderError> {
        let start: i64 = external_id
            .parse()
            .ok()
            .filter(|i| *i > 0)
            .ok_or(ProviderError::NotFound)?;
        // найденные аниме: id → дата выхода (если уже запрашивалось); для основной истории — вид и связи `sequel`/`prequel` запрошенных
        let mut found: std::collections::BTreeMap<i64, Option<i64>> =
            std::collections::BTreeMap::new();
        let mut story_nodes: Vec<story::StoryNode> = Vec::new();
        found.insert(start, None);
        let mut frontier = vec![start];
        for level in 0..FRANCHISE_MAX_LEVELS {
            if frontier.is_empty() {
                break;
            }
            let mut next: Vec<i64> = Vec::new();
            for chunk in frontier.chunks(PAGE as usize) {
                let json = self
                    .query(
                        call,
                        "query($ids: [Int]) { Page(page: 1, perPage: 50) { media(id_in: $ids, type: ANIME) { id format startDate { year month day } \
                         relations { edges { relationType(version: 2) node { id type } } } } } }",
                        json!({ "ids": chunk }),
                    )
                    .await?;
                let nodes = match parse_relations(&json) {
                    Ok(n) => n,
                    Err(e) => {
                        self.gate.report_failure(&e).await;
                        return Err(ProviderError::BadResponse(e));
                    }
                };
                if level == 0 && nodes.is_empty() {
                    return Err(ProviderError::NotFound);
                }
                for n in nodes {
                    story_nodes.push(story::StoryNode {
                        id: n.id.to_string(),
                        kind: n.kind.clone(),
                        chain: n.chain.iter().map(|i| i.to_string()).collect(),
                        side: n.child,
                    });
                    found.insert(n.id, n.at);
                    for r in n.related {
                        if !found.contains_key(&r) && found.len() < FRANCHISE_MAX_TITLES {
                            found.insert(r, None);
                            next.push(r);
                        }
                    }
                }
            }
            frontier = next;
        }
        let mut members: Vec<(i64, Option<i64>)> = found.into_iter().collect();
        members.sort_by_key(|(id, at)| (at.unwrap_or(i64::MAX), *id));
        // ключ франшизы — наименьший id аниме в ней: один и тот же из любого её тайтла
        let key = members
            .iter()
            .map(|(id, _)| *id)
            .min()
            .map(|i| i.to_string());
        let order: Vec<String> = members.iter().map(|(id, _)| id.to_string()).collect();
        let main = story::main_story(&story_nodes, &order);
        Ok(Franchise {
            key,
            main,
            members: members
                .iter()
                .enumerate()
                .map(|(n, (id, at))| FranchiseMember {
                    external_id: id.to_string(),
                    // «главной» работы у AniList нет: вес убывает по порядку выхода
                    weight: -(n as i64),
                    at: *at,
                })
                .collect(),
            ..Franchise::default()
        })
    }

    async fn list_ongoing(
        &self,
        call: Call,
        page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let mut p = self
            .media_page(
                call,
                "type: ANIME, status_in: [RELEASING, NOT_YET_RELEASED], isAdult: false, sort: POPULARITY_DESC",
                json!({}),
                page,
                PAGE,
            )
            .await?;
        p.has_more = p.has_more && p.items.len() + p.bad.len() >= PAGE as usize;
        Ok(p)
    }

    /// Эфиры ближайших семи суток (Япония).
    async fn schedule(&self, call: Call) -> Result<Vec<ScheduleEvent>, ProviderError> {
        let until = Utc::now().timestamp() + 7 * 86_400;
        let mut out = Vec::new();
        for page in 1..=4u32 {
            let q = "query($page: Int, $until: Int) { Page(page: $page, perPage: 50) { pageInfo { hasNextPage } \
                     airingSchedules(notYetAired: true, airingAt_lesser: $until, sort: TIME) { airingAt episode media { id idMal isAdult } } } }";
            let json = self
                .query(call, q, json!({ "page": page, "until": until }))
                .await?;
            let (events, more) = parse_airing(&json)?;
            out.extend(events);
            if !more {
                break;
            }
        }
        Ok(out)
    }

    async fn user_list(&self, call: Call, user: &str) -> Result<Page<ListEntry>, ProviderError> {
        let q = "query($name: String) { MediaListCollection(userName: $name, type: ANIME) { lists { entries { status progress \
                 score(format: POINT_10) repeat notes media { id idMal isAdult } } } } }";
        let json = self.query(call, q, json!({ "name": user })).await?;
        parse_list(&json)
    }
}

fn str_of<'a>(v: &'a Value, ptr: &str) -> Option<&'a str> {
    v.pointer(ptr)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Страница `Page.media` → записи; битые уходят в `bad`.
/// Одно аниме из ответа на запрос связей: идентификатор, время выхода (секунды Unix) и аниме, с которыми оно связано нужными для франшизы связями.
#[derive(Debug, PartialEq)]
pub struct RelNode {
    pub id: i64,
    pub at: Option<i64>,
    pub related: Vec<i64>,
    /// Вид (`format`: TV, MOVIE, SPECIAL, OVA, ONA, MUSIC…).
    pub kind: Option<String>,
    /// Из `related`: продолжения и предыстории (`PREQUEL`/`SEQUEL`) — звенья основной цепочки.
    pub chain: Vec<i64>,
    /// Есть связь `PARENT`: тайтл дочерний к другому (пересказ, дополнение) и в основную историю не входит.
    pub child: bool,
}

/// Ответ `Page { media { id startDate relations { edges { relationType node { id type } } } } }`. Манга и связи вне [`FRANCHISE_RELATIONS`] отбрасываются.
pub fn parse_relations(json: &Value) -> Result<Vec<RelNode>, String> {
    let media = json
        .pointer("/data/Page/media")
        .and_then(Value::as_array)
        .ok_or("anilist: no media in relations response")?;
    let mut out = Vec::new();
    for m in media {
        let Some(id) = m.get("id").and_then(Value::as_i64).filter(|i| *i > 0) else {
            continue;
        };
        let at = (|| {
            let y = i32::try_from(m.pointer("/startDate/year")?.as_i64()?).ok()?;
            let mo = m
                .pointer("/startDate/month")
                .and_then(Value::as_u64)
                .unwrap_or(1) as u32;
            let d = m
                .pointer("/startDate/day")
                .and_then(Value::as_u64)
                .unwrap_or(1) as u32;
            let date = NaiveDate::from_ymd_opt(y, mo.max(1), d.max(1))?;
            Some(date.and_hms_opt(0, 0, 0)?.and_utc().timestamp())
        })();
        let related = m
            .pointer("/relations/edges")
            .and_then(Value::as_array)
            .map(|edges| {
                edges
                    .iter()
                    .filter(|e| {
                        e.pointer("/node/type").and_then(Value::as_str) == Some("ANIME")
                            && e.get("relationType")
                                .and_then(Value::as_str)
                                .is_some_and(|r| FRANCHISE_RELATIONS.contains(&r))
                    })
                    .filter_map(|e| e.pointer("/node/id").and_then(Value::as_i64))
                    .filter(|i| *i > 0)
                    .collect()
            })
            .unwrap_or_default();
        let chain = m
            .pointer("/relations/edges")
            .and_then(Value::as_array)
            .map(|edges| {
                edges
                    .iter()
                    .filter(|e| {
                        e.pointer("/node/type").and_then(Value::as_str) == Some("ANIME")
                            && matches!(
                                e.get("relationType").and_then(Value::as_str),
                                Some("PREQUEL" | "SEQUEL")
                            )
                    })
                    .filter_map(|e| e.pointer("/node/id").and_then(Value::as_i64))
                    .filter(|i| *i > 0)
                    .collect()
            })
            .unwrap_or_default();
        let child = m
            .pointer("/relations/edges")
            .and_then(Value::as_array)
            .is_some_and(|edges| {
                edges
                    .iter()
                    .any(|e| e.get("relationType").and_then(Value::as_str) == Some("PARENT"))
            });
        out.push(RelNode {
            id,
            at,
            related,
            kind: m.get("format").and_then(Value::as_str).map(str::to_string),
            chain,
            child,
        });
    }
    Ok(out)
}

pub fn parse_media_page(json: &Value) -> Result<Page<SourceTitle>, ProviderError> {
    let list = json
        .pointer("/data/Page/media")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::Unavailable("anilist: no media in response".into()))?;
    let mut page = Page {
        has_more: json
            .pointer("/data/Page/pageInfo/hasNextPage")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        ..Page::default()
    };
    for el in list {
        match parse_media(el) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: el.get("id").map(|v| v.to_string()),
                error,
                payload: el.clone(),
            }),
        }
    }
    Ok(page)
}

pub fn parse_media(el: &Value) -> Result<SourceTitle, String> {
    let id = el
        .get("id")
        .and_then(Value::as_i64)
        .filter(|i| *i > 0)
        .ok_or("media without id")?;
    let romaji = str_of(el, "/title/romaji");
    let english = str_of(el, "/title/english");
    let native = str_of(el, "/title/native");
    let orig = romaji
        .or(english)
        .or(native)
        .ok_or_else(|| format!("media {id} without title"))?;
    let mut names = vec![NameEntry {
        name: orig.into(),
        kind: NameKind::Orig,
        lang: None,
    }];
    for (n, lang) in [(english, "en"), (native, "ja")] {
        if let Some(n) = n.filter(|n| *n != orig) {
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

    let release_status = match str_of(el, "/status") {
        Some("FINISHED" | "CANCELLED") => Some(ReleaseStatus::Released),
        Some("RELEASING" | "HIATUS") => Some(ReleaseStatus::Ongoing),
        Some("NOT_YET_RELEASED") => Some(ReleaseStatus::Anons),
        _ => None,
    };
    let episodes_total = el
        .get("episodes")
        .and_then(Value::as_i64)
        .filter(|n| *n > 0)
        .and_then(|n| i32::try_from(n).ok());
    let next = el.get("nextAiringEpisode").filter(|n| !n.is_null());
    let next_number = next
        .and_then(|n| n.get("episode"))
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok());
    let episodes_aired = match (release_status, next_number, episodes_total) {
        (Some(ReleaseStatus::Released), _, Some(total)) => Some(total),
        (_, Some(n), _) => Some((n - 1).max(0)),
        _ => None,
    };
    let genres: Vec<GenreEntry> = el
        .get("genres")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(Value::as_str)
                .map(|g| GenreEntry {
                    key: g.to_string(),
                    name_ru: None,
                    name_en: Some(g.to_string()),
                })
                .collect()
        })
        .unwrap_or_default();
    let adult_genre = genres.iter().any(|g| g.key.eq_ignore_ascii_case("hentai"));
    let adult = match el.get("isAdult").and_then(Value::as_bool) {
        Some(true) => Some(true),
        Some(false) => Some(adult_genre),
        None => adult_genre.then_some(true),
    };
    let start = el.get("startDate");
    let aired_on = start.and_then(|s| {
        NaiveDate::from_ymd_opt(
            s.get("year")?.as_i64()? as i32,
            s.get("month")
                .and_then(Value::as_i64)
                .unwrap_or(1)
                .clamp(1, 12) as u32,
            s.get("day")
                .and_then(Value::as_i64)
                .unwrap_or(1)
                .clamp(1, 31) as u32,
        )
    });
    Ok(SourceTitle {
        provider: "anilist".into(),
        external_id: id.to_string(),
        names,
        kind: str_of(el, "/format").and_then(canonical_kind),
        release_status,
        episodes_total,
        episodes_aired,
        duration_min: el
            .get("duration")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from(n).ok()),
        year: None,
        aired_on,
        next_episode_at: next
            .and_then(|n| n.get("airingAt"))
            .and_then(Value::as_i64)
            .and_then(|t| DateTime::from_timestamp(t, 0)),
        next_episode: next_number,
        // averageScore 0–100 → 0–10
        score: el
            .get("averageScore")
            .and_then(Value::as_f64)
            .map(|s| s / 10.0)
            .filter(|s| *s > 0.0 && *s <= 10.0),
        description: str_of(el, "/description")
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        poster_url: str_of(el, "/coverImage/large").map(str::to_string),
        age_rating: None,
        adult,
        genres,
        popularity: el
            .get("popularity")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0),
        cross_ids: el
            .get("idMal")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .map(|m| {
                vec![CrossId {
                    provider: "mal".into(),
                    id: m.to_string(),
                }]
            })
            .unwrap_or_default(),
        franchise: None,
        url: str_of(el, "/siteUrl")
            .map(str::to_string)
            .or_else(|| Some(format!("https://anilist.co/anime/{id}"))),
        ..SourceTitle::default()
    })
}

/// `Page.airingSchedules` → события `air_jp` и признак следующей страницы.
pub fn parse_airing(json: &Value) -> Result<(Vec<ScheduleEvent>, bool), ProviderError> {
    let list = json
        .pointer("/data/Page/airingSchedules")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            ProviderError::Unavailable("anilist: no airingSchedules in response".into())
        })?;
    let more = json
        .pointer("/data/Page/pageInfo/hasNextPage")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut out = Vec::new();
    for el in list {
        // Взрослые тайтлы расписанием не интересуют: события по ним не создаём.
        if el.pointer("/media/isAdult").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let (Some(media), Some(at), Some(ep)) = (
            el.pointer("/media/id").and_then(Value::as_i64),
            el.get("airingAt")
                .and_then(Value::as_i64)
                .and_then(|t| DateTime::from_timestamp(t, 0)),
            el.get("episode").and_then(Value::as_i64),
        ) else {
            continue; // неполное событие пропускаем: падать из-за него не нужно
        };
        out.push(ScheduleEvent {
            provider: "anilist".into(),
            external_id: media.to_string(),
            kind: ScheduleKind::AirJp,
            episode: ep as f64,
            at,
            precision: TimePrecision::Exact,
        });
    }
    Ok((out, more))
}

/// `MediaListCollection` → записи списка (все вложенные списки склеиваются; повторы одного тайтла схлопываются).
pub fn parse_list(json: &Value) -> Result<Page<ListEntry>, ProviderError> {
    let lists = json
        .pointer("/data/MediaListCollection/lists")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("anilist: no lists in response".into()))?;
    let mut page = Page::default();
    let mut seen = std::collections::HashSet::new();
    for entry in lists
        .iter()
        .filter_map(|l| l.get("entries").and_then(Value::as_array))
        .flatten()
    {
        let parsed = (|| -> Result<ListEntry, String> {
            let id = entry
                .pointer("/media/id")
                .and_then(Value::as_i64)
                .ok_or("entry without media id")?;
            let status = match entry.get("status").and_then(Value::as_str) {
                Some("CURRENT" | "REPEATING") => ListStatus::Watching,
                Some("PLANNING") => ListStatus::Planned,
                Some("COMPLETED") => ListStatus::Completed,
                Some("PAUSED") => ListStatus::OnHold,
                Some("DROPPED") => ListStatus::Dropped,
                other => return Err(format!("unknown list status {other:?}")),
            };
            let score = entry
                .get("score")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .round() as i64;
            Ok(ListEntry {
                volumes: 0,
                external_id: id.to_string(),
                status,
                progress: entry
                    .get("progress")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .clamp(0, i32::MAX as i64) as i32,
                rating: (1..=10).contains(&score).then_some(score as i16),
                note: str_of(entry, "/notes").map(str::to_string),
                adult: entry.pointer("/media/isAdult").and_then(Value::as_bool),
            })
        })();
        match parsed {
            Ok(e) if seen.insert(e.external_id.clone()) => page.items.push(e),
            Ok(_) => {}
            Err(error) => page.bad.push(BadRecord {
                external_id: entry.pointer("/media/id").map(|v| v.to_string()),
                error,
                payload: entry.clone(),
            }),
        }
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: &str = include_str!("../../../tests/fixtures/providers/anilist_search.json");
    const AIRING: &str = include_str!("../../../tests/fixtures/providers/anilist_airing.json");

    #[test]
    fn live_search_fixture_is_mapped_to_the_canonical_form() {
        let page = parse_media_page(&serde_json::from_str(SEARCH).unwrap()).unwrap();
        assert!(page.has_more);
        let t = page
            .items
            .iter()
            .find(|t| t.external_id == "151807")
            .unwrap();
        assert_eq!(t.provider, "anilist");
        assert_eq!(t.cross_id("mal"), Some("52299"));
        assert_eq!(t.kind.as_deref(), Some("tv"));
        assert_eq!(t.release_status, Some(ReleaseStatus::Released));
        assert_eq!(t.episodes_total, Some(12));
        assert_eq!(t.episodes_aired, Some(12));
        assert_eq!(t.duration_min, Some(24));
        assert_eq!(t.adult, Some(false));
        assert_eq!(t.aired_on, NaiveDate::from_ymd_opt(2024, 1, 7));
        assert_eq!(t.score, Some(8.0), "averageScore 80 → 8.0");
        assert!(
            t.names
                .iter()
                .any(|n| n.name == "Solo Leveling" && n.lang.as_deref() == Some("en"))
        );
        assert!(
            t.names
                .iter()
                .any(|n| n.name.contains("Поднятие уровня в одиночку")),
            "русский синоним попал в названия"
        );
        assert!(t.genres.iter().any(|g| g.key == "Action"));
        assert!(t.url.as_deref().is_some_and(|u| u.contains("anilist.co")));
        assert!(t.poster_url.is_some() && t.is_displayable());
    }

    #[test]
    fn airing_fixture_gives_japanese_events_only() {
        let (events, _) = parse_airing(&serde_json::from_str(AIRING).unwrap()).unwrap();
        assert_eq!(events.len(), 3);
        assert!(events.iter().all(|e| e.kind == ScheduleKind::AirJp
            && e.provider == "anilist"
            && e.precision == TimePrecision::Exact));
        assert!(events.iter().all(|e| e.at.timestamp() > 1_700_000_000));
    }

    #[test]
    fn airing_skips_adult_and_incomplete_events() {
        let json = json!({"data": {"Page": {"pageInfo": {"hasNextPage": true}, "airingSchedules": [
            {"airingAt": 1800000000, "episode": 3, "media": {"id": 1, "isAdult": true}},
            {"airingAt": 1800000000, "media": {"id": 2}},
            {"airingAt": 1800000000, "episode": 4, "media": {"id": 3, "isAdult": false}}
        ]}}});
        let (events, more) = parse_airing(&json).unwrap();
        assert!(more);
        assert_eq!(
            events
                .iter()
                .map(|e| e.external_id.as_str())
                .collect::<Vec<_>>(),
            ["3"]
        );
    }

    #[test]
    fn ongoing_title_derives_aired_episodes_from_the_next_airing() {
        let t = parse_media(
            &json!({"id": 7, "title": {"romaji": "R"}, "status": "RELEASING", "episodes": null,
            "nextAiringEpisode": {"episode": 5, "airingAt": 1800000000}}),
        )
        .unwrap();
        assert_eq!(
            (t.episodes_total, t.episodes_aired, t.next_episode),
            (None, Some(4), Some(5))
        );
        assert_eq!(
            t.next_episode_at.map(|d| d.timestamp()),
            Some(1_800_000_000)
        );
        assert_eq!(t.release_status, Some(ReleaseStatus::Ongoing));
    }

    #[test]
    fn adult_vote_comes_from_the_flag_or_the_hentai_genre() {
        let base = |extra: Value| {
            let mut v = json!({"id": 1, "title": {"romaji": "X"}, "status": "FINISHED"});
            v.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            parse_media(&v).unwrap().adult
        };
        assert_eq!(base(json!({"isAdult": true})), Some(true));
        assert_eq!(base(json!({"isAdult": false})), Some(false));
        assert_eq!(
            base(json!({"isAdult": false, "genres": ["Hentai"]})),
            Some(true)
        );
        assert_eq!(
            base(json!({"genres": ["Ecchi"]})),
            None,
            "Ecchi у AniList не считается взрослым контентом"
        );
    }

    #[test]
    fn broken_media_go_to_bad_and_unexpected_fields_are_ignored() {
        let json = json!({"data": {"Page": {"pageInfo": {"hasNextPage": false}, "media": [
            {"id": 1, "title": {"romaji": "Ok"}, "status": "FINISHED", "tomorrow_field": {"x": 1}},
            {"id": 2, "title": {}},
            {"title": {"romaji": "no id"}},
            {"id": 3, "title": {"native": "日本語のみ"}, "status": "SOMETHING_NEW", "averageScore": "high"}
        ]}}});
        let page = parse_media_page(&json).unwrap();
        assert_eq!(
            page.items
                .iter()
                .map(|t| t.external_id.as_str())
                .collect::<Vec<_>>(),
            ["1", "3"]
        );
        assert_eq!(page.bad.len(), 2);
        assert_eq!(page.items[1].release_status, None);
        assert_eq!(page.items[1].score, None);
        assert!(parse_media_page(&json!({"data": null})).is_err());
    }

    #[test]
    fn user_list_maps_statuses_scores_and_collapses_duplicates() {
        let json = json!({"data": {"MediaListCollection": {"lists": [
            {"entries": [
                {"status": "CURRENT", "progress": 3, "score": 8.0, "media": {"id": 1, "isAdult": false}},
                {"status": "REPEATING", "progress": 12, "score": 0.0, "media": {"id": 2}},
                {"status": "PLANNING", "progress": 0, "score": 0.0, "media": {"id": 3}},
                {"status": "PAUSED", "progress": 2, "score": 6.4, "media": {"id": 4}},
                {"status": "DROPPED", "progress": 1, "score": 3.0, "media": {"id": 5, "isAdult": true}},
                {"status": "COMPLETED", "progress": 24, "score": 10.0, "notes": " great ", "media": {"id": 6}}
            ]},
            {"entries": [{"status": "COMPLETED", "progress": 24, "score": 10.0, "media": {"id": 6}}, {"status": "WEIRD", "media": {"id": 9}}, {"status": "CURRENT"}]}
        ]}}});
        let page = parse_list(&json).unwrap();
        assert_eq!(page.items.len(), 6);
        let by = |id: &str| page.items.iter().find(|e| e.external_id == id).unwrap();
        assert_eq!(by("1").status, ListStatus::Watching);
        assert_eq!(by("2").status, ListStatus::Watching);
        assert_eq!(by("4").rating, Some(6));
        assert_eq!(by("5").adult, Some(true));
        assert_eq!(by("6").note.as_deref(), Some("great"));
        assert_eq!(by("3").rating, None);
        assert_eq!(page.bad.len(), 2);
        assert!(parse_list(&json!({"data": {"MediaListCollection": null}})).is_err());
    }
}
