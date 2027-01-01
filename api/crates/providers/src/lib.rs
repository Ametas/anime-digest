//! Слой источников метаданных каталога (docs/catalog-providers-design.md).
//!
//! Каждый источник — реализация [`Provider`]: объявляет [`Capabilities`] и отдаёт только заявленное, возвращая единый вид
//! ([`SourceTitle`], [`ScheduleEvent`], [`ListEntry`]). Все запросы идут через [`Gate`] (лимитер, выключатель, повторы, здоровье),
//! общий для API и воркера. [`Registry`] строится из конфигурации: выключенный источник не создаётся, система работает при любом поднаборе.
//!
//! Провайдеры:
//! * [`shikimori`] — GraphQL (списки пользователей через REST);
//! * [`anilist`] — GraphQL;
//! * [`mal`] — официальный REST API v2 (нужен `MAL_CLIENT_ID`);
//! * [`anilibria`] — AniLiberty REST v1 (метаданные и расписание; потоковые ссылки и торренты не читаются и не хранятся);
//! * [`kitsu`] — живой поиск, пакет по id и публичные списки для импорта; сам создаёт тайтлы, поэтому каталог на нём работает и без Shikimori;
//! * [`yummyanime`] — живой поиск, пакет по id и публичные списки для импорта (тайтлов не создаёт: запись принимается по id Shikimori или MAL).

pub mod adult;
pub mod anilibria;
pub mod anilist;
pub mod annict;
pub mod cast;
pub mod characters;
pub mod config;
pub mod gate;
pub mod kitsu;
pub mod kitsu_franchise;
pub mod kitsu_texts;
pub mod limiter;
pub mod mal;
pub mod mangaupdates;
pub mod names;
pub mod shikimori;
pub mod story;
pub mod text;
pub mod types;
pub mod yummyanime;

use std::{collections::HashMap, sync::Arc, time::Duration};

use anyhow::Result;
use async_trait::async_trait;
use redis::aio::ConnectionManager;

pub use config::{Priorities, ProviderSettings, ProvidersConfig};
pub use gate::{BreakerConfig, BreakerState, DayCalls, Gate, GateConfig, ProviderHealth};
pub use limiter::{Busy, Class, ProviderLimiter, Rates};
pub use types::{
    BadRecord, Capabilities, CrossId, Franchise, FranchiseMember, GenreEntry, ListEntry,
    ListStatus, MediaType, NameEntry, NameKind, NewsItem, Page, ReleaseStatus, ScheduleEvent,
    ScheduleKind, Screenshot, SourceTitle, TimePrecision,
};

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    /// Провайдер не заявил эту возможность.
    #[error("provider does not support {0}")]
    Unsupported(&'static str),
    /// Не дождались слота лимитера.
    #[error("provider limiter is busy")]
    Busy(Busy),
    /// Источник ответил 429; все процессы молчат указанное время.
    #[error("provider rate limited us")]
    RateLimited(Duration),
    /// Выключатель разомкнут: источник недавно часто отказывал.
    #[error("provider circuit breaker is open")]
    BreakerOpen(Duration),
    #[error("not found at provider")]
    NotFound,
    /// Список закрыт или доступ запрещён.
    #[error("forbidden or private at provider")]
    Forbidden,
    /// Сеть, 5xx, заглушка защиты вместо ответа.
    #[error("provider unavailable: {0}")]
    Unavailable(String),
    /// Ответ получен, но разобрать его целиком нельзя (отдельные битые записи сюда не относятся: они уходят в `Page::bad`).
    #[error("bad response: {0}")]
    BadResponse(String),
}

impl ProviderError {
    /// Временная ошибка: стоит повторить позже, а не считать запрос неправильным.
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Busy(_) | Self::RateLimited(_) | Self::BreakerOpen(_) | Self::Unavailable(_)
        )
    }
}

/// Как ждать слот лимитера: фоновый запрос ждёт долго, интерактивный — недолго (но достаточно, чтобы несколько одновременных поисков прошли
/// друг за другом при 3 запросах в секунду: очереди нет, каждый запрос сам ждёт свой слот).
#[derive(Debug, Clone, Copy)]
pub struct Call {
    pub class: Class,
    pub wait: Duration,
}

impl Call {
    pub fn worker() -> Self {
        Self {
            class: Class::Worker,
            wait: Duration::from_secs(120),
        }
    }

    pub fn api() -> Self {
        Self {
            class: Class::Api,
            wait: Duration::from_millis(4000),
        }
    }
}

/// Каталог манги у источника ([`Provider::manga`]).
#[async_trait]
pub trait MangaCatalog: Send + Sync {
    /// Поиск по названию, страница `page` (с 1).
    async fn search_manga(
        &self,
        call: Call,
        query: &str,
        page: u32,
        limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError>;

    /// Пакет по идентификаторам источника.
    async fn get_manga(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Page<SourceTitle>, ProviderError>;

    /// Популярная манга, страница `page` (с 1): наполнение каталога для подбора. Только с разрешённым обходом (`bulk_crawl`).
    async fn popular_manga(
        &self,
        call: Call,
        page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError>;

    /// Публичный список манги пользователя целиком (`ListEntry::progress` — главы).
    async fn manga_list(&self, call: Call, user: &str) -> Result<Page<ListEntry>, ProviderError>;
}

/// Записи источника по номерам в нужном разделе. Единственное место выбора между аниме и мангой для таких запросов.
pub async fn fetch(
    provider: &dyn Provider,
    media: MediaType,
    call: Call,
    ids: &[String],
) -> Result<Page<SourceTitle>, ProviderError> {
    match media {
        MediaType::Anime => provider.get_many(call, ids).await,
        MediaType::Manga => {
            let manga = provider
                .manga()
                .ok_or(ProviderError::Unsupported("manga"))?;
            manga.get_manga(call, ids).await
        }
    }
}

#[async_trait]
pub trait Provider: Send + Sync {
    /// Каталог манги; `None` — источник знает только аниме.
    fn manga(&self) -> Option<&dyn MangaCatalog> {
        None
    }

    /// Лента вышедших глав манги; `None` — источник её не ведёт.
    fn chapters(&self) -> Option<&dyn mangaupdates::ChapterFeed> {
        None
    }

    fn code(&self) -> &'static str;
    fn capabilities(&self) -> Capabilities;
    fn gate(&self) -> &Gate;

    /// Поиск по названию, первая страница.
    async fn search(
        &self,
        call: Call,
        query: &str,
        limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        self.search_page(call, query, 1, limit).await
    }

    /// Поиск по названию, страница `page` (с 1) по `limit` записей. `Page::has_more` — есть ли следующая страница.
    async fn search_page(
        &self,
        _call: Call,
        _query: &str,
        _page: u32,
        _limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        Err(ProviderError::Unsupported("search"))
    }

    /// Пакет по идентификаторам провайдера.
    async fn get_many(
        &self,
        _call: Call,
        _ids: &[String],
    ) -> Result<Page<SourceTitle>, ProviderError> {
        Err(ProviderError::Unsupported("batch_get"))
    }

    /// Онгоинги и анонсы, страница за страницей (с 1).
    async fn list_ongoing(
        &self,
        _call: Call,
        _page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        Err(ProviderError::Unsupported("list_ongoing"))
    }

    /// Постраничный обход каталога по популярности (только если разрешён условиями: `Capabilities::bulk_crawl`).
    async fn list_popular(
        &self,
        _call: Call,
        _page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        Err(ProviderError::Unsupported("bulk_crawl"))
    }

    /// События выхода серий (недельное расписание, ближайшие эфиры).
    async fn schedule(&self, _call: Call) -> Result<Vec<ScheduleEvent>, ProviderError> {
        Err(ProviderError::Unsupported("schedule"))
    }

    /// История публикаций для уже сопоставленного релиза с русской озвучкой.
    async fn dub_history(
        &self,
        _call: Call,
        _external_id: &str,
    ) -> Result<Vec<ScheduleEvent>, ProviderError> {
        Err(ProviderError::Unsupported("dub_history"))
    }

    /// Последние записи новостного раздела о тайтлах вида `media`, новые первыми.
    async fn news(&self, _media: MediaType, _call: Call) -> Result<Vec<NewsItem>, ProviderError> {
        Err(ProviderError::Unsupported("news"))
    }

    /// Адреса статей Википедии о тайтле, как их указал источник.
    async fn articles(
        &self,
        _media: MediaType,
        _call: Call,
        _external_id: &str,
    ) -> Result<Vec<String>, ProviderError> {
        Err(ProviderError::Unsupported("articles"))
    }

    /// Состав франшизы, к которой принадлежит тайтл `external_id` (только если `Capabilities::franchises`).
    async fn franchise(&self, _call: Call, _external_id: &str) -> Result<Franchise, ProviderError> {
        Err(ProviderError::Unsupported("franchises"))
    }

    /// Кадры из тайтлов: внешний id → кадры в порядке источника. Тайтла нет в ответе — источник его не знает.
    async fn screenshots(
        &self,
        _call: Call,
        _ids: &[String],
    ) -> Result<HashMap<String, Vec<Screenshot>>, ProviderError> {
        Err(ProviderError::Unsupported("screenshots"))
    }

    /// Главные герои тайтлов: внешний id тайтла → персонажи в порядке источника. Тайтла нет в ответе — источник его не знает.
    async fn main_characters(
        &self,
        _call: Call,
        _ids: &[String],
    ) -> Result<HashMap<String, Vec<characters::Character>>, ProviderError> {
        Err(ProviderError::Unsupported("characters"))
    }

    /// Описание персонажа и номера всех, кто его озвучивал.
    async fn character(
        &self,
        _call: Call,
        _id: &str,
    ) -> Result<characters::CharacterDetails, ProviderError> {
        Err(ProviderError::Unsupported("characters"))
    }

    /// Имена людей по номерам, в порядке номеров.
    async fn people(
        &self,
        _call: Call,
        _ids: &[String],
    ) -> Result<Vec<characters::Person>, ProviderError> {
        Err(ProviderError::Unsupported("characters"))
    }

    /// Состав озвучки тайтла по его внешнему id.
    async fn cast(&self, _call: Call, _id: &str) -> Result<Vec<cast::CastMember>, ProviderError> {
        Err(ProviderError::Unsupported("cast"))
    }

    /// «С этим смотрят»: внешние id тайтлов, похожих на `external_id`, в порядке источника (самые похожие первыми). Пустой список — похожих нет.
    async fn similar(
        &self,
        _media: MediaType,
        _call: Call,
        _external_id: &str,
    ) -> Result<Vec<String>, ProviderError> {
        Err(ProviderError::Unsupported("similar"))
    }

    /// Английские названия и описания по номерам MyAnimeList (они же номера Shikimori), до [`kitsu_texts::TEXTS_BATCH`] за раз.
    async fn texts_by_mal(
        &self,
        _media: MediaType,
        _call: Call,
        _mal_ids: &[String],
    ) -> Result<Vec<kitsu_texts::TitleText>, ProviderError> {
        Err(ProviderError::Unsupported("texts"))
    }

    /// В каком источнике каталога ключуются записи списка (`ListEntry::external_id`). По умолчанию в своём; источник без каталога (Kitsu)
    /// отдаёт id другого источника (MyAnimeList = Shikimori), и тайтлы ищутся и подгружаются через него.
    fn list_id_space(&self) -> &'static str {
        self.code()
    }

    /// Публичный список пользователя целиком.
    async fn user_list(&self, _call: Call, _user: &str) -> Result<Page<ListEntry>, ProviderError> {
        Err(ProviderError::Unsupported("user_lists"))
    }
}

/// События выхода японских серий из записей провайдера: у записи с известным временем и номером следующей серии — одно событие.
/// Так расписание берётся из обычного пакетного запроса (Shikimori, AniList), без отдельного запроса «расписания».
pub fn air_events(provider: &str, items: &[SourceTitle]) -> Vec<ScheduleEvent> {
    items
        .iter()
        .filter_map(|t| {
            Some(ScheduleEvent {
                provider: provider.to_string(),
                external_id: t.external_id.clone(),
                kind: ScheduleKind::AirJp,
                episode: f64::from(t.next_episode?),
                at: t.next_episode_at?,
                precision: TimePrecision::Exact,
            })
        })
        .collect()
}

/// Включённые провайдеры. Дёшево клонируется.
#[derive(Clone)]
pub struct Registry {
    providers: Vec<Arc<dyn Provider>>,
    cfg: Arc<ProvidersConfig>,
}

impl Registry {
    /// Строит реестр из конфигурации: создаются только включённые провайдеры.
    pub fn build(cfg: ProvidersConfig, redis: ConnectionManager, prefix: &str) -> Result<Self> {
        let mut providers: Vec<Arc<dyn Provider>> = Vec::new();
        // Провайдеры создаются для всех, кого можно включить (допущены политикой и с учётными данными), а не только для включённых сейчас:
        // админка включает и выключает источник на ходу, пересборки реестра нет. Выключенный в запросах не участвует (см. `enabled`).
        for settings in cfg.providers.iter().filter(|s| s.unavailable.is_none()) {
            let gate = Gate::new(
                settings.code,
                redis.clone(),
                prefix.to_string(),
                settings.gate,
            );
            let provider: Arc<dyn Provider> = match settings.code {
                "shikimori" => Arc::new(shikimori::ShikimoriProvider::new(settings.clone(), gate)?),
                "anilist" => Arc::new(anilist::AniListProvider::new(settings.clone(), gate)?),
                "mal" => Arc::new(mal::MalProvider::new(
                    settings.clone(),
                    gate,
                    cfg.hide_r_plus,
                )?),
                "anilibria" => {
                    Arc::new(anilibria::AniLibertyProvider::new(settings.clone(), gate)?)
                }
                "annict" => Arc::new(annict::AnnictProvider::new(settings.clone(), gate)?),
                "kitsu" => Arc::new(kitsu::KitsuProvider::new(settings.clone(), gate)?),
                "yummyanime" => {
                    Arc::new(yummyanime::YummyAnimeProvider::new(settings.clone(), gate)?)
                }
                "mangaupdates" => Arc::new(mangaupdates::MangaUpdatesProvider::new(
                    settings.clone(),
                    gate,
                )?),
                other => anyhow::bail!("unknown provider {other}"),
            };
            providers.push(provider);
        }
        Ok(Self {
            providers,
            cfg: Arc::new(cfg),
        })
    }

    /// Реестр без провайдеров (оффлайн-стенд): всё работает по локальному каталогу.
    pub fn empty(cfg: ProvidersConfig) -> Self {
        for settings in &cfg.providers {
            settings.enabled.set(false);
        }
        Self {
            providers: Vec::new(),
            cfg: Arc::new(cfg),
        }
    }

    /// Для тестов и сборки вручную: включены ровно переданные провайдеры.
    pub fn with_providers(cfg: ProvidersConfig, providers: Vec<Arc<dyn Provider>>) -> Self {
        for settings in &cfg.providers {
            settings
                .enabled
                .set(providers.iter().any(|p| p.code() == settings.code));
        }
        Self {
            providers,
            cfg: Arc::new(cfg),
        }
    }

    pub fn config(&self) -> &ProvidersConfig {
        &self.cfg
    }

    /// Включённые сейчас провайдеры.
    pub fn all(&self) -> Vec<Arc<dyn Provider>> {
        self.providers
            .iter()
            .filter(|p| self.is_on(p.code()))
            .cloned()
            .collect()
    }

    /// Источник включён сейчас: переключатель в настройках (его меняет админка).
    fn is_on(&self, code: &str) -> bool {
        self.cfg.settings(code).is_some_and(|s| s.enabled.get())
    }

    /// Включённый провайдер по коду; выключенного (в том числе выключенного админкой) нет.
    pub fn get(&self, code: &str) -> Option<Arc<dyn Provider>> {
        if !self.is_on(code) {
            return None;
        }
        self.providers.iter().find(|p| p.code() == code).cloned()
    }

    pub fn is_enabled(&self, code: &str) -> bool {
        self.get(code).is_some()
    }

    /// Включённые провайдеры с нужной возможностью в порядке приоритета.
    pub fn with(&self, has: impl Fn(&Capabilities) -> bool) -> Vec<Arc<dyn Provider>> {
        let order = self.cfg.priorities.default_order();
        let mut list: Vec<Arc<dyn Provider>> = self
            .providers
            .iter()
            .filter(|p| self.is_on(p.code()) && has(&p.capabilities()))
            .cloned()
            .collect();
        list.sort_by_key(|p| {
            order
                .iter()
                .position(|c| c == p.code())
                .unwrap_or(usize::MAX)
        });
        list
    }

    /// Здоровье всех известных провайдеров. У созданных (даже выключенных сейчас) есть счётчики и возможности, у недоступных — только причина.
    pub async fn health(&self) -> Vec<ProviderStatus> {
        let mut out = Vec::new();
        for settings in &self.cfg.providers {
            let built = self.providers.iter().find(|p| p.code() == settings.code);
            out.push(ProviderStatus {
                provider: settings.code.to_string(),
                // включён: создан и переключатель в положении «вкл» (реестр без провайдеров ничего не включает)
                enabled: built.is_some() && settings.enabled.get(),
                default_enabled: settings.default_enabled,
                unavailable: settings.unavailable,
                policy: settings.status,
                blocked_by_policy: settings.blocked_by_policy,
                capabilities: built.map(|p| p.capabilities()),
                health: match built {
                    Some(p) => Some(p.gate().health().await),
                    None => None,
                },
            });
        }
        out
    }
}

/// Строка эндпоинта здоровья: действующая конфигурация и состояние источника.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ProviderStatus {
    pub provider: String,
    /// Включён сейчас (с учётом переключения в админке).
    pub enabled: bool,
    /// Значение из `.env` (`CATALOG_PROVIDERS`): отличается от `enabled`, если источник переключили в админке.
    pub default_enabled: bool,
    /// Почему источник нельзя включить из админки; `None` — можно.
    pub unavailable: Option<config::ProviderUnavailable>,
    /// Статус допуска из политики источников.
    pub policy: config::PolicyStatus,
    /// Источник перечислен в `CATALOG_PROVIDERS`, но политика его не допускает: он не синхронизируется и недоступен.
    pub blocked_by_policy: bool,
    pub capabilities: Option<Capabilities>,
    pub health: Option<ProviderHealth>,
}

/// Общий разбор ответа: JSON-тело или ошибка «источник вернул не то» (заглушка защиты вместо ответа считается отказом).
pub(crate) async fn read_json(
    gate: &Gate,
    response: reqwest::Response,
) -> Result<serde_json::Value, ProviderError> {
    let status = response.status();
    let body = response
        .bytes()
        .await
        .map_err(|e| ProviderError::Unavailable(format!("read body: {}", e.without_url())))?;
    match serde_json::from_slice::<serde_json::Value>(&body) {
        Ok(v) => Ok(v),
        Err(e) => {
            let msg = format!("status {status}, not json: {e}");
            gate.report_failure(&msg).await;
            Err(ProviderError::Unavailable(msg))
        }
    }
}

/// HTTP-клиент провайдера: свой `User-Agent`, ограниченные редиректы; таймаут задаёт шлюз на каждый запрос.
pub(crate) fn http_client(settings: &ProviderSettings) -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(settings.user_agent.clone())
        .redirect(reqwest::redirect::Policy::limited(3))
        .build()?)
}
