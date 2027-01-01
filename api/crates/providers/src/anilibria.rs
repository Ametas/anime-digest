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

mod parse;
pub use parse::*;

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

#[cfg(test)]
mod tests;
