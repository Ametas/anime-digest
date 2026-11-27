//! Конфигурация слоя источников. Всё из окружения: включение источников, адреса, лимиты, учётные данные, приоритеты слияния.
//! Секреты (`MAL_CLIENT_ID`) только отсюда и не попадают в логи (`Debug` скрывает значение).

use std::{collections::HashMap, fmt, time::Duration};

use anyhow::{Result, bail};

use super::{
    gate::{BreakerConfig, GateConfig},
    limiter::Rates,
};

/// Известные источники (порядок — приоритет по умолчанию).
pub const KNOWN: [&str; 4] = ["shikimori", "anilist", "mal", "anilibria"];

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

#[derive(Debug, Clone)]
pub struct ProviderSettings {
    pub code: &'static str,
    pub enabled: bool,
    pub base_url: String,
    pub user_agent: String,
    pub gate: GateConfig,
    /// Учётные данные (MAL: `X-MAL-CLIENT-ID`).
    pub client_id: Option<Secret>,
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
}

impl ProvidersConfig {
    pub fn settings(&self, code: &str) -> Option<&ProviderSettings> {
        self.providers.iter().find(|s| s.code == code)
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
            },
        ];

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
            gate.timeout =
                Duration::from_secs(num(&format!("{p}_TIMEOUT_SECS"), d.timeout)?.max(1) as u64);
            providers.push(ProviderSettings {
                code: d.code,
                enabled: enabled.iter().any(|c| c == d.code),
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
            None => ["anilist", "mal", "shikimori", "anilibria"]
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
        assert_eq!(c.providers.len(), 4);
        assert!(c.settings("shikimori").unwrap().bulk_crawl);
        assert!(
            !c.settings("anilist").unwrap().bulk_crawl,
            "массовый обход AniList запрещён условиями"
        );
        assert!(!c.settings("anilibria").unwrap().can_create_titles);
    }

    #[test]
    fn any_subset_can_be_enabled_and_mal_needs_a_client_id() {
        let c = cfg(&[("CATALOG_PROVIDERS", "anilist, ANILIBRIA")]).unwrap();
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
            cfg(&[("CATALOG_PROVIDERS", "mal")]).is_err(),
            "без MAL_CLIENT_ID включить MAL нельзя"
        );
        let c = cfg(&[("CATALOG_PROVIDERS", "mal"), ("MAL_CLIENT_ID", "abc123")]).unwrap();
        assert_eq!(
            c.settings("mal").unwrap().client_id,
            Some(Secret("abc123".into()))
        );
        assert!(cfg(&[("CATALOG_PROVIDERS", "myspace")]).is_err());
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
