use crate::gate::GateConfig;
use std::{
    collections::HashMap,
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Известные источники (порядок — приоритет по умолчанию).
pub const KNOWN: [&str; 8] = [
    "shikimori",
    "anilist",
    "mal",
    "anilibria",
    "annict",
    "kitsu",
    "yummyanime",
    "mangaupdates",
];

/// Группы полей, для которых задаётся свой список приоритета.
pub const GROUPS: [&str; 13] = [
    "names_ru",
    "name_orig",
    "kind",
    "status",
    "episodes",
    "dates",
    "score",
    "description",
    "poster",
    "age_rating",
    "genres",
    "popularity",
    "next_episode",
];

/// Секрет, который нельзя печатать.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// Статус допуска источника из политики (`docs/sources-policy.md`). Доступ дают только `Confirmed` и `OwnerAccepted`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PolicyStatus {
    /// Условия прочитаны и разрешают такое использование.
    Confirmed,
    /// Решение владельца: условия явного разрешения не дают (или их нет), риск принят. Не равно `Confirmed`.
    OwnerAccepted,
    /// Нужно разрешение правообладателя.
    NeedsPermission,
    Forbidden,
    /// Условия не выяснены.
    Unknown,
}

impl PolicyStatus {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_lowercase().as_str() {
            "confirmed" => Self::Confirmed,
            "owner_accepted" => Self::OwnerAccepted,
            "needs_permission" => Self::NeedsPermission,
            "forbidden" => Self::Forbidden,
            "unknown" => Self::Unknown,
            _ => return None,
        })
    }

    /// Даёт ли статус право использовать источник (поиск, синхронизация, импорт).
    pub fn grants_access(self) -> bool {
        matches!(self, Self::Confirmed | Self::OwnerAccepted)
    }
}

/// Как отдавать изображения источника.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagePolicy {
    /// Отдаём адрес изображения источника (хотлинк); своего кеша изображений нет.
    Hotlink,
    /// Адрес не отдаём.
    None,
}

/// Атрибуция, обязательная по условиям источника: данные для слоя отображения.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Attribution {
    pub text: Option<String>,
    pub url: Option<String>,
}

/// Выключатель источника, который можно переключать на ходу (админка). Копии настроек делят одно значение: переключили у одной — видно у всех
/// (реестр, задачи воркера, обработчики API держат свои копии настроек).
#[derive(Debug, Clone)]
pub struct Switch(Arc<AtomicBool>);

impl Switch {
    pub fn new(on: bool) -> Self {
        Self(Arc::new(AtomicBool::new(on)))
    }

    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, on: bool) {
        self.0.store(on, Ordering::Relaxed);
    }
}

/// Почему источник нельзя включить.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProviderUnavailable {
    /// Политика источников его не допускает (`<P>_STATUS`, `docs/sources-policy.md`).
    Policy,
    /// Не заданы его учётные данные (MAL: `MAL_CLIENT_ID`, Annict: `ANNICT_TOKEN`, MangaUpdates: `MANGAUPDATES_CONTACT`).
    Credentials,
}

#[derive(Debug, Clone)]
pub struct ProviderSettings {
    pub code: &'static str,
    /// Итог: источник работает сейчас. Начальное значение — перечислен в `CATALOG_PROVIDERS` **и** допущен политикой либо задан
    /// `CATALOG_ALLOW_UNCONFIRMED`; дальше его меняет админка (`catalog.provider_switches`), пока политика и учётные данные позволяют.
    pub enabled: Switch,
    /// Значение из `.env` (`CATALOG_PROVIDERS`): к нему возвращается источник, когда переключение в админке снято.
    pub default_enabled: bool,
    /// Почему источник нельзя включить из админки; `None` — можно.
    pub unavailable: Option<ProviderUnavailable>,
    /// Источник перечислен в `CATALOG_PROVIDERS`, но политика его не допускает: он не синхронизируется и недоступен.
    pub blocked_by_policy: bool,
    pub status: PolicyStatus,
    /// Можно ли пересылать запросы пользователей в источник.
    pub live_search: bool,
    /// Можно ли сохранять данные тайтла, когда пользователь добавил его в дневник.
    pub store_on_add: bool,
    /// Срок кеша живого поиска в Redis; 0 — не кешировать.
    pub cache_ttl: Duration,
    pub images: ImagePolicy,
    pub attribution: Option<Attribution>,
    pub base_url: String,
    pub user_agent: String,
    pub gate: GateConfig,
    /// Учётные данные (MAL: `X-MAL-CLIENT-ID`).
    pub client_id: Option<Secret>,
    /// Токен доступа (Annict: `Authorization: Bearer`, только чтение).
    pub token: Option<Secret>,
    /// Разрешён ли постраничный обход каталога (условия AniList и MAL его запрещают, поэтому по умолчанию выключен).
    pub bulk_crawl: bool,
    /// Может ли провайдер создавать новые тайтлы в каталоге (иначе неопознанное уходит в карантин).
    pub can_create_titles: bool,
}

/// Списки приоритета: общий и по группам полей.
#[derive(Debug, Clone)]
pub struct Priorities {
    default: Vec<String>,
    groups: HashMap<String, Vec<String>>,
}

impl Priorities {
    pub fn new(default: Vec<String>, groups: HashMap<String, Vec<String>>) -> Self {
        Self { default, groups }
    }

    pub fn default_order(&self) -> &[String] {
        &self.default
    }

    /// Приоритет группы полей: свой список или общий.
    pub fn order(&self, group: &str) -> &[String] {
        self.groups
            .get(group)
            .map(Vec::as_slice)
            .unwrap_or(&self.default)
    }

    /// Место провайдера в списке группы (меньше — важнее); неизвестные идут в конец.
    pub fn rank(&self, group: &str, provider: &str) -> usize {
        self.order(group)
            .iter()
            .position(|p| p == provider)
            .unwrap_or(usize::MAX)
    }
}

impl Default for Priorities {
    fn default() -> Self {
        Self {
            default: KNOWN.iter().map(|s| s.to_string()).collect(),
            groups: HashMap::new(),
        }
    }
}
