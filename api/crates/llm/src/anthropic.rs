//! Anthropic Messages API по HTTP (`POST /v1/messages`).
//!
//! Кэширование включаем сами: оно не автоматическое. Последний блок системной части помечен `cache_control: ephemeral`, поэтому всё, что
//! выше него (роль, профиль пользователя), читается из кэша на повторных запросах, а реплики диалога идут после точки и кэш не ломают.
//! Параметры выборки (`temperature` и т. п.) не отправляем: новые модели принимают только значения по умолчанию.

use serde_json::{Value, json};

use super::{ChatRequest, LlmConfig, LlmError, ModelSpec, Reply, Role, Usage, clip, content_parts};

const VERSION: &str = "2023-06-01";
const NAME: &str = "anthropic";

fn message_body(model: &ModelSpec, req: &ChatRequest) -> Value {
    let messages: Vec<Value> = req
        .illustrated()
        .map(|(t, pictures)| {
            json!({
                "role": match t.role { Role::User => "user", Role::Assistant => "assistant" },
                "content": content_parts(t, pictures, |p| json!({
                    "type": "image",
                    "source": { "type": "base64", "media_type": p.mime, "data": &*p.data },
                })),
            })
        })
        .collect();
    json!({ "model": model.model, "max_tokens": req.max_tokens, "messages": messages })
}

/// Совместимым шлюзам достаточно строки system, без расширений Claude для кэша и усилия.
pub(super) fn compatible_body(model: &ModelSpec, req: &ChatRequest) -> Value {
    let mut payload = message_body(model, req);
    if !req.system.is_empty() {
        payload["system"] = json!(req.system.join("\n\n"));
    }
    payload
}

pub fn body(model: &ModelSpec, req: &ChatRequest) -> Value {
    body_with(model, req, false)
}

/// Тело запроса; `long_cache` — кэш живёт час, а не пять минут (в пакетах ответы приходят не сразу, и короткий кэш успевает остыть).
pub fn body_with(model: &ModelSpec, req: &ChatRequest, long_cache: bool) -> Value {
    let last = req.system.len().saturating_sub(1);
    let system: Vec<Value> = req
        .system
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let mut block = json!({ "type": "text", "text": text });
            if i == last {
                block["cache_control"] = if long_cache {
                    json!({ "type": "ephemeral", "ttl": "1h" })
                } else {
                    json!({ "type": "ephemeral" })
                };
            }
            block
        })
        .collect();
    let mut body = message_body(model, req);
    if !system.is_empty() {
        body["system"] = Value::Array(system);
    }
    // усилие — главный рычаг скорости и цены у новых моделей: меньше размышлений, быстрее и дешевле ответ
    if let Some(effort) = &req.effort {
        body["output_config"] = json!({ "effort": effort });
    }
    body
}

pub fn parse(json: &Value) -> Result<Reply, LlmError> {
    let stop = json
        .get("stop_reason")
        .and_then(Value::as_str)
        .map(str::to_string);
    let text: String = json
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n\n");
    if text.trim().is_empty() {
        return Err(LlmError::Empty {
            provider: NAME,
            reason: stop.unwrap_or_else(|| "no stop reason".into()),
        });
    }
    let n = |key: &str| {
        json.pointer(&format!("/usage/{key}"))
            .and_then(Value::as_i64)
            .unwrap_or(0)
    };
    Ok(Reply {
        text,
        usage: Usage {
            input: n("input_tokens"),
            output: n("output_tokens"),
            cache_read: n("cache_read_input_tokens"),
            cache_write: n("cache_creation_input_tokens"),
        },
        stop,
        latency_ms: 0,
    })
}

/// Тело успешного ответа; не 2xx — ошибка поставщика с обрезанным телом.
pub(super) async fn read_body(resp: reqwest::Response, key: &str) -> Result<String, LlmError> {
    let status = resp.status();
    let text = resp.text().await.map_err(|e| LlmError::Transport {
        provider: NAME,
        message: e.without_url().to_string(),
    })?;
    if !status.is_success() {
        return Err(LlmError::Api {
            provider: NAME,
            status: status.as_u16(),
            body: clip(&text, key),
        });
    }
    Ok(text)
}

pub(super) fn messages(
    http: &reqwest::Client,
    base: &str,
    key: &str,
    bearer: bool,
) -> reqwest::RequestBuilder {
    let root = base.strip_suffix("/v1").unwrap_or(base);
    let req = http
        .post(format!("{root}/v1/messages"))
        .header("anthropic-version", VERSION);
    if bearer {
        req.bearer_auth(key)
    } else {
        req.header("x-api-key", key)
    }
}

pub async fn chat(
    http: &reqwest::Client,
    cfg: &LlmConfig,
    model: &ModelSpec,
    req: &ChatRequest,
) -> Result<Reply, LlmError> {
    let key = cfg.anthropic_key.as_deref().ok_or(LlmError::NoKey(NAME))?;
    let resp = messages(http, &cfg.anthropic_url, key, false)
        .json(&body(model, req))
        .send()
        .await
        .map_err(|e| LlmError::Transport {
            provider: NAME,
            message: e.without_url().to_string(),
        })?;
    let text = read_body(resp, key).await?;
    let json: Value = serde_json::from_str(&text).map_err(|e| LlmError::Transport {
        provider: NAME,
        message: format!("bad json: {e}"),
    })?;
    parse(&json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Provider, Turn};

    fn spec() -> ModelSpec {
        ModelSpec {
            id: "m".into(),
            provider: Provider::Anthropic,
            model: "claude-sonnet-5-5".into(),
            price: None,
        }
    }

    #[test]
    fn only_the_last_system_block_is_a_cache_breakpoint_and_no_sampling_params_are_sent() {
        let req = ChatRequest {
            pictures: Vec::new(),
            system: vec!["роль".into(), "профиль".into()],
            turns: vec![
                Turn {
                    role: Role::User,
                    text: "привет".into(),
                },
                Turn {
                    role: Role::Assistant,
                    text: "здравствуйте".into(),
                },
                Turn {
                    role: Role::User,
                    text: "ещё".into(),
                },
            ],
            max_tokens: 100,
            effort: None,
        };
        let b = body(&spec(), &req);
        assert!(b.get("output_config").is_none());
        let low = body(
            &spec(),
            &ChatRequest {
                pictures: Vec::new(),
                effort: Some("low".into()),
                ..req.clone()
            },
        );
        assert_eq!(low["output_config"]["effort"], "low");
        assert_eq!(b["model"], "claude-sonnet-5-5");
        assert!(b["system"][0].get("cache_control").is_none());
        assert_eq!(b["system"][1]["cache_control"]["type"], "ephemeral");
        assert_eq!(b["messages"].as_array().unwrap().len(), 3);
        assert_eq!(b["messages"][1]["role"], "assistant");
        for key in ["temperature", "top_p", "top_k", "thinking", "tool_choice"] {
            assert!(b.get(key).is_none(), "{key} не отправляем");
        }
    }

    #[test]
    fn the_reply_keeps_text_blocks_only_and_reads_cache_counters() {
        let r = parse(&json!({
            "content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": "один"}, {"type": "text", "text": "два"}],
            "stop_reason": "end_turn",
            "usage": {"input_tokens": 10, "output_tokens": 20, "cache_read_input_tokens": 3000, "cache_creation_input_tokens": 0}
        }))
        .unwrap();
        assert_eq!(r.text, "один\n\nдва");
        assert_eq!(
            r.usage,
            Usage {
                input: 10,
                output: 20,
                cache_read: 3000,
                cache_write: 0
            }
        );
        assert_eq!(r.stop.as_deref(), Some("end_turn"));
    }

    #[test]
    fn a_refusal_without_text_is_an_error_that_names_the_reason() {
        let e = parse(&json!({"content": [], "stop_reason": "refusal", "usage": {}})).unwrap_err();
        assert!(e.to_string().contains("refusal"), "{e}");
    }
}
