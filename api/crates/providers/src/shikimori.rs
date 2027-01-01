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
    ProviderError, ProviderSettings, ReleaseStatus, Screenshot, SourceTitle,
    characters::{Character, CharacterDetails, Person},
    read_json, story,
    text::clean_description,
    types::{MANGA_KINDS, canonical_kind},
};

mod characters;
mod client;
mod rates;
mod related;
mod titles;
pub use rates::*;
pub use related::*;
pub use titles::*;

const FIELDS: &str = "id malId name russian licenseNameRu english japanese synonyms kind rating score status episodes episodesAired duration \
    airedOn { date } nextEpisodeAt isCensored poster { originalUrl mainUrl } genres { id name russian kind } description \
    statusesStats { status count } franchise origin related { relationKind manga { id } }";
/// То же для манги: главы и тома вместо серий, возрастного рейтинга и расписания нет.
const MANGA_FIELDS: &str = "id malId name russian licenseNameRu english japanese synonyms kind score status chapters volumes \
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

/// Имя списка в GraphQL.
fn root(media: MediaType) -> &'static str {
    match media {
        MediaType::Anime => "animes",
        MediaType::Manga => "mangas",
    }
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

fn clean_ids(ids: &[String]) -> Vec<String> {
    ids.iter()
        .filter(|i| !i.is_empty() && i.len() <= 16 && i.bytes().all(|b| b.is_ascii_alphanumeric()))
        .cloned()
        .collect()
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

    async fn main_characters(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<HashMap<String, Vec<Character>>, ProviderError> {
        self.main_characters_of(call, ids).await
    }

    async fn character(&self, call: Call, id: &str) -> Result<CharacterDetails, ProviderError> {
        self.character_of(call, id).await
    }

    async fn people(&self, call: Call, ids: &[String]) -> Result<Vec<Person>, ProviderError> {
        self.people_of(call, ids).await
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

#[cfg(test)]
mod tests;
