//! Шлюзы DeepSeek и других моделей. Формат HTTP и авторизация выбираются независимо от имени модели.
//! Повторы и обработка ограничений общие для обоих протоколов.
//!
//! Кэш у DeepSeek неявный (по общему префиксу): попадания приходят в `prompt_cache_hit_tokens` (или `prompt_tokens_details.cached_tokens`
//! у сервисов-посредников) и учитываются как чтение кэша. Размышления входят в `completion_tokens` и оплачиваются как выход, текст
//! размышлений (`reasoning_content`) пользователю не показываем. Усилия у модели нет. Картинки уходят в теле запроса
//! (`data:`): ссылки на чужие адреса принимают не все модели за этими шлюзами.

use serde_json::{Value, json};

use super::{
    ChatRequest, LlmConfig, LlmError, ModelSpec, Protocol, Reply, Role, Usage, anthropic, clip,
    content_parts,
};

const NAME: &str = "deepseek";

pub fn body(cfg: &LlmConfig, model: &ModelSpec, req: &ChatRequest) -> Value {
    let mut messages = Vec::with_capacity(req.turns.len() + 1);
    // стабильная часть одним системным сообщением: так её принимают все OpenAI-совместимые серверы, а префикс остаётся неизменным для кэша
    if !req.system.is_empty() {
        messages.push(json!({ "role": "system", "content": req.system.join("\n\n") }));
    }
    messages.extend(req.illustrated().map(|(t, pictures)| {
        json!({
            "role": match t.role { Role::User => "user", Role::Assistant => "assistant" },
            "content": content_parts(t, pictures, |p| json!({
                "type": "image_url",
                "image_url": { "url": format!("data:{};base64,{}", p.mime, p.data) },
            })),
        })
    }));
    let mut body = json!({ "model": model.model, "messages": messages, "max_tokens": req.max_tokens, "stream": false });
    // Настройки DeepSeek из окружения не должны уходить другим поставщикам.
    if cfg.gateways.contains_key(&model.id) && !model.id.starts_with("deepseek:") {
        return body;
    }
    // по умолчанию у DeepSeek размышления включены с глубиной high: ответ занимает секунды и сотни токенов сверху; настройки из `.env` их выключают или ограничивают
    if let Some(on) = cfg.deepseek_thinking {
        body["thinking"] = json!({ "type": if on { "enabled" } else { "disabled" } });
    }
    if let Some(effort) = &cfg.deepseek_reasoning_effort {
        body["reasoning_effort"] = json!(effort);
    }
    body
}

/// Текст сообщения: строка, а у части серверов — список частей с `text`.
fn content(message: Option<&Value>) -> String {
    match message.and_then(|m| m.get("content")) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect(),
        _ => String::new(),
    }
}

pub fn parse(json: &Value) -> Result<Reply, LlmError> {
    let choice = json.pointer("/choices/0");
    let stop = choice
        .and_then(|c| c.get("finish_reason"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let text = content(choice.and_then(|c| c.get("message")));
    if text.trim().is_empty() {
        return Err(LlmError::Empty {
            provider: NAME,
            reason: stop.unwrap_or_else(|| "no finish reason".into()),
        });
    }
    let n = |pointer: &str| json.pointer(pointer).and_then(Value::as_i64);
    let cached = n("/usage/prompt_cache_hit_tokens")
        .or_else(|| n("/usage/prompt_tokens_details/cached_tokens"))
        .unwrap_or(0);
    Ok(Reply {
        text,
        usage: Usage {
            input: (n("/usage/prompt_tokens").unwrap_or(0) - cached).max(0),
            output: n("/usage/completion_tokens").unwrap_or(0),
            cache_read: cached,
            cache_write: 0,
        },
        stop,
        latency_ms: 0,
    })
}

/// Сколько раз пробуем запрос, прежде чем отдать ошибку: перегрузка прокси-сервиса (429, 503) обычно проходит за секунды.
const ATTEMPTS: u32 = 8;
/// Потолок паузы между попытками.
const MAX_PAUSE_MS: u64 = 60_000;

/// Через сколько секунд сервер просит повторить: заголовок `Retry-After` или поле `retry_after` в теле.
fn retry_after(headers: &reqwest::header::HeaderMap, body: &str) -> Option<u64> {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .or_else(|| {
            serde_json::from_str::<Value>(body)
                .ok()?
                .get("retry_after")?
                .as_u64()
        })
}

/// Пауза перед следующей попыткой: растёт вдвое от базовой, не меньше, чем просит сервер; небольшой разброс разводит параллельные запросы.
fn pause(cfg: &LlmConfig, attempt: u32, asked_secs: Option<u64>) -> std::time::Duration {
    let grown = cfg.deepseek_retry_ms.saturating_mul(1 << attempt.min(10));
    let asked = asked_secs.unwrap_or(0).saturating_mul(1000);
    let jitter = u64::from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos()),
    ) % (cfg.deepseek_retry_ms / 2 + 1);
    std::time::Duration::from_millis(grown.max(asked).min(MAX_PAUSE_MS) + jitter)
}

/// Один запрос без повторов: ошибка несёт статус и тело; вторым значением — просьба сервера подождать, третьим — запрос оборвался по таймауту.
async fn once(
    request: reqwest::RequestBuilder,
    key: &str,
    payload: &Value,
) -> (Result<Value, LlmError>, Option<u64>, bool) {
    let resp = match request.json(payload).send().await {
        Ok(r) => r,
        Err(e) => {
            let timed_out = e.is_timeout();
            return (
                Err(LlmError::Transport {
                    provider: NAME,
                    message: e.without_url().to_string(),
                }),
                None,
                timed_out,
            );
        }
    };
    let status = resp.status();
    let headers = resp.headers().clone();
    let text = match resp.text().await {
        Ok(t) => t,
        Err(e) => {
            let timed_out = e.is_timeout();
            return (
                Err(LlmError::Transport {
                    provider: NAME,
                    message: e.without_url().to_string(),
                }),
                None,
                timed_out,
            );
        }
    };
    let asked = retry_after(&headers, &text);
    if !status.is_success() {
        return (
            Err(LlmError::Api {
                provider: NAME,
                status: status.as_u16(),
                body: clip(&text, key),
            }),
            asked,
            false,
        );
    }
    (
        serde_json::from_str(&text).map_err(|e| LlmError::Transport {
            provider: NAME,
            message: format!("bad json: {e}"),
        }),
        None,
        false,
    )
}

pub async fn chat(
    http: &reqwest::Client,
    cfg: &LlmConfig,
    model: &ModelSpec,
    req: &ChatRequest,
    deadline: Option<std::time::Instant>,
) -> Result<Reply, LlmError> {
    let (url, key, protocol) = match cfg.gateways.get(&model.id) {
        Some(g) => (g.endpoint.as_str(), g.key.as_str(), g.protocol),
        None => (
            cfg.deepseek_url.as_str(),
            cfg.deepseek_key.as_deref().ok_or(LlmError::NoKey(NAME))?,
            Protocol::OpenAi,
        ),
    };
    let messages = protocol != Protocol::OpenAi;
    let payload = if messages {
        anthropic::compatible_body(model, req)
    } else {
        body(cfg, model, req)
    };
    let mut attempt = 0;
    loop {
        let request = if messages {
            anthropic::messages(http, url, key, protocol == Protocol::MessagesBearer)
        } else {
            http.post(format!("{url}/chat/completions"))
                .bearer_auth(key)
        };
        let (result, asked, timed_out) = once(request, key, &payload).await;
        match result {
            Ok(json) if messages => return anthropic::parse(&json),
            Ok(json) => return parse(&json),
            // оборванный по таймауту запрос долгий: повторяем один раз, а не восемь
            Err(e)
                if e.is_transient() && attempt + 1 < ATTEMPTS && !(timed_out && attempt >= 1) =>
            {
                let wait = pause(cfg, attempt, asked);
                if deadline.is_some_and(|d| std::time::Instant::now() + wait >= d) {
                    return Err(e);
                }
                tokio::time::sleep(wait).await;
                attempt += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Provider, Turn};

    fn config(pairs: &[(&str, &str)]) -> LlmConfig {
        LlmConfig::from_vars(&|k| {
            pairs
                .iter()
                .find(|(key, _)| *key == k)
                .map(|(_, v)| v.to_string())
        })
        .unwrap()
    }

    fn spec() -> ModelSpec {
        ModelSpec {
            id: "deepseek:m".into(),
            provider: Provider::Deepseek,
            model: "deepseek-v4.1-flash-1214-uncensored".into(),
            price: None,
        }
    }

    #[test]
    fn the_body_joins_the_system_blocks_and_maps_roles() {
        let b = body(
            &config(&[]),
            &spec(),
            &ChatRequest {
                pictures: Vec::new(),
                system: vec!["роль".into(), "профиль".into()],
                turns: vec![
                    Turn {
                        role: Role::User,
                        text: "а".into(),
                    },
                    Turn {
                        role: Role::Assistant,
                        text: "б".into(),
                    },
                    Turn {
                        role: Role::User,
                        text: "в".into(),
                    },
                ],
                max_tokens: 70,
                effort: Some("low".into()),
            },
        );
        assert_eq!(b["model"], "deepseek-v4.1-flash-1214-uncensored");
        assert_eq!(b["messages"][0]["role"], "system");
        assert_eq!(b["messages"][0]["content"], "роль\n\nпрофиль");
        assert_eq!(b["messages"][2]["role"], "assistant");
        assert_eq!(b["messages"].as_array().unwrap().len(), 4);
        assert_eq!(
            (b["max_tokens"].clone(), b["stream"].clone()),
            (json!(70), json!(false))
        );
        assert!(
            b.get("reasoning_effort").is_none() && b.get("thinking").is_none(),
            "по умолчанию настроек размышлений нет"
        );
    }

    #[test]
    fn thinking_settings_from_the_env_go_into_the_body() {
        let req = ChatRequest {
            pictures: Vec::new(),
            system: vec![],
            turns: vec![Turn {
                role: Role::User,
                text: "а".into(),
            }],
            max_tokens: 10,
            effort: None,
        };
        let off = body(&config(&[("DEEPSEEK_THINKING", "disabled")]), &spec(), &req);
        assert_eq!(off["thinking"]["type"], "disabled");
        let max = body(
            &config(&[
                ("DEEPSEEK_THINKING", "enabled"),
                ("DEEPSEEK_REASONING_EFFORT", "max"),
            ]),
            &spec(),
            &req,
        );
        assert_eq!(
            (
                max["thinking"]["type"].clone(),
                max["reasoning_effort"].clone()
            ),
            (json!("enabled"), json!("max"))
        );
    }

    #[test]
    fn the_reply_ignores_reasoning_and_splits_the_cache_out_of_the_input() {
        let r = parse(&json!({
            "choices": [{"message": {"content": "ответ", "reasoning_content": "скрыто"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 1000, "completion_tokens": 80, "prompt_cache_hit_tokens": 700}
        }))
        .unwrap();
        assert_eq!(r.text, "ответ");
        assert_eq!(
            r.usage,
            Usage {
                input: 300,
                output: 80,
                cache_read: 700,
                cache_write: 0
            }
        );
        assert_eq!(r.stop.as_deref(), Some("stop"));
        // посредники кладут кэш в prompt_tokens_details, а текст — списком частей
        let r = parse(&json!({
            "choices": [{"message": {"content": [{"type": "text", "text": "раз"}, {"type": "text", "text": "два"}]}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 50, "completion_tokens": 5, "prompt_tokens_details": {"cached_tokens": 20}}
        }))
        .unwrap();
        assert_eq!(
            (r.text.as_str(), r.usage.cache_read, r.usage.input),
            ("раздва", 20, 30)
        );
    }

    #[test]
    fn an_empty_answer_is_an_error_with_the_finish_reason() {
        let e =
            parse(&json!({"choices": [{"message": {"content": null}, "finish_reason": "length"}]}))
                .unwrap_err();
        assert!(e.to_string().contains("length"), "{e}");
        assert!(parse(&json!({})).is_err());
    }
}
