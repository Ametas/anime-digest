//! Настройки одного источника из таблицы [`super::defs`] и окружения: лимиты (с потолком), допуск политики, изображения, атрибуция, секреты.

use std::time::Duration;

use anyhow::{Result, bail};

use super::{
    Attribution, ImagePolicy, PolicyStatus, ProviderSettings, ProviderUnavailable, Secret, Switch,
    defs::Def, env::Env,
};
use crate::{
    gate::{BreakerConfig, GateConfig},
    limiter::Rates,
};

/// Общее для всех источников: автоматический выключатель, повторы, ожидание запроса человека, User-Agent, допуск без политики (для тестов).
pub(super) struct Common {
    breaker: BreakerConfig,
    retries: u32,
    api_timeout: Duration,
    api_attempts: u32,
    api_attempt_timeout: Duration,
    user_agent: String,
    allow_unconfirmed: bool,
}

impl Common {
    pub fn read(env: &Env) -> Result<Self> {
        Ok(Self {
            breaker: BreakerConfig {
                failures: env.num("PROVIDER_BREAKER_FAILURES", 5)?.max(1),
                window: Duration::from_secs(
                    env.num("PROVIDER_BREAKER_WINDOW_SECS", 60)?.max(1) as u64
                ),
                open_for: Duration::from_secs(
                    env.num("PROVIDER_BREAKER_OPEN_SECS", 60)?.max(1) as u64
                ),
            },
            retries: env.num("PROVIDER_RETRIES", 2)?.min(5),
            // Запрос, который ждёт человек, не дольше 8 секунд вместе с повторами (клиент бота ждёт 10): иначе пользователь видит общую ошибку
            // вместо «источник недоступен». Короткие попытки: зависший источник быстро сменяется повтором.
            api_timeout: Duration::from_secs(
                env.num("PROVIDER_API_TIMEOUT_SECS", 8)?.clamp(1, 9) as u64
            ),
            api_attempts: env.num("PROVIDER_API_ATTEMPTS", 3)?.clamp(1, 5),
            api_attempt_timeout: Duration::from_millis(
                env.num("PROVIDER_API_ATTEMPT_TIMEOUT_MS", 2500)?
                    .clamp(300, 9000) as u64,
            ),
            user_agent: env
                .var("CATALOG_USER_AGENT")
                .unwrap_or_else(|| format!("anime-hub-catalog/{}", env!("CARGO_PKG_VERSION"))),
            // Только для разработки и тестов: источники без допуска политики. В продакшене не задаётся.
            allow_unconfirmed: env.flag("CATALOG_ALLOW_UNCONFIRMED", false)?,
        })
    }
}

/// Лимиты источника: переопределяются окружением, но не выше известного предела (опечатка в конфиге не должна позволить его превысить).
fn rates(env: &Env, d: &Def) -> Result<Rates> {
    let p = d.prefix;
    let rates = Rates {
        per_sec: env.num(&format!("{p}_RPS"), d.rps)?.max(1),
        rpm_worker: env.num(&format!("{p}_RPM_WORKER"), d.rpm_worker)?.max(1),
        rpm_api: env.num(&format!("{p}_RPM_API"), d.rpm_api)?.max(1),
    };
    if rates.per_sec > d.ceil_rps || rates.rpm_api > d.ceil_rpm || rates.rpm_worker > d.ceil_rpm {
        bail!(
            "{p}_RPS/{p}_RPM_*: limits above {} rps / {} rpm are not allowed for {}",
            d.ceil_rps,
            d.ceil_rpm,
            d.code
        );
    }
    Ok(rates)
}

fn policy_status(env: &Env, d: &Def) -> Result<PolicyStatus> {
    let p = d.prefix;
    match env.var(&format!("{p}_STATUS")) {
        None => Ok(d.status),
        Some(v) => PolicyStatus::parse(&v).ok_or_else(|| {
            anyhow::anyhow!(
                "{p}_STATUS must be one of confirmed, owner_accepted, needs_permission, forbidden, unknown, got {v:?}"
            )
        }),
    }
}

fn image_policy(env: &Env, d: &Def) -> Result<ImagePolicy> {
    let p = d.prefix;
    match env.var(&format!("{p}_IMAGES")).as_deref().map(str::trim) {
        None => Ok(d.images),
        Some("hotlink") => Ok(ImagePolicy::Hotlink),
        Some("none") => Ok(ImagePolicy::None),
        Some(other) => bail!("{p}_IMAGES must be hotlink or none, got {other:?}"),
    }
}

/// Сетевые настройки источника: выключатель, повторы, ожидания.
fn gate(env: &Env, common: &Common, d: &Def) -> Result<GateConfig> {
    let mut gate = GateConfig::new(rates(env, d)?);
    gate.breaker = common.breaker;
    gate.retries = common.retries;
    gate.api_timeout = common.api_timeout;
    gate.api_attempts = common.api_attempts;
    gate.api_attempt_timeout = common.api_attempt_timeout;
    gate.timeout = Duration::from_secs(
        env.num(&format!("{}_TIMEOUT_SECS", d.prefix), d.timeout)?
            .max(1) as u64,
    );
    Ok(gate)
}

/// Собирает настройки источника `d`; `enabled` — коды из `CATALOG_PROVIDERS`.
pub(super) fn settings(
    env: &Env,
    common: &Common,
    enabled: &[String],
    d: &Def,
) -> Result<ProviderSettings> {
    let p = d.prefix;
    let status = policy_status(env, d)?;
    let requested = enabled.iter().any(|c| c == d.code);
    let blocked_by_policy = requested && !status.grants_access() && !common.allow_unconfirmed;
    let attribution = {
        let text = env.var(&format!("{p}_ATTRIBUTION_TEXT"));
        let url = env.var(&format!("{p}_ATTRIBUTION_URL"));
        (text.is_some() || url.is_some()).then_some(Attribution { text, url })
    };
    let client_id = (d.code == "mal")
        .then(|| env.var("MAL_CLIENT_ID").map(Secret))
        .flatten();
    let token = (d.code == "annict")
        .then(|| env.var("ANNICT_TOKEN").map(Secret))
        .flatten();
    let contact = (d.code == "mangaupdates")
        .then(|| env.var("MANGAUPDATES_CONTACT"))
        .flatten()
        .map(|c| c.trim().to_string());
    if contact.as_deref().is_some_and(|c| !valid_contact(c)) {
        bail!("MANGAUPDATES_CONTACT must be an https:// address or an e-mail");
    }
    let denied = !status.grants_access() && !common.allow_unconfirmed;
    let unavailable = if denied {
        Some(ProviderUnavailable::Policy)
    } else if (d.code == "mal" && client_id.is_none())
        || (d.code == "annict" && token.is_none())
        || (d.code == "mangaupdates" && contact.is_none())
    {
        Some(ProviderUnavailable::Credentials)
    } else {
        None
    };
    let default_enabled = requested && !blocked_by_policy;
    Ok(ProviderSettings {
        code: d.code,
        enabled: Switch::new(default_enabled),
        default_enabled,
        unavailable,
        blocked_by_policy,
        status,
        live_search: env.flag(&format!("{p}_LIVE_SEARCH"), true)?,
        store_on_add: env.flag(&format!("{p}_STORE_ON_ADD"), true)?,
        cache_ttl: Duration::from_secs(env.num(&format!("{p}_CACHE_TTL_SECS"), 600)? as u64),
        images: image_policy(env, d)?,
        attribution,
        base_url: env
            .var(&format!("{p}_BASE_URL"))
            .unwrap_or_else(|| d.base.to_string())
            .trim_end_matches('/')
            .to_string(),
        user_agent: if d.code == "shikimori" {
            // Требование Shikimori: название OAuth-приложения в User-Agent.
            format!(
                "{}/{}",
                env.var("SHIKIMORI_APP_NAME")
                    .unwrap_or_else(|| "anime-hub-diary".into()),
                env!("CARGO_PKG_VERSION")
            )
        } else if let Some(contact) = &contact {
            // Требование MangaUpdates: название приложения и как с нами связаться.
            format!("AnimeHub/{} (+{contact})", env!("CARGO_PKG_VERSION"))
        } else {
            common.user_agent.clone()
        },
        gate: gate(env, common, d)?,
        client_id,
        token,
        bulk_crawl: env.flag(&format!("{p}_BULK_CRAWL"), d.bulk)?,
        can_create_titles: env.flag(&format!("{p}_CAN_CREATE"), d.create)?,
    })
}

/// Контакт уходит в заголовок запроса: адрес страницы или почта, без пробелов и управляющих знаков.
fn valid_contact(c: &str) -> bool {
    let clean = c.len() <= 200
        && c.bytes()
            .all(|b| b.is_ascii_graphic() && b != b'(' && b != b')');
    clean
        && (c.starts_with("https://")
            || c.split_once('@')
                .is_some_and(|(a, b)| !a.is_empty() && b.contains('.')))
}

/// Включённому источнику нужны его секреты: без них он не запустится.
pub(super) fn check_secrets(providers: &[ProviderSettings]) -> Result<()> {
    if let Some(mal) = providers.iter().find(|s| s.code == "mal")
        && mal.enabled.get()
        && mal.client_id.is_none()
    {
        bail!("MAL_CLIENT_ID is required when mal is enabled in CATALOG_PROVIDERS");
    }
    if let Some(mu) = providers.iter().find(|s| s.code == "mangaupdates")
        && mu.enabled.get()
        && mu.unavailable == Some(ProviderUnavailable::Credentials)
    {
        bail!("MANGAUPDATES_CONTACT is required when mangaupdates is enabled in CATALOG_PROVIDERS");
    }
    if let Some(annict) = providers.iter().find(|s| s.code == "annict")
        && annict.enabled.get()
        && annict.token.is_none()
    {
        bail!("ANNICT_TOKEN is required when annict is enabled in CATALOG_PROVIDERS");
    }
    Ok(())
}
