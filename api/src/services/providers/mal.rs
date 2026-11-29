//! MyAnimeList, официальный API v2 (`https://api.myanimelist.net/v2`), заголовок `X-MAL-CLIENT-ID` (docs/providers-research.md).
//!
//! **Выключен по умолчанию.** API License and Developer Agreement запрещает зарабатывать через приложение («subscription or single-pay use model
//! applications») без письменного разрешения MAL и запрещает сбор данных не через API. Клиент написан по публичной схеме; набор полей и значения
//! (`nsfw`, `media_type`, статусы) живой проверкой не подтверждены: до включения нужен Client ID и `make providers-smoke`.

use async_trait::async_trait;
use chrono::NaiveDate;
use serde_json::Value;

use super::{
    BadRecord, Call, Capabilities, Franchise, FranchiseMember, Gate, GenreEntry, ListEntry,
    ListStatus, NameEntry, NameKind, Page, Provider, ProviderError, ProviderSettings,
    ReleaseStatus, SourceTitle, read_json, story, text::clean_description, types::canonical_kind,
};

const FIELDS: &str = "id,title,alternative_titles,start_date,synopsis,mean,popularity,num_list_users,nsfw,media_type,status,\
    genres,num_episodes,average_episode_duration,rating";
const PAGE: u32 = 100;
const MAX_LIST_PAGES: u32 = 50;

/// Связи (`relation_type` у `related_anime`), по которым аниме считаются одной франшизой. Не берём `character` и `other`.
const FRANCHISE_RELATIONS: [&str; 9] = [
    "sequel",
    "prequel",
    "alternative_setting",
    "alternative_version",
    "side_story",
    "parent_story",
    "summary",
    "full_story",
    "spin_off",
];
/// Предел обхода: у MAL нет пакетного запроса связей, один запрос на аниме. Не больше этого числа участников (и запросов).
const FRANCHISE_MAX_TITLES: usize = 25;

pub struct MalProvider {
    settings: ProviderSettings,
    gate: Gate,
    http: reqwest::Client,
    client_id: String,
    hide_r_plus: bool,
}

impl MalProvider {
    pub fn new(settings: ProviderSettings, gate: Gate, hide_r_plus: bool) -> anyhow::Result<Self> {
        let client_id = settings
            .client_id
            .as_ref()
            .map(|s| s.0.clone())
            .ok_or_else(|| anyhow::anyhow!("MAL_CLIENT_ID is required for the mal provider"))?;
        let http = super::http_client(&settings)?;
        Ok(Self {
            settings,
            gate,
            http,
            client_id,
            hide_r_plus,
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
            .execute(call.class, call.wait, || {
                self.http
                    .get(&url)
                    .header("X-MAL-CLIENT-ID", &self.client_id)
                    .query(query)
            })
            .await?;
        match response.status().as_u16() {
            404 => Err(ProviderError::NotFound),
            // 403 у списка — закрытый список; у остальных запросов это «DoS detected» или отозванный Client ID: отказ источника.
            403 if path.contains("/users/") => Err(ProviderError::Forbidden),
            s if !(200..300).contains(&s) => {
                let msg = format!("status {s}");
                self.gate.report_failure(&msg).await;
                Err(ProviderError::Unavailable(msg))
            }
            _ => read_json(&self.gate, response).await,
        }
    }

    fn page(&self, json: &Value) -> Result<Page<SourceTitle>, ProviderError> {
        parse_title_page(json, self.hide_r_plus)
    }
}

#[async_trait]
impl Provider for MalProvider {
    fn code(&self) -> &'static str {
        "mal"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            search: true,
            batch_get: true,
            list_ongoing: true,
            bulk_crawl: self.settings.bulk_crawl,
            // `broadcast` — повторяющийся день недели, а не событие выхода: расписания MAL не отдаёт.
            schedule_jp: false,
            schedule_ru_dub: false,
            user_lists: true,
            russian_titles: false,
            images: false,
            adult_flag: true,
            cross_ids: false,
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
        // MAL отвечает «400 Bad Request» на запрос короче трёх символов.
        if query.chars().count() < 3 {
            return Ok(Page::default());
        }
        let json = self
            .get(
                call,
                "/anime",
                &[
                    ("q", query.to_string()),
                    ("limit", limit.clamp(1, PAGE).to_string()),
                    (
                        "offset",
                        ((page.max(1) - 1) * limit.clamp(1, PAGE)).to_string(),
                    ),
                    ("fields", FIELDS.to_string()),
                    ("nsfw", "false".to_string()),
                ],
            )
            .await?;
        self.page(&json)
    }

    /// Пакета по списку id у MAL нет: один запрос на запись.
    async fn get_many(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let mut out = Page::default();
        for id in ids
            .iter()
            .filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))
            .take(20)
        {
            match self
                .get(
                    call,
                    &format!("/anime/{id}"),
                    &[("fields", FIELDS.to_string())],
                )
                .await
            {
                Ok(json) => match parse_node(&json, self.hide_r_plus) {
                    Ok(t) => out.items.push(t),
                    Err(error) => out.bad.push(BadRecord {
                        external_id: Some(id.clone()),
                        error,
                        payload: json,
                    }),
                },
                Err(ProviderError::NotFound) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }

    async fn franchise(&self, call: Call, external_id: &str) -> Result<Franchise, ProviderError> {
        let start: i64 = external_id
            .parse()
            .ok()
            .filter(|i| *i > 0)
            .ok_or(ProviderError::NotFound)?;
        // обход в ширину: id → время выхода (секунды Unix) для уже запрошенных
        let mut found: std::collections::BTreeMap<i64, Option<i64>> =
            std::collections::BTreeMap::new();
        let mut story_nodes: Vec<story::StoryNode> = Vec::new();
        found.insert(start, None);
        let mut queue = std::collections::VecDeque::from([start]);
        let mut fetched = 0usize;
        while let Some(id) = queue.pop_front() {
            if fetched >= FRANCHISE_MAX_TITLES {
                break;
            }
            let json = match self
                .get(
                    call,
                    &format!("/anime/{id}"),
                    &[(
                        "fields",
                        "id,start_date,media_type,related_anime".to_string(),
                    )],
                )
                .await
            {
                Ok(j) => j,
                // стартовый тайтл не найден — франшизы нет; пропавший участник обхода не отменяет остальных
                Err(ProviderError::NotFound) if id != start => continue,
                Err(e) => return Err(e),
            };
            fetched += 1;
            let node = match parse_related(&json) {
                Ok(n) => n,
                Err(e) => {
                    self.gate.report_failure(&e).await;
                    return Err(ProviderError::BadResponse(e));
                }
            };
            story_nodes.push(story::StoryNode {
                id: node.id.to_string(),
                kind: node.kind.clone(),
                chain: node.chain.iter().map(|i| i.to_string()).collect(),
                side: node.child,
            });
            found.insert(node.id, node.at);
            for r in node.related {
                if !found.contains_key(&r) && found.len() < FRANCHISE_MAX_TITLES {
                    found.insert(r, None);
                    queue.push_back(r);
                }
            }
        }
        let mut members: Vec<(i64, Option<i64>)> = found.into_iter().collect();
        members.sort_by_key(|(id, at)| (at.unwrap_or(i64::MAX), *id));
        // id MAL совпадают с id Shikimori; ключ франшизы — наименьший id в ней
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
        let offset = (page.max(1) - 1) * PAGE;
        let json = self
            .get(
                call,
                "/anime/ranking",
                &[
                    ("ranking_type", "airing".to_string()),
                    ("limit", PAGE.to_string()),
                    ("offset", offset.to_string()),
                    ("fields", FIELDS.to_string()),
                ],
            )
            .await?;
        self.page(&json)
    }

    async fn user_list(&self, call: Call, user: &str) -> Result<Page<ListEntry>, ProviderError> {
        let mut out = Page::default();
        for page in 0..MAX_LIST_PAGES {
            let json = self
                .get(
                    call,
                    &format!("/users/{}/animelist", encode_segment(user)),
                    &[
                        ("fields", "list_status".to_string()),
                        ("limit", PAGE.to_string()),
                        ("offset", (page * PAGE).to_string()),
                        ("nsfw", "true".to_string()),
                    ],
                )
                .await?;
            let p = parse_user_list(&json)?;
            let more = json
                .pointer("/paging/next")
                .and_then(Value::as_str)
                .is_some();
            out.items.extend(p.items);
            out.bad.extend(p.bad);
            if !more {
                break;
            }
        }
        Ok(out)
    }
}

fn encode_segment(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn s<'a>(v: &'a Value, ptr: &str) -> Option<&'a str> {
    v.pointer(ptr)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|x| !x.is_empty())
}

/// Ответ со списком (`data[].node`) → записи; битые уходят в `bad`.
pub fn parse_title_page(
    json: &Value,
    hide_r_plus: bool,
) -> Result<Page<SourceTitle>, ProviderError> {
    let list = json
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::Unavailable("mal: no data in response".into()))?;
    let mut page = Page {
        has_more: json
            .pointer("/paging/next")
            .and_then(Value::as_str)
            .is_some(),
        ..Page::default()
    };
    for item in list {
        let node = item.get("node").unwrap_or(item);
        match parse_node(node, hide_r_plus) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: node.get("id").map(|v| v.to_string()),
                error,
                payload: node.clone(),
            }),
        }
    }
    Ok(page)
}

/// `start_date` у MAL бывает неполной: `2024`, `2024-01`, `2024-01-07`.
/// Аниме из ответа `GET /anime/{id}?fields=id,start_date,related_anime`: идентификатор, время выхода и связанные аниме по нужным франшизе связям.
#[derive(Debug, PartialEq)]
pub struct RelNode {
    /// Вид (`media_type`: tv, movie, ova, ona, special, tv_special, music…).
    pub kind: Option<String>,
    /// Из `related_anime`: продолжения и предыстории (`sequel`/`prequel`) — звенья основной цепочки.
    pub chain: Vec<i64>,
    /// Есть связь `full_story` или `parent_story`: тайтл подчинён другому (пересказ, дополнение) и в основную историю не входит.
    pub child: bool,
    pub id: i64,
    pub at: Option<i64>,
    pub related: Vec<i64>,
}

/// Разбор ответа со связями (формат по публичной схеме MAL API v2: `related_anime[] { node { id }, relation_type }`; живой проверки не было).
pub fn parse_related(json: &Value) -> Result<RelNode, String> {
    let id = json
        .get("id")
        .and_then(Value::as_i64)
        .filter(|i| *i > 0)
        .ok_or("mal: no id in anime response")?;
    let at = json
        .get("start_date")
        .and_then(Value::as_str)
        .and_then(parse_start_date)
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|d| d.and_utc().timestamp());
    let related = json
        .get("related_anime")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter(|r| {
                    r.get("relation_type")
                        .and_then(Value::as_str)
                        .is_some_and(|t| FRANCHISE_RELATIONS.contains(&t))
                })
                .filter_map(|r| r.pointer("/node/id").and_then(Value::as_i64))
                .filter(|i| *i > 0)
                .collect()
        })
        .unwrap_or_default();
    let chain = json
        .get("related_anime")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter(|r| {
                    matches!(
                        r.get("relation_type").and_then(Value::as_str),
                        Some("sequel" | "prequel")
                    )
                })
                .filter_map(|r| r.pointer("/node/id").and_then(Value::as_i64))
                .filter(|i| *i > 0)
                .collect()
        })
        .unwrap_or_default();
    let child = json
        .get("related_anime")
        .and_then(Value::as_array)
        .is_some_and(|list| {
            list.iter().any(|r| {
                matches!(
                    r.get("relation_type").and_then(Value::as_str),
                    Some("full_story" | "parent_story")
                )
            })
        });
    Ok(RelNode {
        id,
        at,
        related,
        kind: s(json, "/media_type").map(str::to_string),
        chain,
        child,
    })
}

fn parse_start_date(raw: &str) -> Option<NaiveDate> {
    let mut parts = raw.split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next().map_or(Some(1), |m| m.parse().ok())?;
    let d: u32 = parts.next().map_or(Some(1), |d| d.parse().ok())?;
    NaiveDate::from_ymd_opt(y, m, d)
}

pub fn parse_node(node: &Value, hide_r_plus: bool) -> Result<SourceTitle, String> {
    let id = node
        .get("id")
        .and_then(Value::as_i64)
        .filter(|i| *i > 0)
        .ok_or("node without id")?;
    let title = s(node, "/title").ok_or_else(|| format!("anime {id} without title"))?;
    let mut names = vec![NameEntry {
        name: title.into(),
        kind: NameKind::Orig,
        lang: None,
    }];
    for (ptr, lang) in [
        ("/alternative_titles/en", "en"),
        ("/alternative_titles/ja", "ja"),
    ] {
        if let Some(n) = s(node, ptr).filter(|n| *n != title) {
            names.push(NameEntry {
                name: n.into(),
                kind: NameKind::Synonym,
                lang: Some(lang.into()),
            });
        }
    }
    if let Some(list) = node
        .pointer("/alternative_titles/synonyms")
        .and_then(Value::as_array)
    {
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
    let release_status = match s(node, "/status") {
        Some("finished_airing") => Some(ReleaseStatus::Released),
        Some("currently_airing") => Some(ReleaseStatus::Ongoing),
        Some("not_yet_aired") => Some(ReleaseStatus::Anons),
        _ => None,
    };
    let rating = s(node, "/rating");
    // Голос MAL: nsfw=black и рейтинг rx — взрослое; gray (ecchi) и r+ — только при настройке hide_r_plus.
    let adult = match (s(node, "/nsfw"), rating) {
        (Some("black"), _) | (_, Some("rx")) => Some(true),
        (Some("gray"), _) | (_, Some("r+")) => Some(hide_r_plus),
        (Some("white"), _) | (None, Some(_)) => Some(false),
        _ => None,
    };
    let genres: Vec<GenreEntry> = node
        .get("genres")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(|g| {
                    let key = g.get("id").and_then(Value::as_i64)?.to_string();
                    Some(GenreEntry {
                        key,
                        name_ru: None,
                        name_en: s(g, "/name").map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SourceTitle {
        provider: "mal".into(),
        external_id: id.to_string(),
        names,
        kind: s(node, "/media_type").and_then(canonical_kind),
        release_status,
        episodes_total: node
            .get("num_episodes")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from(n).ok()),
        episodes_aired: None,
        // секунды → минуты
        duration_min: node
            .get("average_episode_duration")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from((n + 30) / 60).ok())
            .filter(|n| *n > 0),
        year: None,
        aired_on: s(node, "/start_date").and_then(parse_start_date),
        next_episode_at: None,
        next_episode: None,
        score: node
            .get("mean")
            .and_then(Value::as_f64)
            .filter(|x| *x > 0.0 && *x <= 10.0),
        description: s(node, "/synopsis")
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        poster_url: None,
        age_rating: rating.map(str::to_string),
        adult,
        genres,
        popularity: node
            .get("num_list_users")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0),
        cross_ids: Vec::new(),
        franchise: None,
        url: Some(format!("https://myanimelist.net/anime/{id}")),
    })
}

/// `GET /users/{name}/animelist` → записи списка.
pub fn parse_user_list(json: &Value) -> Result<Page<ListEntry>, ProviderError> {
    let list = json
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("mal: no data in animelist".into()))?;
    let mut page = Page::default();
    for item in list {
        let parsed = (|| -> Result<ListEntry, String> {
            let id = item
                .pointer("/node/id")
                .and_then(Value::as_i64)
                .ok_or("list item without node id")?;
            let st = item
                .get("list_status")
                .ok_or("list item without list_status")?;
            let status = match st.get("status").and_then(Value::as_str) {
                Some("watching") => ListStatus::Watching,
                Some("completed") => ListStatus::Completed,
                Some("on_hold") => ListStatus::OnHold,
                Some("dropped") => ListStatus::Dropped,
                Some("plan_to_watch") => ListStatus::Planned,
                other => return Err(format!("unknown list status {other:?}")),
            };
            let score = st.get("score").and_then(Value::as_i64).unwrap_or(0);
            Ok(ListEntry {
                external_id: id.to_string(),
                status,
                progress: st
                    .get("num_episodes_watched")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .clamp(0, i32::MAX as i64) as i32,
                rating: (1..=10).contains(&score).then_some(score as i16),
                note: s(st, "/comments").map(str::to_string),
                adult: match s(item, "/node/nsfw") {
                    Some("black") => Some(true),
                    Some("white" | "gray") => Some(false),
                    _ => None,
                },
            })
        })();
        match parsed {
            Ok(e) => page.items.push(e),
            Err(error) => page.bad.push(BadRecord {
                external_id: item.pointer("/node/id").map(|v| v.to_string()),
                error,
                payload: item.clone(),
            }),
        }
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SEARCH: &str = include_str!("../../../tests/fixtures/providers/mal_search.json");
    const LIST: &str = include_str!("../../../tests/fixtures/providers/mal_user_list.json");

    fn search(hide_r_plus: bool) -> Page<SourceTitle> {
        parse_title_page(&serde_json::from_str(SEARCH).unwrap(), hide_r_plus).unwrap()
    }

    #[test]
    fn search_fixture_is_mapped_to_the_canonical_form() {
        let page = search(false);
        assert_eq!(page.items.len(), 3);
        assert!(page.has_more, "paging.next есть");
        let t = &page.items[0];
        assert_eq!(
            (t.provider.as_str(), t.external_id.as_str()),
            ("mal", "52299")
        );
        assert_eq!(t.kind.as_deref(), Some("tv"));
        assert_eq!(t.release_status, Some(ReleaseStatus::Released));
        assert_eq!(t.episodes_total, Some(12));
        assert_eq!(t.duration_min, Some(24), "1440 с → 24 мин");
        assert_eq!(t.aired_on, NaiveDate::from_ymd_opt(2024, 1, 7));
        assert_eq!(t.score, Some(8.12));
        assert_eq!(t.popularity, None);
        assert_eq!(t.adult, Some(false));
        assert!(
            t.names
                .iter()
                .any(|n| n.name == "Solo Leveling" && n.lang.as_deref() == Some("en"))
        );
        assert!(t.names.iter().any(|n| n.lang.as_deref() == Some("ja")));
        assert_eq!(
            t.url.as_deref(),
            Some("https://myanimelist.net/anime/52299")
        );
        assert!(
            t.genres
                .iter()
                .any(|g| g.key == "1" && g.name_en.as_deref() == Some("Action"))
        );
    }

    #[test]
    fn unknown_future_fields_are_ignored_and_zero_episodes_mean_unknown() {
        let t = &search(false).items[1];
        assert_eq!(t.external_id, "99999999");
        assert_eq!(t.release_status, Some(ReleaseStatus::Ongoing));
        assert_eq!(t.episodes_total, None);
    }

    #[test]
    fn nsfw_black_and_rx_are_adult_and_gray_follows_the_setting() {
        let page = search(false);
        assert_eq!(
            page.items[1].adult,
            Some(false),
            "gray и r+ по умолчанию не скрываются"
        );
        assert_eq!(page.items[2].adult, Some(true), "black/rx — всегда");
        assert_eq!(
            search(true).items[1].adult,
            Some(true),
            "CATALOG_HIDE_R_PLUS скрывает gray и r+"
        );
        let no_flags = parse_node(&json!({"id": 5, "title": "X"}), false).unwrap();
        assert_eq!(no_flags.adult, None, "нет сведений — не голос");
    }

    #[test]
    fn partial_start_dates_are_accepted() {
        assert_eq!(
            parse_start_date("2024"),
            NaiveDate::from_ymd_opt(2024, 1, 1)
        );
        assert_eq!(
            parse_start_date("2024-05"),
            NaiveDate::from_ymd_opt(2024, 5, 1)
        );
        assert_eq!(
            parse_start_date("2024-05-17"),
            NaiveDate::from_ymd_opt(2024, 5, 17)
        );
        assert_eq!(parse_start_date("x"), None);
        assert_eq!(parse_start_date("2024-13"), None);
    }

    #[test]
    fn broken_nodes_go_to_bad() {
        let json = json!({"data": [{"node": {"id": 1, "title": "Ok"}}, {"node": {"title": "no id"}}, {"node": {"id": 2}}], "paging": {}});
        let page = parse_title_page(&json, false).unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.bad.len(), 2);
        assert!(!page.has_more);
        assert!(parse_title_page(&json!({"error": "x"}), false).is_err());
    }

    #[test]
    fn user_list_fixture_maps_statuses_scores_and_adult_hints() {
        let page = parse_user_list(&serde_json::from_str(LIST).unwrap()).unwrap();
        assert_eq!(page.items.len(), 6);
        assert_eq!(page.bad.len(), 1);
        let by = |id: &str| page.items.iter().find(|e| e.external_id == id).unwrap();
        assert_eq!(
            (by("52299").status, by("52299").rating, by("52299").progress),
            (ListStatus::Completed, Some(9), 12)
        );
        assert_eq!(by("21").status, ListStatus::Watching);
        assert_eq!(by("21").rating, None);
        assert_eq!(by("269").status, ListStatus::Planned);
        assert_eq!(by("1").status, ListStatus::OnHold);
        assert_eq!(by("5").status, ListStatus::Dropped);
        assert_eq!(by("7").adult, Some(true));
        assert_eq!(by("21").adult, Some(false));
    }

    #[test]
    fn nicknames_are_percent_encoded() {
        assert_eq!(encode_segment("a b/ё"), "a%20b%2F%D1%91");
    }
}
