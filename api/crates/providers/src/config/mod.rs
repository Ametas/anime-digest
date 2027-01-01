//! Конфигурация слоя источников. Всё из окружения: включение источников, адреса, лимиты, учётные данные, приоритеты слияния.
//! Секреты (`MAL_CLIENT_ID`) только отсюда и не попадают в логи (`Debug` скрывает значение).

use anyhow::Result;
use env::{Env, known};
use std::collections::HashMap;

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
    /// Сколько запросов поиска, не найденных в кеше, один пользователь может послать источникам в минуту.
    pub search_quota_per_min: u32,
    /// Отдельный бюджет «справочных» запросов пользователя: запись тайтла при добавлении, состав франшизы, источник тайтла. Добавление
    /// десятка тайтлов подряд не должно упираться в лимит поиска.
    pub lookup_quota_per_min: u32,
    /// Подписка на выход русской озвучки (по умолчанию выключена). Нужен допущенный источник расписания озвучки (AniLiberty). Переключается в админке
    /// (`hub.feature_flags`, ключ `dub_subscriptions`); `DUB_SUBSCRIPTIONS_ENABLED` задаёт только стартовое значение.
    pub dub_subscriptions: Switch,
    /// Значение `DUB_SUBSCRIPTIONS_ENABLED` из `.env`: к нему возвращается функция, когда переключатель в админке снят.
    pub dub_default: bool,
    /// Персональные рекомендации (по умолчанию выключены: до выкатки их видит только владелец, включив в админке). Ключ функции `recommendations`.
    pub recommendations: Switch,
    /// Значение `RECOMMENDATIONS_ENABLED` из `.env`.
    pub recommendations_default: bool,
    /// Поиск тайтла по кадру «Что за аниме» (по умолчанию выключен: условия поискового сервиса требуют разрешения на коммерческое использование, `docs/sources-policy.md`).
    /// Ключ функции `identify`.
    pub identify: Switch,
    /// Значение `IDENTIFY_ENABLED` из `.env`.
    pub identify_default: bool,
    /// Серверное распознавание включается только через админку.
    pub speech_server: Switch,
    /// Распознавание в браузере (модель качает сам человек) включается только через админку.
    pub speech_device: Switch,
    /// Команды дневника для администраторов чата модерации: закрытая проверка.
    pub diary_commands_preview: Switch,
    /// Команды дневника для всех.
    pub diary_commands: Switch,
    /// Микрофон в окне команд для всех, кому они доступны.
    pub diary_commands_voice: Switch,
    /// Манга в каталоге и дневнике (по умолчанию выключена, пока экраны не готовы; `docs/manga/README.md`). Ключ функции `manga`.
    pub manga: Switch,
    /// Значение `MANGA_ENABLED` из `.env`.
    pub manga_default: bool,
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
            .filter(|s| s.enabled.get() && s.live_search)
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
            .filter(|s| s.enabled.get())
            .map(|s| s.code)
            .collect()
    }

    /// Конфигурация с одним включённым Shikimori и значениями по умолчанию (тесты, оффлайн-стенд).
    pub fn defaults() -> Self {
        Self::from_lookup(&|_| None).expect("defaults are valid")
    }

    pub fn from_lookup(get: &dyn Fn(&str) -> Option<String>) -> Result<Self> {
        let env = Env::new(get);
        // Пусто — по умолчанию один Shikimori; `none` — осознанно ни одного источника (каталог живёт на сохранённых данных).
        let enabled: Vec<String> = env
            .list("CATALOG_PROVIDERS")
            .map(|l| l.into_iter().filter(|c| c != "none").collect())
            .unwrap_or_else(|| vec!["shikimori".to_string()]);
        known("CATALOG_PROVIDERS", &enabled)?;
        let common = provider::Common::read(&env)?;
        let providers = defs::defs()
            .iter()
            .map(|d| provider::settings(&env, &common, &enabled, d))
            .collect::<Result<Vec<_>>>()?;
        provider::check_secrets(&providers)?;

        let default_order = env.providers("CATALOG_PRIORITY", || {
            KNOWN.iter().map(|s| s.to_string()).collect()
        })?;
        let mut groups = HashMap::new();
        for g in GROUPS {
            let key = format!("CATALOG_PRIORITY_{}", g.to_uppercase());
            if env.list(&key).is_some() {
                groups.insert(g.to_string(), env.providers(&key, Vec::new)?);
            }
        }
        let link_priority = env.providers("CATALOG_LINK_PRIORITY", || {
            ["anilist", "mal", "shikimori", "anilibria", "annict"]
                .iter()
                .map(|s| s.to_string())
                .collect()
        })?;
        let link_exclude = env.providers("CATALOG_LINK_EXCLUDE", Vec::new)?;

        let dub_default = env.flag("DUB_SUBSCRIPTIONS_ENABLED", false)?;
        let recommendations_default = env.flag("RECOMMENDATIONS_ENABLED", false)?;
        let identify_default = env.flag("IDENTIFY_ENABLED", false)?;
        let manga_default = env.flag("MANGA_ENABLED", false)?;
        Ok(Self {
            providers,
            priorities: Priorities::new(default_order, groups),
            link_priority,
            link_exclude,
            hide_r_plus: env.flag("CATALOG_HIDE_R_PLUS", false)?,
            remote_fill: env.flag("CATALOG_REMOTE_FILL", false)?,
            default_search_source: env
                .var("SEARCH_DEFAULT_SOURCE")
                .map(|v| v.trim().to_lowercase()),
            search_quota_per_min: env.num("SOURCE_SEARCH_PER_USER_PER_MIN", 20)?.max(1),
            lookup_quota_per_min: env.num("SOURCE_LOOKUP_PER_USER_PER_MIN", 40)?.max(1),
            dub_subscriptions: Switch::new(dub_default),
            dub_default,
            recommendations: Switch::new(recommendations_default),
            recommendations_default,
            identify: Switch::new(identify_default),
            identify_default,
            speech_server: Switch::new(false),
            speech_device: Switch::new(false),
            diary_commands_preview: Switch::new(false),
            diary_commands: Switch::new(false),
            diary_commands_voice: Switch::new(false),
            manga: Switch::new(manga_default),
            manga_default,
        })
    }
}

mod defs;
mod env;
mod provider;
mod types;
#[allow(unused_imports)]
pub use types::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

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
        assert_eq!(c.providers.len(), 8);
        assert!(c.settings("shikimori").unwrap().bulk_crawl);
        assert!(
            !c.settings("anilist").unwrap().bulk_crawl,
            "массовый обход AniList запрещён условиями"
        );
        assert!(c.settings("anilibria").unwrap().can_create_titles);
        // Kitsu: допуск по решению владельца; тайтлы создаёт (как Shikimori: у записи есть название и статус), массовый обход не ведёт;
        // включается перечислением в CATALOG_PROVIDERS
        let k = c.settings("kitsu").unwrap();
        assert_eq!(k.status, PolicyStatus::OwnerAccepted);
        assert!(!k.enabled.get() && k.can_create_titles && !k.bulk_crawl);
        let on = cfg(&[("CATALOG_PROVIDERS", "shikimori,kitsu")]).unwrap();
        assert_eq!(on.enabled_codes(), vec!["shikimori", "kitsu"]);
        // YummyAnime: то же — допуск владельца, каталог не создаёт
        let y = c.settings("yummyanime").unwrap();
        assert_eq!(y.status, PolicyStatus::OwnerAccepted);
        assert!(!y.enabled.get() && !y.can_create_titles && !y.bulk_crawl);
    }

    #[test]
    fn mangaupdates_needs_a_contact_and_puts_it_into_the_user_agent() {
        let on = ("CATALOG_PROVIDERS", "shikimori,mangaupdates");
        assert!(cfg(&[on]).is_err(), "без контакта источник не включается");
        let off = cfg(&[]).unwrap();
        let mu = off.settings("mangaupdates").unwrap();
        assert_eq!(mu.unavailable, Some(ProviderUnavailable::Credentials));
        for contact in ["https://hub.example/privacy", "team@hub.example"] {
            let c = cfg(&[on, ("MANGAUPDATES_CONTACT", contact)]).unwrap();
            let mu = c.settings("mangaupdates").unwrap();
            assert!(mu.enabled.get() && mu.unavailable.is_none());
            assert!(mu.user_agent.starts_with("AnimeHub/"));
            assert!(mu.user_agent.ends_with(&format!("(+{contact})")));
        }
        for bad in [
            "me",
            "http://x.example",
            "a@b.c\r\nX: 1",
            "https://x.example/a b",
        ] {
            assert!(cfg(&[("MANGAUPDATES_CONTACT", bad)]).is_err(), "{bad:?}");
        }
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
            assert!(s.blocked_by_policy && !s.enabled.get(), "{code}");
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
        assert!(c.settings("anilibria").unwrap().enabled.get());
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
            !a.enabled.get(),
            "пока не перечислен в CATALOG_PROVIDERS, он выключен"
        );
        assert_eq!(
            a.images,
            ImagePolicy::None,
            "изображения Annict по умолчанию не отдаются"
        );
        assert!(a.can_create_titles && !a.bulk_crawl);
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
            ("SOURCE_LOOKUP_PER_USER_PER_MIN", "7"),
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
        assert_eq!(c.lookup_quota_per_min, 7);
        assert!(c.remote_fill);
        let d = cfg(&[]).unwrap();
        assert!(
            !d.remote_fill,
            "прежний запасной поиск по умолчанию выключен"
        );
        assert_eq!(d.search_quota_per_min, 20);
        assert_eq!(d.lookup_quota_per_min, 40);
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
            Duration::from_secs(8)
        );
        // три короткие попытки по 2,5 с; настраиваются, но не выходят за разумные пределы
        let g = &d.settings("shikimori").unwrap().gate;
        assert_eq!(
            (g.api_attempts, g.api_attempt_timeout),
            (3, Duration::from_millis(2500))
        );
        let tuned = cfg(&[
            ("PROVIDER_API_ATTEMPTS", "99"),
            ("PROVIDER_API_ATTEMPT_TIMEOUT_MS", "1"),
        ])
        .unwrap();
        let g = &tuned.settings("shikimori").unwrap().gate;
        assert_eq!(
            (g.api_attempts, g.api_attempt_timeout),
            (5, Duration::from_millis(300))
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
