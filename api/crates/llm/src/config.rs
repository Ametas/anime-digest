//! Настройки клиентов моделей: ключи, адреса (в тестах — заглушки), набор моделей арены и цены. Начальные значения из окружения, переопределения из админки;
//! нет ключа — модели этого поставщика недоступны, а сравнение без двух моделей не запускается.

use std::collections::HashMap;

use anyhow::{Result, bail};

/// Поставщик модели.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Anthropic,
    Gemini,
    /// Любой OpenAI-совместимый сервис (`/chat/completions`): сейчас DeepSeek через магазин ключей, адрес и ключ — из `.env`.
    Deepseek,
}

impl Provider {
    pub fn code(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::Gemini => "gemini",
            Provider::Deepseek => "deepseek",
        }
    }
}

/// Цена за миллион токенов, доллары. `None` — цена неизвестна, стоимость не считается (в панели прочерк).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
}

/// Потолок порции: больше карточек в одном запросе модель путает.
pub const MAX_GROUP: usize = 50;
/// Потолок ответа DeepSeek за запрос (по документации поставщика 65 536 токенов).
const MAX_GROUP_TOKENS: u32 = 64_000;

/// Допустимые уровни усилия Claude: чем ниже, тем быстрее и дешевле ответ (меньше размышлений).
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

impl Provider {
    /// Есть ли у поставщика настройка усилия.
    pub fn supports_effort(self) -> bool {
        self == Provider::Anthropic
    }
}

/// Модель арены.
#[derive(Debug, Clone)]
pub struct ModelSpec {
    /// Идентификатор в нашей БД и ответах (`claude-sonnet-5-5`, `gemini:<модель>`).
    pub id: String,
    pub provider: Provider,
    /// Идентификатор модели у поставщика.
    pub model: String,
    pub price: Option<Price>,
}

/// Совместимый сервис. Формат HTTP не определяет возможности Claude Batch и effort.
#[derive(Clone)]
pub struct Gateway {
    pub endpoint: String,
    pub key: String,
    pub protocol: Protocol,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    OpenAi,
    Messages,
    MessagesBearer,
}

// Секреты не должны попадать в Debug конфигурации приложения.
impl std::fmt::Debug for LlmConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlmConfig")
            .field("models", &self.models)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct LlmConfig {
    pub master_key: Option<String>,
    pub gateways: HashMap<String, Gateway>,
    pub anthropic_key: Option<String>,
    pub anthropic_url: String,
    pub gemini_key: Option<String>,
    pub gemini_url: String,
    pub deepseek_key: Option<String>,
    /// Режим размышлений DeepSeek: `Some(false)` — выключены (быстрее и дешевле: размышления оплачиваются как выход и занимают большую часть времени ответа),
    /// `Some(true)` — включены, `None` — не передаём, действует умолчание поставщика (включены).
    pub deepseek_thinking: Option<bool>,
    /// Сколько запросов DeepSeek идёт одновременно при разметке: у ключа магазина предел четыре, и упираться в него нельзя (лишние получают 429).
    pub deepseek_concurrency: usize,
    /// Базовая пауза перед повтором запроса DeepSeek при 429/5xx, миллисекунды (растёт вдвое с каждой попыткой; `Retry-After` сервера важнее).
    pub deepseek_retry_ms: u64,
    /// Глубина размышлений DeepSeek (`low`, `high`, `max`); `None` — умолчание поставщика.
    pub deepseek_reasoning_effort: Option<String>,
    /// Адрес до `/chat/completions` включительно без последнего слова (например `https://aethel-store.com/v1`).
    pub deepseek_url: String,
    /// Модели арены, для которых есть ключ.
    pub models: Vec<ModelSpec>,
    /// Потолок ответа модели за ход, токены (с размышлениями).
    pub max_output_tokens: u32,
    /// Сколько ходов арены (по два запроса) можно сделать за сутки: защита счёта от случайной петли.
    pub arena_daily_turns: i64,
    /// Сколько тайтлов можно разметить моделью за сутки (защита счёта: пилотные прогоны тегов).
    pub tags_daily_titles: i64,
    /// Сколько тайтлов за раз можно отправить на боевую разметку пакетом (защита счёта от случайного «весь каталог» дважды).
    pub tags_batch_max_titles: i64,
    /// Сколько тайтлов отправлять в одном запросе при разметке поставщиком без пакетов (порция): словарь уходит один раз на порцию, запросов в разы меньше.
    pub tags_live_group: usize,
    /// Потолок ответа на порцию, токены (с размышлениями): должен вместить размышления модели и по строке тегов на каждый тайтл.
    pub tags_group_max_tokens: u32,
    /// Таймаут одного запроса к модели, секунды: ответ порции с размышлениями долгий.
    pub llm_timeout_secs: u64,
    /// Как часто опрашивать поставщика о готовности пакета, секунд.
    pub tags_batch_poll_secs: u64,
}

/// Хвост ключа для интерфейса: узнать свой ключ можно, восстановить — нет.
pub fn key_tail(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() < 16 {
        return String::new();
    }
    chars[chars.len() - 4..].iter().collect()
}

/// Цены известных моделей Anthropic (прайс на 11.12.2026, до 100 тыс. токенов запроса; запись в кэш — 1,25× входа). Новые модели добавляем здесь.
pub fn anthropic_price(model: &str) -> Option<Price> {
    let (input, output, cache_read) = match model {
        "claude-sonnet-5-5" => (2.0, 10.0, 0.10),
        "claude-haiku-5-5" => (0.10, 0.50, 0.01),
        "claude-opus-5-5" => (4.0, 20.0, 0.20),
        "claude-fable-5-2" => (8.0, 40.0, 0.20),
        _ => return None,
    };
    Some(Price {
        input,
        output,
        cache_read,
        cache_write: input * 1.25,
    })
}

/// Цена из пары переменных «за миллион токенов, доллары»: нужны обе, иначе цены нет (в панели прочерк). Кэш считаем по цене входа.
fn price_from_vars(
    text: &dyn Fn(&str) -> Option<String>,
    key_in: &str,
    key_out: &str,
) -> Result<Option<Price>> {
    let (Some(i), Some(o)) = (text(key_in), text(key_out)) else {
        return Ok(None);
    };
    let parse = |k: &str, v: &str| -> Result<f64> {
        v.parse::<f64>()
            .ok()
            .filter(|n| *n >= 0.0)
            .ok_or_else(|| anyhow::anyhow!("{k} must be a number (USD per 1M tokens)"))
    };
    let input = parse(key_in, &i)?;
    Ok(Some(Price {
        input,
        output: parse(key_out, &o)?,
        cache_read: input,
        cache_write: input,
    }))
}

impl LlmConfig {
    pub fn from_vars(get: &dyn Fn(&str) -> Option<String>) -> Result<Self> {
        let text = |key: &str| {
            get(key)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let url = |key: &str, default: &str| {
            text(key)
                .unwrap_or_else(|| default.to_string())
                .trim_end_matches('/')
                .to_string()
        };
        let num = |key: &str, default: i64| -> Result<i64> {
            match text(key) {
                None => Ok(default),
                Some(v) => v
                    .parse::<i64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| anyhow::anyhow!("{key} must be a positive integer")),
            }
        };
        let anthropic_key = text("ANTHROPIC_API_KEY");
        let gemini_key = text("GEMINI_API_KEY");
        let mut models = Vec::new();
        if anthropic_key.is_some() {
            let list = text("ARENA_ANTHROPIC_MODELS")
                .unwrap_or_else(|| "claude-sonnet-5-5,claude-haiku-5-5".to_string());
            for model in list.split(',').map(str::trim).filter(|m| !m.is_empty()) {
                if models.iter().any(|m: &ModelSpec| m.id == model) {
                    bail!("ARENA_ANTHROPIC_MODELS: {model} listed twice");
                }
                models.push(ModelSpec {
                    id: model.to_string(),
                    provider: Provider::Anthropic,
                    model: model.to_string(),
                    price: anthropic_price(model),
                });
            }
        }
        if let (Some(_), Some(model)) = (&gemini_key, text("GEMINI_MODEL")) {
            let price = price_from_vars(&text, "GEMINI_PRICE_IN", "GEMINI_PRICE_OUT")?;
            models.push(ModelSpec {
                id: format!("gemini:{model}"),
                provider: Provider::Gemini,
                model,
                price,
            });
        }
        let deepseek_key = text("DEEPSEEK_API_KEY");
        let deepseek_thinking = match text("DEEPSEEK_THINKING").as_deref() {
            None => None,
            Some("enabled") => Some(true),
            Some("disabled") => Some(false),
            Some(_) => bail!("DEEPSEEK_THINKING must be enabled or disabled"),
        };
        let deepseek_concurrency = usize::try_from(num("DEEPSEEK_CONCURRENCY", 3)?)?;
        let deepseek_retry_ms = u64::try_from(num("DEEPSEEK_RETRY_MS", 2000)?)?;
        let deepseek_reasoning_effort = text("DEEPSEEK_REASONING_EFFORT");
        if deepseek_reasoning_effort
            .as_deref()
            .is_some_and(|e| !["low", "high", "max"].contains(&e))
        {
            bail!("DEEPSEEK_REASONING_EFFORT must be low, high or max");
        }
        if let (Some(_), Some(model)) = (&deepseek_key, text("DEEPSEEK_MODEL")) {
            models.push(ModelSpec {
                id: format!("deepseek:{model}"),
                provider: Provider::Deepseek,
                model,
                price: price_from_vars(&text, "DEEPSEEK_PRICE_IN", "DEEPSEEK_PRICE_OUT")?,
            });
        }
        Ok(LlmConfig {
            master_key: text("LLM_MASTER_KEY"),
            gateways: HashMap::new(),
            anthropic_key,
            anthropic_url: url("ANTHROPIC_BASE_URL", "https://api.anthropic.com"),
            gemini_key,
            gemini_url: url(
                "GEMINI_BASE_URL",
                "https://generativelanguage.googleapis.com",
            ),
            deepseek_key,
            deepseek_thinking,
            deepseek_concurrency,
            deepseek_retry_ms,
            deepseek_reasoning_effort,
            deepseek_url: url("DEEPSEEK_BASE_URL", "https://api.deepseek.com"),
            models,
            max_output_tokens: u32::try_from(num("ARENA_MAX_OUTPUT_TOKENS", 8000)?)?,
            arena_daily_turns: num("ARENA_DAILY_TURNS", 60)?,
            tags_daily_titles: num("TAGS_DAILY_TITLES", 600)?,
            tags_batch_max_titles: num("TAGS_BATCH_MAX_TITLES", 20_000)?,
            tags_live_group: usize::try_from(num("TAGS_LIVE_GROUP", 10)?)?.clamp(1, MAX_GROUP),
            tags_group_max_tokens: u32::try_from(num("TAGS_GROUP_MAX_TOKENS", 32_000)?)?
                .min(MAX_GROUP_TOKENS),
            llm_timeout_secs: u64::try_from(num("LLM_TIMEOUT_SECS", 600)?)?,
            tags_batch_poll_secs: u64::try_from(num("TAGS_BATCH_POLL_SECS", 60)?)?,
        })
    }

    pub fn model(&self, id: &str) -> Option<&ModelSpec> {
        self.models.iter().find(|m| m.id == id)
    }

    /// Подключение модели и последние четыре знака его ключа: по ним считаются расходы. У короткого ключа хвост не показываем.
    pub fn account(&self, model: &ModelSpec) -> (String, String) {
        let connection = match model.provider {
            Provider::Anthropic => model.provider.code(),
            _ => model
                .id
                .split_once(':')
                .map_or(model.id.as_str(), |(c, _)| c),
        };
        let key = self
            .gateways
            .get(&model.id)
            .map(|g| g.key.as_str())
            .or(self.key(model.provider))
            .unwrap_or_default();
        (connection.to_owned(), key_tail(key))
    }

    /// Сколько запросов к поставщику можно вести одновременно (разметка тайтлов, пилоты).
    pub fn concurrency(&self, p: Provider) -> usize {
        match p {
            Provider::Deepseek => self.deepseek_concurrency,
            _ => 4,
        }
    }

    /// Ключ поставщика.
    pub fn key(&self, p: Provider) -> Option<&str> {
        match p {
            Provider::Anthropic => self.anthropic_key.as_deref(),
            Provider::Gemini => self.gemini_key.as_deref(),
            Provider::Deepseek => self.deepseek_key.as_deref(),
        }
    }

    pub fn prices(&self) -> HashMap<&str, Price> {
        self.models
            .iter()
            .filter_map(|m| m.price.map(|p| (m.id.as_str(), p)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(pairs: &[(&str, &str)]) -> Result<LlmConfig> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        LlmConfig::from_vars(&|k| {
            pairs
                .iter()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.clone())
        })
    }

    #[test]
    fn no_keys_means_no_models() {
        let c = cfg(&[]).unwrap();
        assert!(c.models.is_empty());
        assert_eq!(c.arena_daily_turns, 60);
        assert_eq!(
            (
                c.tags_live_group,
                c.tags_group_max_tokens,
                c.llm_timeout_secs
            ),
            (10, 32_000, 600)
        );
    }

    #[test]
    fn an_anthropic_key_enables_the_default_pair_with_known_prices() {
        let c = cfg(&[("ANTHROPIC_API_KEY", "k")]).unwrap();
        let ids: Vec<_> = c.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["claude-sonnet-5-5", "claude-haiku-5-5"]);
        let sonnet = c.model("claude-sonnet-5-5").unwrap().price.unwrap();
        assert_eq!(
            (sonnet.input, sonnet.output, sonnet.cache_read),
            (2.0, 10.0, 0.10)
        );
        assert!((sonnet.cache_write - 2.5).abs() < 1e-9);
    }

    #[test]
    fn gemini_needs_both_a_key_and_a_model_and_its_price_comes_from_the_env() {
        assert!(cfg(&[("GEMINI_API_KEY", "k")]).unwrap().models.is_empty());
        assert!(cfg(&[("GEMINI_MODEL", "m")]).unwrap().models.is_empty());
        let c = cfg(&[("GEMINI_API_KEY", "k"), ("GEMINI_MODEL", "g-x")]).unwrap();
        assert_eq!(c.models[0].id, "gemini:g-x");
        assert!(c.models[0].price.is_none(), "без цены стоимость не считаем");
        let c = cfg(&[
            ("GEMINI_API_KEY", "k"),
            ("GEMINI_MODEL", "g-x"),
            ("GEMINI_PRICE_IN", "1.5"),
            ("GEMINI_PRICE_OUT", "6"),
        ])
        .unwrap();
        assert_eq!(c.models[0].price.unwrap().output, 6.0);
    }

    #[test]
    fn deepseek_needs_both_a_key_and_a_model_and_takes_its_address_from_the_env() {
        assert!(cfg(&[("DEEPSEEK_API_KEY", "k")]).unwrap().models.is_empty());
        let c = cfg(&[("DEEPSEEK_API_KEY", "k"), ("DEEPSEEK_MODEL", "d-x")]).unwrap();
        assert_eq!(c.models[0].id, "deepseek:d-x");
        assert_eq!(c.models[0].provider, Provider::Deepseek);
        assert_eq!(c.deepseek_url, "https://api.deepseek.com");
        assert_eq!(c.key(Provider::Deepseek), Some("k"));
        assert!(!Provider::Deepseek.supports_effort());
        let c = cfg(&[
            ("DEEPSEEK_API_KEY", "k"),
            ("DEEPSEEK_MODEL", "d-x"),
            ("DEEPSEEK_BASE_URL", "https://shop.example/v1/"),
            ("DEEPSEEK_PRICE_IN", "0.1"),
            ("DEEPSEEK_PRICE_OUT", "0.3"),
        ])
        .unwrap();
        assert_eq!(c.deepseek_url, "https://shop.example/v1");
        assert_eq!(c.models[0].price.unwrap().output, 0.3);
        assert_eq!(
            (c.deepseek_thinking, c.deepseek_reasoning_effort.clone()),
            (None, None)
        );
        let c = cfg(&[
            ("DEEPSEEK_THINKING", "disabled"),
            ("DEEPSEEK_REASONING_EFFORT", "low"),
        ])
        .unwrap();
        assert_eq!(c.deepseek_thinking, Some(false));
        assert_eq!(c.deepseek_reasoning_effort.as_deref(), Some("low"));
        assert_eq!(c.concurrency(Provider::Deepseek), 3);
        assert_eq!(c.concurrency(Provider::Gemini), 4);
        assert!(cfg(&[("DEEPSEEK_THINKING", "off")]).is_err());
        assert!(cfg(&[("DEEPSEEK_REASONING_EFFORT", "turbo")]).is_err());
    }

    #[test]
    fn the_portion_size_and_answer_limit_are_capped() {
        let c = cfg(&[
            ("TAGS_LIVE_GROUP", "500"),
            ("TAGS_GROUP_MAX_TOKENS", "900000"),
        ])
        .unwrap();
        assert_eq!((c.tags_live_group, c.tags_group_max_tokens), (50, 64_000));
    }

    #[test]
    fn bad_values_are_refused() {
        assert!(cfg(&[("ARENA_DAILY_TURNS", "0")]).is_err());
        assert!(
            cfg(&[
                ("ANTHROPIC_API_KEY", "k"),
                ("ARENA_ANTHROPIC_MODELS", "a,a")
            ])
            .is_err()
        );
        assert!(
            cfg(&[
                ("GEMINI_API_KEY", "k"),
                ("GEMINI_MODEL", "m"),
                ("GEMINI_PRICE_IN", "x"),
                ("GEMINI_PRICE_OUT", "1")
            ])
            .is_err()
        );
    }
}
