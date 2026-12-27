//! Клиенты языковых моделей по HTTP (у Rust нет официального SDK Anthropic). Одна поверхность для арены, будущего чата рекомендаций (R7)
//! и разметки каталога (R10): стабильная часть промпта идёт отдельными блоками и кэшируется у поставщика (R11), меняющаяся — после неё.
//!
//! Токены считаем в четырёх видах (вход без кэша, чтение кэша, запись в кэш, выход): от попаданий в кэш зависит стоимость, и по ним
//! видно, работает ли кэширование (`cache_read` = 0 на повторных запросах значит, что префикс где-то меняется).

pub mod anthropic;
pub mod batch;
pub mod config;
pub mod deepseek;
pub mod gemini;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::ToSchema;

pub use config::{EFFORTS, Gateway, LlmConfig, ModelSpec, Price, Protocol, Provider};

/// Реплика диалога.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub role: Role,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

/// Картинка к запросу. Умеет ли её модель, заранее не знаем: не умеет — поставщик ответит ошибкой.
#[derive(Debug, Clone)]
pub struct Picture {
    /// Подпись перед картинкой («Кадр 1»): по ней модель ссылается на картинку в ответе.
    pub label: String,
    /// `image/jpeg`, `image/png` или `image/webp`.
    pub mime: &'static str,
    /// Содержимое в base64: одна картинка уходит нескольким моделям, поэтому не копируем.
    pub data: Arc<str>,
}

/// Запрос к модели.
#[derive(Debug, Clone)]
pub struct ChatRequest {
    /// Стабильные блоки системной части (роль, профиль пользователя): кэшируются, поэтому не должны меняться между запросами.
    pub system: Vec<String>,
    /// Диалог: начинается и заканчивается репликой пользователя.
    pub turns: Vec<Turn>,
    /// Картинки к последней реплике пользователя, идут перед её текстом.
    pub pictures: Vec<Picture>,
    pub max_tokens: u32,
    /// Усилие Claude (`low`…`max`); `None` — умолчание модели. У других поставщиков не используется.
    pub effort: Option<String>,
}

impl ChatRequest {
    /// Реплики с картинками: они есть только у последней.
    pub(crate) fn illustrated(&self) -> impl Iterator<Item = (&Turn, &[Picture])> {
        let last = self.turns.len().saturating_sub(1);
        self.turns.iter().enumerate().map(move |(i, turn)| {
            let pictures: &[Picture] = if i == last { &self.pictures } else { &[] };
            (turn, pictures)
        })
    }
}

/// Содержимое реплики для протоколов OpenAI и Messages: без картинок — строка, как раньше; с картинками — список частей (подпись, картинка, …, текст).
pub(crate) fn content_parts(
    turn: &Turn,
    pictures: &[Picture],
    image: impl Fn(&Picture) -> Value,
) -> Value {
    if pictures.is_empty() {
        return json!(turn.text);
    }
    let text = |text: &str| json!({ "type": "text", "text": text });
    let mut parts: Vec<Value> = pictures
        .iter()
        .flat_map(|p| [text(&p.label), image(p)])
        .collect();
    parts.push(text(&turn.text));
    Value::Array(parts)
}

/// Достаёт первый JSON-объект из ответа: модель может обернуть его текстом или кодовым блоком, а после него дописать пояснение или второй объект.
/// Берём ровно один объект с первой `{`, всё после него игнорируем (раньше текст резался до последней `}`, и любой хвост ломал разбор).
pub fn json_object(text: &str) -> Result<Value, String> {
    let Some(start) = text.find('{') else {
        return Err("no JSON object in the answer".into());
    };
    match serde_json::Deserializer::from_str(&text[start..])
        .into_iter::<Value>()
        .next()
    {
        Some(Ok(v)) if v.is_object() => Ok(v),
        Some(Ok(_)) => Err("the answer is not an object".into()),
        Some(Err(e)) => Err(format!("bad JSON: {e}")),
        None => Err("no JSON object in the answer".into()),
    }
}

/// Расход токенов одного ответа.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Usage {
    /// Вход, не взятый из кэша.
    pub input: i64,
    /// Выход, включая размышления модели.
    pub output: i64,
    /// Вход, прочитанный из кэша.
    pub cache_read: i64,
    /// Вход, записанный в кэш.
    pub cache_write: i64,
}

impl Usage {
    /// Доля расхода порции на один из `parts` тайтлов: поровну, остаток у первого; сумма долей равна целому.
    pub fn share(self, parts: i64, index: i64) -> Usage {
        let part = |v: i64| v / parts + if index == 0 { v % parts } else { 0 };
        Usage {
            input: part(self.input),
            output: part(self.output),
            cache_read: part(self.cache_read),
            cache_write: part(self.cache_write),
        }
    }

    /// Стоимость в долларах; `None`, если цена модели неизвестна.
    pub fn cost(&self, price: Option<Price>) -> Option<f64> {
        let p = price?;
        let per = |tokens: i64, rate: f64| tokens as f64 * rate / 1_000_000.0;
        Some(
            per(self.input, p.input)
                + per(self.output, p.output)
                + per(self.cache_read, p.cache_read)
                + per(self.cache_write, p.cache_write),
        )
    }
}

/// Ответ модели.
#[derive(Debug, Clone)]
pub struct Reply {
    pub text: String,
    pub usage: Usage,
    /// Причина остановки у поставщика (`end_turn`, `max_tokens`, `refusal`, `STOP`…).
    pub stop: Option<String>,
    pub latency_ms: i64,
}

#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("no api key for {0}")]
    NoKey(&'static str),
    #[error("{provider} answered {status}: {body}")]
    Api {
        provider: &'static str,
        status: u16,
        body: String,
    },
    #[error("{provider} request failed: {message}")]
    Transport {
        provider: &'static str,
        message: String,
    },
    #[error("{provider} returned no text ({reason})")]
    Empty {
        provider: &'static str,
        reason: String,
    },
}

impl LlmError {
    /// Временный сбой, который проходит сам: перегрузка поставщика (429, 5xx) или обрыв связи. Повтор позже имеет смысл, ответ не «плохой».
    pub fn is_transient(&self) -> bool {
        match self {
            LlmError::Api { status, .. } => matches!(status, 408 | 425 | 429 | 500..=599),
            LlmError::Transport { .. } => true,
            LlmError::NoKey(_) | LlmError::Empty { .. } => false,
        }
    }
}

/// Расход одного запроса для учёта.
#[derive(Debug, Clone)]
pub struct Spent {
    pub connection: String,
    /// Последние знаки ключа.
    pub key_tail: String,
    /// Идентификатор модели в нашей базе.
    pub model: String,
    /// Для чего был запрос: `arena`, `site`, `channel`, `tags`.
    pub purpose: &'static str,
    pub ok: bool,
    pub usage: Usage,
    /// `None` — цена модели неизвестна.
    pub cost: Option<f64>,
}

/// Куда сообщать о расходе. Вызывается на каждый запрос, поэтому не должен ждать.
pub type Meter = Arc<dyn Fn(Spent) + Send + Sync>;

/// Клиент всех поставщиков: общий пул соединений, ключи и адреса из конфига.
#[derive(Clone)]
pub struct Llm {
    http: reqwest::Client,
    config: Arc<LlmConfig>,
    meter: Option<Meter>,
    purpose: &'static str,
    /// Сколько ждёт вызывающий: повторы, которые не успеют до этого срока, бессмысленны.
    patience: Option<Duration>,
}

/// Запрос в полёте. Если вызывающий перестал ждать и бросил его, учёт всё равно увидит неудачу: поставщик мог успеть посчитать токены.
struct Flight<'a> {
    llm: &'a Llm,
    model: &'a ModelSpec,
    landed: bool,
}

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        if !self.landed {
            self.llm.record(self.model, Usage::default(), None, false);
        }
    }
}

impl Llm {
    pub fn new(config: LlmConfig) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.llm_timeout_secs))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("anime-hub")
            .build()
            .expect("http client");
        Llm {
            http,
            config: Arc::new(config),
            meter: None,
            purpose: "other",
            patience: None,
        }
    }

    /// Включает учёт расходов у этого клиента и всех его копий.
    pub fn with_meter(mut self, meter: Meter) -> Self {
        self.meter = Some(meter);
        self
    }

    /// Копия клиента для вызывающего, который ждёт не дольше `patience`: вместо паузы за пределами срока он сразу получает ошибку поставщика.
    pub fn within(&self, patience: Duration) -> Self {
        Self {
            patience: Some(patience),
            ..self.clone()
        }
    }

    /// Копия клиента, чьи расходы записываются на назначение `purpose`.
    pub fn tagged(&self, purpose: &'static str) -> Self {
        Self {
            purpose,
            ..self.clone()
        }
    }

    /// Сообщает о расходе. Напрямую нужна только пакетной обработке: у неё своя цена, а ответы приходят не из `chat`.
    pub fn record(&self, model: &ModelSpec, usage: Usage, cost: Option<f64>, ok: bool) {
        if let Some(meter) = &self.meter {
            let (connection, key_tail) = self.config.account(model);
            meter(Spent {
                connection,
                key_tail,
                model: model.id.clone(),
                purpose: self.purpose,
                ok,
                usage,
                cost,
            });
        }
    }

    /// Снимок настроек на операцию. Пул HTTP остаётся общим для всех запросов.
    pub fn with_config(&self, config: LlmConfig) -> Self {
        Self {
            config: Arc::new(config),
            ..self.clone()
        }
    }

    pub fn config(&self) -> &LlmConfig {
        &self.config
    }

    /// Создаёт пакет запросов (только Anthropic) и возвращает его идентификатор.
    pub async fn batch_create(
        &self,
        model: &ModelSpec,
        items: &[batch::BatchRequest],
    ) -> Result<String, LlmError> {
        batch::create(&self.http, &self.config, model, items).await
    }

    /// Закончилась ли обработка пакета.
    pub async fn batch_ended(&self, id: &str) -> Result<bool, LlmError> {
        batch::ended(&self.http, &self.config, id).await
    }

    /// Результаты закончившегося пакета.
    pub async fn batch_results(&self, id: &str) -> Result<Vec<batch::BatchLine>, LlmError> {
        batch::results(&self.http, &self.config, id).await
    }

    /// Один запрос к модели.
    pub async fn chat(&self, model: &ModelSpec, req: &ChatRequest) -> Result<Reply, LlmError> {
        let started = Instant::now();
        let mut flight = Flight {
            llm: self,
            model,
            landed: false,
        };
        let mut reply = match model.provider {
            Provider::Anthropic => anthropic::chat(&self.http, &self.config, model, req).await?,
            Provider::Gemini => gemini::chat(&self.http, &self.config, model, req).await?,
            Provider::Deepseek => {
                let deadline = self.patience.map(|p| started + p);
                deepseek::chat(&self.http, &self.config, model, req, deadline).await?
            }
        };
        flight.landed = true;
        self.record(model, reply.usage, reply.usage.cost(model.price), true);
        reply.latency_ms = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
        Ok(reply)
    }
}

/// Текст ошибки поставщика для журнала и интерфейса: обрезаем длинные тела.
pub(crate) fn clip(body: &str, key: &str) -> String {
    body.replace(key, "[redacted]").chars().take(400).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_of_a_portion_add_up_to_the_whole() {
        let usage = Usage {
            input: 1_003,
            output: 500,
            cache_read: 7,
            cache_write: 0,
        };
        let sum = (0..4)
            .map(|i| usage.share(4, i))
            .fold(Usage::default(), |a, b| Usage {
                input: a.input + b.input,
                output: a.output + b.output,
                cache_read: a.cache_read + b.cache_read,
                cache_write: a.cache_write + b.cache_write,
            });
        assert_eq!(sum, usage);
    }

    /// Картинки уходят только с последней репликой, каждая после своей подписи; запрос без картинок остаётся прежней строкой.
    #[test]
    fn pictures_go_with_the_last_turn_in_every_protocol() {
        let model = |provider| ModelSpec {
            id: "x:m".into(),
            provider,
            model: "m".into(),
            price: None,
        };
        let turn = |role, text: &str| Turn {
            role,
            text: text.into(),
        };
        let req = ChatRequest {
            system: vec![],
            turns: vec![
                turn(Role::User, "раньше"),
                turn(Role::Assistant, "ответ"),
                turn(Role::User, "какой лучше?"),
            ],
            pictures: vec![Picture {
                label: "Кадр 1".into(),
                mime: "image/jpeg",
                data: "QUJD".into(),
            }],
            max_tokens: 10,
            effort: None,
        };
        let text = |t: &str| json!({ "type": "text", "text": t });
        let cfg = LlmConfig::from_vars(&|_: &str| None).unwrap();
        let open = deepseek::body(&cfg, &model(Provider::Deepseek), &req);
        assert_eq!(open["messages"][0]["content"], "раньше");
        assert_eq!(
            open["messages"][2]["content"],
            json!([
                text("Кадр 1"),
                { "type": "image_url", "image_url": { "url": "data:image/jpeg;base64,QUJD" } },
                text("какой лучше?")
            ])
        );
        let claude = anthropic::body(&model(Provider::Anthropic), &req);
        assert_eq!(claude["messages"][0]["content"], "раньше");
        assert_eq!(
            claude["messages"][2]["content"],
            json!([
                text("Кадр 1"),
                { "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": "QUJD" } },
                text("какой лучше?")
            ])
        );
        let gemini = gemini::body(&req);
        assert_eq!(
            gemini["contents"][0]["parts"],
            json!([{ "text": "раньше" }])
        );
        assert_eq!(
            gemini["contents"][2]["parts"],
            json!([
                { "text": "Кадр 1" },
                { "inlineData": { "mimeType": "image/jpeg", "data": "QUJD" } },
                { "text": "какой лучше?" }
            ])
        );
    }

    #[test]
    fn cost_sums_the_four_token_kinds_and_needs_a_price() {
        let price = Price {
            input: 2.0,
            output: 10.0,
            cache_read: 0.1,
            cache_write: 2.5,
        };
        let usage = Usage {
            input: 1_000,
            output: 500,
            cache_read: 4_000,
            cache_write: 2_000,
        };
        let cost = usage.cost(Some(price)).unwrap();
        // 0.002 + 0.005 + 0.0004 + 0.005
        assert!((cost - 0.0124).abs() < 1e-9, "{cost}");
        assert_eq!(usage.cost(None), None);
    }
}
