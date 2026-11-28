//! Конфигурация слоя источников. Всё из окружения: включение источников, адреса, лимиты, учётные данные, приоритеты слияния.
//! Секреты (`MAL_CLIENT_ID`) только отсюда и не попадают в логи (`Debug` скрывает значение).

use std::{collections::HashMap, fmt, time::Duration};

use anyhow::{Result, bail};

use super::{
    gate::{BreakerConfig, GateConfig},
    limiter::Rates,
};

/// Известные источники (порядок — приоритет по умолчанию).
pub const KNOWN: [&str; 5] = ["shikimori", "anilist", "mal", "anilibria", "annict"];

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

#[derive(Debug, Clone)]
pub struct ProviderSettings {
    pub code: &'static str,
    /// Итог: источник работает (перечислен в `CATALOG_PROVIDERS` **и** допущен политикой либо задан `CATALOG_ALLOW_UNCONFIRMED`).
    pub enabled: bool,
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

#[derive(Debug, Clone)]
pub struct ProvidersConfig {
    /// Настройки всех известных источников (включённые и нет).
    pub providers: Vec<ProviderSettings>,
    pub priorities: Priorities,
    /// Порядок выбора нейтральной ссылки на тайтл и исключения (провайдеры, ссылки на которые аудитории недоступны).
    pub link_priority: Vec<String>,
    pub link_exclude: Vec<String>,
    /// `r_plus` у Shikimori и `gray`/`r+` у MAL считать 18+. По умолчанию нет.
    pub hide_r_plus: bool,
    /// Прежний запасной поиск: найденное при обычном поиске по каталогу сохраняется в каталог. По умолчанию выключен:
    /// в постоянное хранилище попадает только то, что пользователь добавил в дневник.
    pub remote_fill: bool,
    /// Источник по умолчанию для живого поиска (`SEARCH_DEFAULT_SOURCE`); пусто — первый допущенный в порядке приоритета.
    pub default_search_source: Option<String>,
    /// Квота живых запросов к источникам на пользователя в минуту (считаются только промахи кеша).
    pub search_quota_per_min: u32,
    /// Подписка на выход русской озвучки (`DUB_SUBSCRIPTIONS_ENABLED`, по умолчанию выключена). Нужен допущенный источник расписания озвучки (AniLiberty).
    pub dub_subscriptions: bool,
}

impl ProvidersConfig {
    pub fn settings(&self, code: &str) -> Option<&ProviderSettings> {
        self.providers.iter().find(|s| s.code == code)
    }

    /// Источники, доступные пользователю для живого поиска, в порядке приоритета слияния.
    pub fn searchable(&self) -> Vec<&ProviderSettings> {
        let mut list: Vec<&ProviderSettings> = self
            .providers
            .iter()
            .filter(|s| s.enabled && s.live_search)
            .collect();
        let order = self.priorities.default_order();
        list.sort_by_key(|s| order.iter().position(|c| c == s.code).unwrap_or(usize::MAX));
        list
    }

    /// Источник по умолчанию для живого поиска: заданный и доступный, иначе первый доступный.
    pub fn default_search(&self) -> Option<&ProviderSettings> {
        let list = self.searchable();
        self.default_search_source
            .as_deref()
            .and_then(|c| list.iter().copied().find(|s| s.code == c))
            .or_else(|| list.first().copied())
    }

    pub fn enabled_codes(&self) -> Vec<&'static str> {
        self.providers
            .iter()
            .filter(|s| s.enabled)
            .map(|s| s.code)
            .collect()
    }

    /// Конфигурация с одним включённым Shikimori и значениями по умолчанию (тесты, оффлайн-стенд).
    pub fn defaults() -> Self {
        Self::from_lookup(&|_| None).expect("defaults are valid")
    }

    pub fn from_lookup(get: &dyn Fn(&str) -> Option<String>) -> Result<Self> {
        let var = |key: &str| get(key).filter(|v| !v.trim().is_empty());
        let num = |key: &str, default: u32| -> Result<u32> {
            match var(key) {
                None => Ok(default),
                Some(v) => v
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| anyhow::anyhow!("{key} must be a number")),
            }
        };
        let flag = |key: &str, default: bool| -> Result<bool> {
            match var(key).as_deref().map(str::trim) {
                None => Ok(default),
                Some("true" | "1") => Ok(true),
                Some("false" | "0") => Ok(false),
                Some(other) => bail!("{key} must be true or false, got {other:?}"),
            }
        };
        let list = |key: &str| -> Option<Vec<String>> {
            var(key).map(|v| {
                v.split(',')
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
        };
        let known = |key: &str, items: &[String]| -> Result<()> {
            for c in items {
                if !KNOWN.contains(&c.as_str()) {
                    bail!(
                        "{key}: unknown provider {c:?} (known: {})",
                        KNOWN.join(", ")
                    );
                }
            }
            Ok(())
        };

        // Пусто — по умолчанию один Shikimori; `none` — осознанно ни одного источника (каталог живёт на сохранённых данных).
        let enabled = list("CATALOG_PROVIDERS")
            .map(|l| l.into_iter().filter(|c| c != "none").collect())
            .unwrap_or_else(|| vec!["shikimori".to_string()]);
        known("CATALOG_PROVIDERS", &enabled)?;

        let breaker = BreakerConfig {
            failures: num("PROVIDER_BREAKER_FAILURES", 5)?.max(1),
            window: Duration::from_secs(num("PROVIDER_BREAKER_WINDOW_SECS", 60)?.max(1) as u64),
            open_for: Duration::from_secs(num("PROVIDER_BREAKER_OPEN_SECS", 60)?.max(1) as u64),
        };
        let retries = num("PROVIDER_RETRIES", 2)?.min(5);
        // Запрос, который ждёт человек, не дольше 6 секунд (клиент бота ждёт 10): иначе пользователь видит общую ошибку вместо «источник недоступен».
        let api_timeout =
            Duration::from_secs(num("PROVIDER_API_TIMEOUT_SECS", 6)?.clamp(1, 9) as u64);
        let user_agent_default = format!("anime-hub-catalog/{}", env!("CARGO_PKG_VERSION"));
        let common_ua = var("CATALOG_USER_AGENT").unwrap_or(user_agent_default);

        // (код, префикс переменных, адрес по умолчанию, rps, rpm worker, rpm api, документированный потолок rpm, bulk, create)
        struct Def {
            code: &'static str,
            prefix: &'static str,
            base: &'static str,
            rps: u32,
            rpm_worker: u32,
            rpm_api: u32,
            ceil_rps: u32,
            ceil_rpm: u32,
            bulk: bool,
            create: bool,
            timeout: u32,
            status: PolicyStatus,
            images: ImagePolicy,
        }
        // Значения лимитов ниже реальных порогов: Shikimori 5 rps/90 rpm (документация), AniList сейчас 30 rpm (заголовок X-RateLimit-Limit;
        // в документации 90), у MAL и AniLiberty числа не опубликованы — осторожные.
        let defs = [
            Def {
                code: "shikimori",
                prefix: "SHIKIMORI",
                base: "https://shikimori.io",
                rps: 3,
                rpm_worker: 45,
                rpm_api: 60,
                ceil_rps: 5,
                ceil_rpm: 90,
                bulk: true,
                create: true,
                timeout: 10,
                status: PolicyStatus::OwnerAccepted,
                images: ImagePolicy::Hotlink,
            },
            Def {
                code: "anilist",
                prefix: "ANILIST",
                base: "https://graphql.anilist.co",
                rps: 1,
                rpm_worker: 15,
                rpm_api: 24,
                ceil_rps: 2,
                ceil_rpm: 90,
                bulk: false,
                create: true,
                timeout: 10,
                status: PolicyStatus::NeedsPermission,
                images: ImagePolicy::Hotlink,
            },
            Def {
                code: "mal",
                prefix: "MAL",
                base: "https://api.myanimelist.net/v2",
                rps: 1,
                rpm_worker: 12,
                rpm_api: 20,
                ceil_rps: 3,
                ceil_rpm: 60,
                bulk: false,
                create: true,
                timeout: 10,
                status: PolicyStatus::NeedsPermission,
                images: ImagePolicy::None,
            },
            Def {
                code: "anilibria",
                prefix: "ANILIBRIA",
                base: "https://anilibria.top/api/v1",
                rps: 2,
                rpm_worker: 45,
                rpm_api: 60,
                ceil_rps: 5,
                ceil_rpm: 120,
                bulk: false,
                create: false,
                timeout: 15,
                status: PolicyStatus::Unknown,
                images: ImagePolicy::Hotlink,
            },
            // Annict: условия API прочитаны и разрешают наш сценарий (confirmed); нужен токен. Изображения по умолчанию не отдаём: Annict
            // не вправе разрешать их использование и запрещает их перераспределять и менять. Тайтлы сам не создаёт: статуса выхода у него нет.
            Def {
                code: "annict",
                prefix: "ANNICT",
                base: "https://api.annict.com",
                rps: 2,
                rpm_worker: 30,
                rpm_api: 120,
                ceil_rps: 5,
                ceil_rpm: 600,
                bulk: false,
                create: false,
                timeout: 10,
                status: PolicyStatus::Confirmed,
                images: ImagePolicy::None,
            },
        ];

        // Только для разработки и тестов: источники без допуска политики. В продакшене не задаётся.
        let allow_unconfirmed = flag("CATALOG_ALLOW_UNCONFIRMED", false)?;
        let mut providers = Vec::new();
        for d in &defs {
            let p = d.prefix;
            let rates = Rates {
                per_sec: num(&format!("{p}_RPS"), d.rps)?.max(1),
                rpm_worker: num(&format!("{p}_RPM_WORKER"), d.rpm_worker)?.max(1),
                rpm_api: num(&format!("{p}_RPM_API"), d.rpm_api)?.max(1),
            };
            // Опечатка в конфиге не должна позволить превысить известный предел источника.
            if rates.per_sec > d.ceil_rps
                || rates.rpm_api > d.ceil_rpm
                || rates.rpm_worker > d.ceil_rpm
            {
                bail!(
                    "{p}_RPS/{p}_RPM_*: limits above {} rps / {} rpm are not allowed for {}",
                    d.ceil_rps,
                    d.ceil_rpm,
                    d.code
                );
            }
            let user_agent = if d.code == "shikimori" {
                // Требование Shikimori: название OAuth-приложения в User-Agent.
                format!(
                    "{}/{}",
                    var("SHIKIMORI_APP_NAME").unwrap_or_else(|| "anime-hub-diary".into()),
                    env!("CARGO_PKG_VERSION")
                )
            } else {
                common_ua.clone()
            };
            let mut gate = GateConfig::new(rates);
            gate.breaker = breaker;
            gate.retries = retries;
            gate.api_timeout = api_timeout;
            gate.timeout =
                Duration::from_secs(num(&format!("{p}_TIMEOUT_SECS"), d.timeout)?.max(1) as u64);
            let status = match var(&format!("{p}_STATUS")) {
                None => d.status,
                Some(v) => PolicyStatus::parse(&v).ok_or_else(|| {
                    anyhow::anyhow!(
                        "{p}_STATUS must be one of confirmed, owner_accepted, needs_permission, forbidden, unknown, got {v:?}"
                    )
                })?,
            };
            let requested = enabled.iter().any(|c| c == d.code);
            let blocked_by_policy = requested && !status.grants_access() && !allow_unconfirmed;
            let images = match var(&format!("{p}_IMAGES")).as_deref().map(str::trim) {
                None => d.images,
                Some("hotlink") => ImagePolicy::Hotlink,
                Some("none") => ImagePolicy::None,
                Some(other) => bail!("{p}_IMAGES must be hotlink or none, got {other:?}"),
            };
            let attribution = {
                let text = var(&format!("{p}_ATTRIBUTION_TEXT"));
                let url = var(&format!("{p}_ATTRIBUTION_URL"));
                (text.is_some() || url.is_some()).then_some(Attribution { text, url })
            };
            providers.push(ProviderSettings {
                code: d.code,
                enabled: requested && !blocked_by_policy,
                blocked_by_policy,
                status,
                live_search: flag(&format!("{p}_LIVE_SEARCH"), true)?,
                store_on_add: flag(&format!("{p}_STORE_ON_ADD"), true)?,
                cache_ttl: Duration::from_secs(num(&format!("{p}_CACHE_TTL_SECS"), 600)? as u64),
                images,
                attribution,
                base_url: var(&format!("{p}_BASE_URL"))
                    .unwrap_or_else(|| d.base.to_string())
                    .trim_end_matches('/')
                    .to_string(),
                user_agent,
                gate,
                client_id: if d.code == "mal" {
                    var("MAL_CLIENT_ID").map(Secret)
                } else {
                    None
                },
                token: if d.code == "annict" {
                    var("ANNICT_TOKEN").map(Secret)
                } else {
                    None
                },
                bulk_crawl: flag(&format!("{p}_BULK_CRAWL"), d.bulk)?,
                can_create_titles: flag(&format!("{p}_CAN_CREATE"), d.create)?,
            });
        }
        if let Some(mal) = providers.iter().find(|s| s.code == "mal")
            && mal.enabled
            && mal.client_id.is_none()
        {
            bail!("MAL_CLIENT_ID is required when mal is enabled in CATALOG_PROVIDERS");
        }
        if let Some(annict) = providers.iter().find(|s| s.code == "annict")
            && annict.enabled
            && annict.token.is_none()
        {
            bail!("ANNICT_TOKEN is required when annict is enabled in CATALOG_PROVIDERS");
        }

        let default_order = match list("CATALOG_PRIORITY") {
            Some(l) => {
                known("CATALOG_PRIORITY", &l)?;
                l
            }
            None => KNOWN.iter().map(|s| s.to_string()).collect(),
        };
        let mut groups = HashMap::new();
        for g in GROUPS {
            let key = format!("CATALOG_PRIORITY_{}", g.to_uppercase());
            if let Some(l) = list(&key) {
                known(&key, &l)?;
                groups.insert(g.to_string(), l);
            }
        }
        let link_priority = match list("CATALOG_LINK_PRIORITY") {
            Some(l) => {
                known("CATALOG_LINK_PRIORITY", &l)?;
                l
            }
            None => ["anilist", "mal", "shikimori", "anilibria", "annict"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        };
        let link_exclude = list("CATALOG_LINK_EXCLUDE").unwrap_or_default();
        known("CATALOG_LINK_EXCLUDE", &link_exclude)?;

        Ok(Self {
            providers,
            priorities: Priorities::new(default_order, groups),
            link_priority,
            link_exclude,
            hide_r_plus: flag("CATALOG_HIDE_R_PLUS", false)?,
            remote_fill: flag("CATALOG_REMOTE_FILL", false)?,
            default_search_source: var("SEARCH_DEFAULT_SOURCE").map(|v| v.trim().to_lowercase()),
            search_quota_per_min: num("SOURCE_SEARCH_PER_USER_PER_MIN", 6)?.max(1),
            dub_subscriptions: flag("DUB_SUBSCRIPTIONS_ENABLED", false)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(vars: &[(&str, &str)]) -> Result<ProvidersConfig> {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        ProvidersConfig::from_lookup(&|key| {
            vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
        })
    }

    #[test]
    fn by_default_only_shikimori_is_enabled() {
        let c = cfg(&[]).unwrap();
        assert_eq!(c.enabled_codes(), vec!["shikimori"]);
        assert_eq!(c.providers.len(), 5);
        assert!(c.settings("shikimori").unwrap().bulk_crawl);
        assert!(
            !c.settings("anilist").unwrap().bulk_crawl,
            "массовый обход AniList запрещён условиями"
        );
        assert!(!c.settings("anilibria").unwrap().can_create_titles);
    }

    #[test]
    fn any_subset_can_be_enabled_and_mal_needs_a_client_id() {
        let dev = ("CATALOG_ALLOW_UNCONFIRMED", "true");
        let c = cfg(&[("CATALOG_PROVIDERS", "anilist, ANILIBRIA"), dev]).unwrap();
        assert_eq!(c.enabled_codes(), vec!["anilist", "anilibria"]);
        assert_eq!(
            cfg(&[("CATALOG_PROVIDERS", "")]).unwrap().enabled_codes(),
            vec!["shikimori"]
        );
        assert!(
            cfg(&[("CATALOG_PROVIDERS", "none")])
                .unwrap()
                .enabled_codes()
                .is_empty(),
            "none — ни одного источника"
        );
        assert!(
            cfg(&[("CATALOG_PROVIDERS", "mal"), dev]).is_err(),
            "без MAL_CLIENT_ID включить MAL нельзя"
        );
        let c = cfg(&[
            ("CATALOG_PROVIDERS", "mal"),
            ("MAL_CLIENT_ID", "abc123"),
            dev,
        ])
        .unwrap();
        assert_eq!(
            c.settings("mal").unwrap().client_id,
            Some(Secret("abc123".into()))
        );
        assert!(cfg(&[("CATALOG_PROVIDERS", "myspace")]).is_err());
    }

    #[test]
    fn only_confirmed_or_owner_accepted_sources_work_unless_the_dev_flag_is_set() {
        let all = ("CATALOG_PROVIDERS", "shikimori,anilist,mal,anilibria");
        // продакшен: AniList (unknown), MAL (needs_permission) и AniLiberty (unknown) заблокированы политикой, даже если перечислены
        let c = cfg(&[all, ("MAL_CLIENT_ID", "x")]).unwrap();
        assert_eq!(c.enabled_codes(), vec!["shikimori"]);
        for code in ["anilist", "mal", "anilibria"] {
            let s = c.settings(code).unwrap();
            assert!(s.blocked_by_policy && !s.enabled, "{code}");
        }
        assert!(!c.settings("shikimori").unwrap().blocked_by_policy);
        assert_eq!(
            c.settings("shikimori").unwrap().status,
            PolicyStatus::OwnerAccepted
        );
        assert_eq!(
            c.searchable().iter().map(|s| s.code).collect::<Vec<_>>(),
            vec!["shikimori"],
            "пользователю доступен только допущенный источник"
        );
        // MAL заблокирован политикой, поэтому Client ID для него не требуется
        assert!(cfg(&[all]).is_ok());
        // решение владельца: подтверждённый статус включает источник без правки кода
        let c = cfg(&[all, ("ANILIST_STATUS", "confirmed")]).unwrap();
        assert_eq!(c.enabled_codes(), vec!["shikimori", "anilist"]);
        // owner_accepted и confirmed — разные статусы, оба дают доступ
        let c = cfg(&[all, ("ANILIBRIA_STATUS", "owner_accepted")]).unwrap();
        assert_eq!(
            c.settings("anilibria").unwrap().status,
            PolicyStatus::OwnerAccepted
        );
        assert!(c.settings("anilibria").unwrap().enabled);
        // явный запрет сильнее флага разработки? Нет: флаг включает всё, поэтому в продакшене он не задаётся
        let c = cfg(&[
            all,
            ("MAL_CLIENT_ID", "x"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
        ])
        .unwrap();
        assert_eq!(c.enabled_codes().len(), 4);
        // Shikimori можно закрыть: статус forbidden выключает и его
        let c = cfg(&[("SHIKIMORI_STATUS", "forbidden")]).unwrap();
        assert!(c.enabled_codes().is_empty() && c.default_search().is_none());
        assert!(cfg(&[("SHIKIMORI_STATUS", "maybe")]).is_err());
    }

    #[test]
    fn annict_is_confirmed_by_the_terms_but_needs_a_token_and_never_becomes_the_default_search() {
        let c = cfg(&[]).unwrap();
        let a = c.settings("annict").unwrap();
        assert_eq!(
            a.status,
            PolicyStatus::Confirmed,
            "условия API Annict разрешают сценарий"
        );
        assert!(
            !a.enabled,
            "пока не перечислен в CATALOG_PROVIDERS, он выключен"
        );
        assert_eq!(
            a.images,
            ImagePolicy::None,
            "изображения Annict по умолчанию не отдаются"
        );
        assert!(!a.can_create_titles && !a.bulk_crawl);
        // перечислен без токена: включить нельзя (как MAL без Client ID)
        assert!(cfg(&[("CATALOG_PROVIDERS", "shikimori,annict")]).is_err());
        // с токеном включается конфигом, без правки кода и без флага разработки
        let c = cfg(&[
            ("CATALOG_PROVIDERS", "shikimori,annict"),
            ("ANNICT_TOKEN", "secret-token"),
        ])
        .unwrap();
        assert_eq!(c.enabled_codes(), vec!["shikimori", "annict"]);
        assert!(
            !format!("{c:?}").contains("secret-token"),
            "токен в логи не попадает"
        );
        // поиск по умолчанию остаётся у Shikimori, Annict выбирается пользователем
        assert_eq!(c.default_search().unwrap().code, "shikimori");
        assert_eq!(
            c.searchable().iter().map(|s| s.code).collect::<Vec<_>>(),
            vec!["shikimori", "annict"]
        );
        // лимиты выше предела документации не принимаются (600 в минуту)
        assert!(
            cfg(&[
                ("CATALOG_PROVIDERS", "annict"),
                ("ANNICT_TOKEN", "t"),
                ("ANNICT_RPM_API", "601")
            ])
            .is_err()
        );
    }

    #[test]
    fn search_policy_comes_from_config() {
        let c = cfg(&[
            ("SHIKIMORI_CACHE_TTL_SECS", "0"),
            ("SHIKIMORI_IMAGES", "none"),
            ("SHIKIMORI_STORE_ON_ADD", "false"),
            ("SHIKIMORI_ATTRIBUTION_TEXT", "Data: Shikimori"),
            ("SHIKIMORI_ATTRIBUTION_URL", "https://shikimori.io"),
            ("SOURCE_SEARCH_PER_USER_PER_MIN", "3"),
            ("CATALOG_REMOTE_FILL", "true"),
        ])
        .unwrap();
        let s = c.settings("shikimori").unwrap();
        assert_eq!(s.cache_ttl, Duration::ZERO);
        assert_eq!(s.images, ImagePolicy::None);
        assert!(!s.store_on_add && s.live_search);
        assert_eq!(
            s.attribution.as_ref().unwrap().text.as_deref(),
            Some("Data: Shikimori")
        );
        assert_eq!(c.search_quota_per_min, 3);
        assert!(c.remote_fill);
        let d = cfg(&[]).unwrap();
        assert!(
            !d.remote_fill,
            "прежний запасной поиск по умолчанию выключен"
        );
        assert_eq!(d.search_quota_per_min, 6);
        assert_eq!(d.default_search().unwrap().code, "shikimori");
        // заданный источник по умолчанию, но недопущенный, не принимается
        let c = cfg(&[("SEARCH_DEFAULT_SOURCE", "anilist")]).unwrap();
        assert_eq!(c.default_search().unwrap().code, "shikimori");
    }

    #[test]
    fn secrets_are_never_printed() {
        let c = cfg(&[
            ("CATALOG_PROVIDERS", "mal"),
            ("MAL_CLIENT_ID", "super-secret-id"),
        ])
        .unwrap();
        assert!(!format!("{c:?}").contains("super-secret-id"));
    }

    #[test]
    fn limits_are_configurable_but_capped_by_known_source_limits() {
        let c = cfg(&[("ANILIST_RPM_API", "10"), ("ANILIST_RPS", "1")]).unwrap();
        assert_eq!(c.settings("anilist").unwrap().gate.rates.rpm_api, 10);
        assert!(cfg(&[("SHIKIMORI_RPS", "6")]).is_err());
        assert!(cfg(&[("SHIKIMORI_RPM_API", "91")]).is_err());
        assert!(cfg(&[("ANILIST_RPM_WORKER", "91")]).is_err());
        assert!(cfg(&[("ANILIST_RPS", "x")]).is_err());
        let d = cfg(&[]).unwrap();
        for s in &d.providers {
            assert!(
                s.gate.rates.rpm_worker <= s.gate.rates.rpm_api || s.code == "anilibria",
                "{}",
                s.code
            );
        }
        assert!(
            d.settings("anilist").unwrap().gate.rates.rpm_api <= 30,
            "AniList сейчас отдаёт 30 запросов в минуту"
        );
    }

    #[test]
    fn base_urls_user_agents_and_breaker_come_from_env() {
        let c = cfg(&[
            ("ANILIBRIA_BASE_URL", "https://aniliberty.top/api/v1/"),
            ("SHIKIMORI_APP_NAME", "my-app"),
            ("CATALOG_USER_AGENT", "custom/1"),
            ("PROVIDER_BREAKER_FAILURES", "3"),
            ("PROVIDER_RETRIES", "9"),
            ("PROVIDER_API_TIMEOUT_SECS", "4"),
        ])
        .unwrap();
        assert_eq!(
            c.settings("anilibria").unwrap().base_url,
            "https://aniliberty.top/api/v1"
        );
        assert!(
            c.settings("shikimori")
                .unwrap()
                .user_agent
                .starts_with("my-app/")
        );
        assert_eq!(c.settings("anilist").unwrap().user_agent, "custom/1");
        assert_eq!(c.settings("anilist").unwrap().gate.breaker.failures, 3);
        assert_eq!(
            c.settings("anilist").unwrap().gate.retries,
            5,
            "повторы ограничены сверху"
        );
        assert_eq!(
            c.settings("shikimori").unwrap().gate.api_timeout,
            Duration::from_secs(4)
        );
        // по умолчанию запрос, который ждёт человек, короче таймаута клиента бота (10 с)
        let d = cfg(&[]).unwrap();
        assert_eq!(
            d.settings("shikimori").unwrap().gate.api_timeout,
            Duration::from_secs(6)
        );
        assert!(
            cfg(&[("PROVIDER_API_TIMEOUT_SECS", "60")])
                .unwrap()
                .settings("shikimori")
                .unwrap()
                .gate
                .api_timeout
                < Duration::from_secs(10)
        );
    }

    #[test]
    fn priorities_are_configurable_per_field_group() {
        let c = cfg(&[
            ("CATALOG_PRIORITY", "anilist,shikimori"),
            ("CATALOG_PRIORITY_NAMES_RU", "anilibria,shikimori"),
        ])
        .unwrap();
        assert_eq!(c.priorities.order("poster"), ["anilist", "shikimori"]);
        assert_eq!(c.priorities.order("names_ru"), ["anilibria", "shikimori"]);
        assert!(
            c.priorities.rank("names_ru", "anilibria") < c.priorities.rank("names_ru", "shikimori")
        );
        assert_eq!(c.priorities.rank("poster", "mal"), usize::MAX);
        assert!(cfg(&[("CATALOG_PRIORITY_POSTER", "shikimori,nope")]).is_err());
    }

    #[test]
    fn link_preferences_and_exclusions() {
        let c = cfg(&[
            ("CATALOG_LINK_PRIORITY", "mal,anilist"),
            ("CATALOG_LINK_EXCLUDE", "shikimori"),
        ])
        .unwrap();
        assert_eq!(c.link_priority, ["mal", "anilist"]);
        assert_eq!(c.link_exclude, ["shikimori"]);
    }
}
