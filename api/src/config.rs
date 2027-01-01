//! Конфигурация из переменных окружения.

use anyhow::{Context, Result, bail, ensure};

use crate::{
    auth::{Principals, Scope},
    services::{identify::config::IdentifyConfig, llm::LlmConfig, providers::ProvidersConfig},
};

const SERVICE_TOKEN_PREFIX: &str = "SERVICE_TOKEN_";
const SERVICE_SCOPES_PREFIX: &str = "SERVICE_SCOPES_";
const ADMIN_TOKEN_PREFIX: &str = "ADMIN_TOKEN_";

/// Telegram разрешает подписки Stars только с периодом 30 дней (2592000 с).
pub const SUBSCRIPTION_PERIOD_SECS: i64 = 2_592_000;
/// Бот-хаб: единственный по умолчанию, кому разрешены платёжные эндпоинты.
pub const HUB_BOT_CODE: &str = "hub";
/// Бот модерации: единственный по умолчанию получает scope `moderation`.
pub const MODERATION_BOT_CODE: &str = "moderation";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillingMode {
    /// Автопродляемая подписка Stars (основная модель).
    Subscription,
    /// Разовая покупка на период тарифа (запасной вариант).
    OneTime,
}

#[derive(Debug, Clone)]
pub struct BillingConfig {
    pub mode: BillingMode,
    /// Срок годности счёта (payload): после него pre-checkout отклоняется.
    pub invoice_ttl_secs: i64,
}

#[derive(Debug, Clone)]
pub struct ReferralConfig {
    /// По умолчанию ВЫКЛЮЧЕНА. Значения ниже — заглушки до решения владельца.
    pub reward_enabled: bool,
    pub reward_plan: String,
    pub reward_days: i64,
}

#[derive(Debug, Clone)]
pub struct RateConfig {
    pub token_per_min: u32,
    /// Запросов в минуту на пользователя через ботов.
    pub user_per_min: u32,
    /// Запросов в минуту на пользователя через сайт: у сайта свой счётчик и свой, более высокий потолок (экран дневника шлёт несколько запросов
    /// на одно нажатие), он не делится с ботами.
    pub web_per_min: u32,
    /// Запросов в минуту с одного IP к публичным страницам тайтлов (без входа).
    pub public_per_min: u32,
    /// Префикс ключей Redis (в тестах свой на каждый тест).
    pub prefix: String,
}

/// Вход пользователя с сайта (виджет Telegram Login, `docs/web-design.md`, §6.4а).
#[derive(Debug, Clone)]
pub struct WebConfig {
    /// Токен бота хаба (`BOT_HUB_TOKEN`): им проверяется подпись виджета сайта. Нет токена — вход с сайта выключен.
    pub hub_bot_token: Option<String>,
    /// Токен бота модерации (`BOT_MODERATION_TOKEN`): им проверяются подпись виджета админки и членство в чате модерации. Нет токена или чата — вход в админку выключен.
    pub moderation_bot_token: Option<String>,
    /// Чат модерации (`MODERATION_CHAT_ID`): администратор — создатель или администратор этого чата.
    pub moderation_chat_id: Option<i64>,
    /// Адрес Bot API (`TELEGRAM_API_URL`); по умолчанию настоящий Telegram, в тестах — мок.
    pub telegram_api_url: String,
    /// Вход-заглушка для разработки (`WEB_DEV_LOGIN_TELEGRAM_ID`): Telegram id, под которым входит `POST /v1/auth/dev-login`.
    /// Работает только для запросов на loopback-адрес; пусто — выключен.
    pub dev_login_telegram_id: Option<i64>,
    /// Вход через сторонние сервисы (`OAUTH_*`): включены те, у которых заданы оба ключа. Нужен и `site_url`: на него сервис возвращает человека.
    pub oauth: crate::auth::oauth::OauthConfig,
    /// Публичный адрес сайта (`https://host`) для ссылок в постах канала: `SITE_PUBLIC_URL`, а без него — домен из `SITE_ADDRESS`.
    /// Нет домена — посты выходят без ссылок.
    pub site_url: Option<String>,
}

/// `SITE_ADDRESS` за внешним прокси — просто порт (`:80`), поэтому адрес можно задать отдельно. Только `https:` и настоящий домен.
pub(crate) fn site_url(public: Option<String>, address: Option<String>) -> Option<String> {
    let raw = public
        .filter(|v| !v.trim().is_empty())
        .or_else(|| address?.split([',', ' ']).next().map(str::to_owned))?;
    let raw = raw.trim();
    let url = if raw.contains("://") {
        reqwest::Url::parse(raw)
    } else {
        reqwest::Url::parse(&format!("https://{raw}"))
    }
    .ok()?;
    let host = url.domain().filter(|h| h.contains('.'))?;
    (url.scheme() == "https").then(|| match url.port() {
        Some(port) => format!("https://{host}:{port}"),
        None => format!("https://{host}"),
    })
}

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub redis_url: String,
    /// Источники метаданных каталога: включение, адреса, лимиты, приоритеты слияния.
    pub providers: ProvidersConfig,
    /// Старый адресный стрим тестовых событий (`/v1/events/test`).
    pub events_stream: String,
    /// Префикс стримов доменных событий: `<prefix>.hub`, `<prefix>.billing`.
    pub stream_prefix: String,
    pub principals: Principals,
    /// Секрет HMAC для подписи payload счетов. Только из env.
    pub payload_secret: Vec<u8>,
    pub billing: BillingConfig,
    pub referral: ReferralConfig,
    pub rate: RateConfig,
    pub web: WebConfig,
    pub digest_channel_id: Option<i64>,
    /// Канал манги (`MANGA_CHANNEL_ID`): свои рубрики, общая модерация. Пусто — канала нет, доступны только тесты.
    pub manga_channel_id: Option<i64>,
    /// Группа поддержки (`HUB_SUPPORT_CHAT_ID`): там бот хаба заводит каждому человеку топик. Пусто — поддержки через бота нет.
    pub support_chat_id: Option<i64>,
    /// Клиенты языковых моделей (арена админки; позже чат рекомендаций и теги каталога).
    pub llm: LlmConfig,
    /// Поиск тайтла по кадру: адрес и ключ поискового сервиса, квота пользователя.
    pub identify: IdentifyConfig,
    pub speech: crate::services::speech::SpeechClient,
    pub supported_languages: Vec<String>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::from_vars(std::env::vars())
    }

    /// Настройки сервиса без платежей (`publisher`): секрет счетов ему не нужен и не выдаётся.
    pub fn from_env_without_payments() -> Result<Self> {
        let mut vars: Vec<(String, String)> = std::env::vars()
            .filter(|(k, _)| k != "PAYMENT_PAYLOAD_SECRET")
            .collect();
        // ручек платежей в таком сервисе нет, значение нигде не используется; случайное, чтобы им нельзя было подписать счёт
        let mut unused = [0u8; 32];
        getrandom::fill(&mut unused).context("random")?;
        vars.push((
            "PAYMENT_PAYLOAD_SECRET".into(),
            unused.iter().map(|b| format!("{b:02x}")).collect(),
        ));
        Self::from_vars(vars)
    }

    pub fn from_vars(vars: impl IntoIterator<Item = (String, String)>) -> Result<Self> {
        let vars: Vec<(String, String)> = vars.into_iter().collect();
        let get = |key: &str| vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let required = |key: &str| {
            get(key)
                .filter(|v| !v.is_empty())
                .with_context(|| format!("env {key} is required"))
        };
        let parse = |key: &str, default: i64| -> Result<i64> {
            get(key)
                .filter(|v| !v.is_empty())
                .map(|v| v.parse::<i64>())
                .transpose()
                .with_context(|| format!("{key} must be a number"))
                .map(|v| v.unwrap_or(default))
        };
        let flag = |key: &str, default: bool| -> Result<bool> {
            match get(key).as_deref() {
                None | Some("") => Ok(default),
                Some("true" | "1") => Ok(true),
                Some("false" | "0") => Ok(false),
                Some(other) => bail!("{key} must be true or false, got {other:?}"),
            }
        };

        let mut principals = Principals::default();
        for (key, value) in &vars {
            if let Some(name) = key.strip_prefix(SERVICE_TOKEN_PREFIX) {
                if name.is_empty() || value.is_empty() {
                    continue;
                }
                let name = name.to_lowercase();
                let scopes = match get(&format!("{SERVICE_SCOPES_PREFIX}{}", name.to_uppercase())) {
                    Some(list) if !list.is_empty() => Scope::parse_list(&list)?,
                    // По умолчанию права на платежи и обращения в поддержку только у бота-хаба.
                    _ if name == HUB_BOT_CODE => vec![Scope::Bot, Scope::Payments, Scope::Support],
                    // Вердикты по сайтам выносит только бот модерации.
                    _ if name == MODERATION_BOT_CODE => vec![Scope::Bot, Scope::Moderation],
                    _ => vec![Scope::Bot],
                };
                principals.add(name, value.clone(), scopes);
            } else if let Some(name) = key.strip_prefix(ADMIN_TOKEN_PREFIX) {
                if name.is_empty() || value.is_empty() {
                    continue;
                }
                principals.add(
                    format!("admin:{}", name.to_lowercase()),
                    value.clone(),
                    vec![Scope::Admin],
                );
            }
        }
        if principals.is_empty() {
            bail!(
                "no {SERVICE_TOKEN_PREFIX}<NAME> variables set: bots would not be able to call the API"
            );
        }
        principals.ensure_distinct_tokens()?;

        let payload_secret = required("PAYMENT_PAYLOAD_SECRET")?;
        ensure!(
            payload_secret.len() >= 32,
            "PAYMENT_PAYLOAD_SECRET must be at least 32 characters"
        );

        let mode = match get("BILLING_MODE").as_deref() {
            None | Some("") | Some("subscription") => BillingMode::Subscription,
            Some("one_time") => BillingMode::OneTime,
            Some(other) => bail!("BILLING_MODE must be subscription or one_time, got {other:?}"),
        };

        Ok(Self {
            port: get("PORT")
                .map(|p| p.parse())
                .transpose()
                .context("PORT must be a number")?
                .unwrap_or(8080),
            database_url: required("DATABASE_URL")?,
            redis_url: required("REDIS_URL")?,
            providers: ProvidersConfig::from_lookup(&get)?,
            events_stream: get("EVENTS_STREAM").unwrap_or_else(|| "events".to_string()),
            stream_prefix: get("EVENTS_STREAM_PREFIX").unwrap_or_else(|| "events".to_string()),
            principals,
            payload_secret: payload_secret.into_bytes(),
            billing: BillingConfig {
                mode,
                invoice_ttl_secs: parse("INVOICE_TTL_SECONDS", 3600)?,
            },
            referral: ReferralConfig {
                reward_enabled: flag("REFERRAL_REWARD_ENABLED", false)?,
                reward_plan: get("REFERRAL_REWARD_PLAN")
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "pro".to_string()),
                reward_days: parse("REFERRAL_REWARD_DAYS", 7)?,
            },
            rate: RateConfig {
                token_per_min: parse("RATE_LIMIT_TOKEN_PER_MIN", 6000)? as u32,
                user_per_min: parse("RATE_LIMIT_USER_PER_MIN", 120)? as u32,
                web_per_min: parse("RATE_LIMIT_WEB_PER_MIN", 900)? as u32,
                public_per_min: parse("RATE_LIMIT_PUBLIC_PER_MIN", 300)? as u32,
                prefix: get("RATE_LIMIT_PREFIX").unwrap_or_default(),
            },
            digest_channel_id: get("DIGEST_CHANNEL_ID")
                .and_then(|v| v.parse().ok())
                .filter(|v| *v < 0),
            manga_channel_id: get("MANGA_CHANNEL_ID")
                .and_then(|v| v.parse().ok())
                .filter(|v| *v < 0),
            support_chat_id: get("HUB_SUPPORT_CHAT_ID")
                .filter(|v| !v.is_empty())
                .map(|v| v.parse::<i64>())
                .transpose()
                .context("HUB_SUPPORT_CHAT_ID must be a Telegram chat id")?
                .filter(|v| *v < 0),
            web: WebConfig {
                hub_bot_token: get("BOT_HUB_TOKEN").filter(|v| !v.is_empty()),
                moderation_bot_token: get("BOT_MODERATION_TOKEN").filter(|v| !v.is_empty()),
                moderation_chat_id: get("MODERATION_CHAT_ID")
                    .filter(|v| !v.is_empty())
                    .map(|v| v.parse::<i64>())
                    .transpose()
                    .context("MODERATION_CHAT_ID must be a Telegram chat id")?,
                telegram_api_url: get("TELEGRAM_API_URL")
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "https://api.telegram.org".to_string())
                    .trim_end_matches('/')
                    .to_string(),
                dev_login_telegram_id: get("WEB_DEV_LOGIN_TELEGRAM_ID")
                    .filter(|v| !v.is_empty())
                    .map(|v| v.parse::<i64>())
                    .transpose()
                    .context("WEB_DEV_LOGIN_TELEGRAM_ID must be a Telegram id")?,
                oauth: crate::auth::oauth::OauthConfig::from_lookup(&get),
                site_url: site_url(get("SITE_PUBLIC_URL"), get("SITE_ADDRESS")),
            },
            llm: LlmConfig::from_vars(&get)?,
            identify: IdentifyConfig::from_lookup(&get)?,
            speech: crate::services::speech::SpeechClient::new(get("ASR_BASE_URL"))?,
            supported_languages: get("SUPPORTED_LANGUAGES")
                .filter(|v| !v.is_empty())
                .map(|v| v.split(',').map(|s| s.trim().to_string()).collect())
                .unwrap_or_else(|| vec!["ru".to_string(), "en".to_string()]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        v.push(("DATABASE_URL".into(), "postgres://x".into()));
        v.push(("REDIS_URL".into(), "redis://x".into()));
        v.push(("PAYMENT_PAYLOAD_SECRET".into(), "s".repeat(40)));
        v
    }

    #[test]
    fn collects_service_tokens_by_prefix_with_default_scopes() {
        let cfg = Config::from_vars(vars(&[
            ("SERVICE_TOKEN_ANNOUNCER", "aaa"),
            ("SERVICE_TOKEN_HUB", "hhh"),
            ("SERVICE_TOKEN_MODERATION", "mmm"),
            ("BOT_ANNOUNCER_TOKEN", "must-be-ignored"),
        ]))
        .unwrap();
        assert_eq!(cfg.port, 8080);
        let announcer = cfg.principals.authenticate("aaa").unwrap();
        assert_eq!(announcer.name, "announcer");
        assert!(announcer.has(Scope::Bot) && !announcer.has(Scope::Payments));
        let hub = cfg.principals.authenticate("hhh").unwrap();
        assert!(hub.has(Scope::Bot) && hub.has(Scope::Payments));
        let moderation = cfg.principals.authenticate("mmm").unwrap();
        assert!(moderation.has(Scope::Moderation) && !moderation.has(Scope::Payments));
        assert!(!announcer.has(Scope::Moderation) && !hub.has(Scope::Moderation));
        assert!(hub.has(Scope::Support) && !announcer.has(Scope::Support));
        assert!(cfg.principals.authenticate("must-be-ignored").is_none());
    }

    #[test]
    fn admin_tokens_get_only_admin_scope_and_scopes_can_be_overridden() {
        let cfg = Config::from_vars(vars(&[
            ("SERVICE_TOKEN_SUBS", "bbb"),
            ("SERVICE_SCOPES_SUBS", "bot,payments"),
            ("ADMIN_TOKEN_OPS", "ooo"),
        ]))
        .unwrap();
        assert!(
            cfg.principals
                .authenticate("bbb")
                .unwrap()
                .has(Scope::Payments)
        );
        let admin = cfg.principals.authenticate("ooo").unwrap();
        assert_eq!(admin.name, "admin:ops");
        assert!(admin.has(Scope::Admin) && !admin.has(Scope::Bot));
    }

    #[test]
    fn rejects_bad_configuration() {
        // нет токенов
        assert!(Config::from_vars(vars(&[])).is_err());
        // короткий секрет
        let mut short = vars(&[("SERVICE_TOKEN_A", "t")]);
        short.retain(|(k, _)| k != "PAYMENT_PAYLOAD_SECRET");
        short.push(("PAYMENT_PAYLOAD_SECRET".into(), "short".into()));
        assert!(Config::from_vars(short).is_err());
        // одинаковые токены у разных сервисов
        assert!(
            Config::from_vars(vars(&[
                ("SERVICE_TOKEN_A", "same"),
                ("SERVICE_TOKEN_B", "same")
            ]))
            .is_err()
        );
        // неизвестный режим и scope
        assert!(
            Config::from_vars(vars(&[
                ("SERVICE_TOKEN_A", "t"),
                ("BILLING_MODE", "weekly")
            ]))
            .is_err()
        );
        assert!(
            Config::from_vars(vars(&[
                ("SERVICE_TOKEN_A", "t"),
                ("SERVICE_SCOPES_A", "root")
            ]))
            .is_err()
        );
    }

    #[test]
    fn web_login_is_off_without_the_hub_bot_token() {
        let cfg = Config::from_vars(vars(&[("SERVICE_TOKEN_A", "t")])).unwrap();
        assert!(cfg.web.hub_bot_token.is_none());
        assert!(cfg.web.dev_login_telegram_id.is_none());
        assert_eq!(cfg.web.telegram_api_url, "https://api.telegram.org");
        let cfg = Config::from_vars(vars(&[
            ("SERVICE_TOKEN_A", "t"),
            ("BOT_HUB_TOKEN", "123:abc"),
            ("TELEGRAM_API_URL", "http://127.0.0.1:9/"),
            ("WEB_DEV_LOGIN_TELEGRAM_ID", "42"),
        ]))
        .unwrap();
        assert_eq!(cfg.web.hub_bot_token.as_deref(), Some("123:abc"));
        assert_eq!(cfg.web.telegram_api_url, "http://127.0.0.1:9");
        assert_eq!(cfg.web.dev_login_telegram_id, Some(42));
        // мусор вместо id не принимаем молча
        assert!(
            Config::from_vars(vars(&[
                ("SERVICE_TOKEN_A", "t"),
                ("WEB_DEV_LOGIN_TELEGRAM_ID", "me")
            ]))
            .is_err()
        );
    }

    #[test]
    fn the_site_url_is_a_public_https_domain() {
        let url = |public: &str, address: &str| {
            super::site_url(Some(public.into()), Some(address.into()))
        };
        assert_eq!(
            url("", "site.example").as_deref(),
            Some("https://site.example")
        );
        assert_eq!(
            url("https://Site.example/", ":80").as_deref(),
            Some("https://site.example")
        );
        assert_eq!(
            url("", "a.example, b.example").as_deref(),
            Some("https://a.example")
        );
        for (public, address) in [
            ("", ":80"),
            ("", ""),
            ("http://site.example", ":80"),
            ("", "localhost"),
            ("", "127.0.0.1"),
        ] {
            assert_eq!(url(public, address), None, "{public} {address}");
        }
    }

    #[test]
    fn referral_reward_is_off_by_default() {
        let cfg = Config::from_vars(vars(&[("SERVICE_TOKEN_A", "t")])).unwrap();
        assert!(!cfg.referral.reward_enabled);
        assert_eq!(cfg.billing.mode, BillingMode::Subscription);
    }
}
