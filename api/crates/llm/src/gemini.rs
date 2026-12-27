//! Gemini по HTTP (`generateContent`). Кэш у Gemini неявный (сам, по общему префиксу), поэтому `cache_control` нет; токены из кэша
//! приходят в `cachedContentTokenCount` и учитываются как чтение кэша. Размышления модели оплачиваются как выход.

use serde_json::{Value, json};

use super::{ChatRequest, LlmConfig, LlmError, ModelSpec, Reply, Role, Usage, clip};

const NAME: &str = "gemini";

pub fn body(req: &ChatRequest) -> Value {
    let contents: Vec<Value> = req
        .illustrated()
        .map(|(t, pictures)| {
            let mut parts: Vec<Value> = pictures
                .iter()
                .flat_map(|p| {
                    [
                        json!({ "text": p.label }),
                        json!({ "inlineData": { "mimeType": p.mime, "data": &*p.data } }),
                    ]
                })
                .collect();
            parts.push(json!({ "text": t.text }));
            json!({
                "role": match t.role { Role::User => "user", Role::Assistant => "model" },
                "parts": parts,
            })
        })
        .collect();
    let mut body =
        json!({ "contents": contents, "generationConfig": { "maxOutputTokens": req.max_tokens } });
    if !req.system.is_empty() {
        let parts: Vec<Value> = req.system.iter().map(|s| json!({ "text": s })).collect();
        body["systemInstruction"] = json!({ "parts": parts });
    }
    body
}

pub fn parse(json: &Value) -> Result<Reply, LlmError> {
    let candidate = json.pointer("/candidates/0");
    let stop = candidate
        .and_then(|c| c.get("finishReason"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let text: String = candidate
        .and_then(|c| c.pointer("/content/parts"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        // части-размышления (`thought: true`) пользователю не показываем
        .filter(|p| p.get("thought").and_then(Value::as_bool) != Some(true))
        .filter_map(|p| p.get("text").and_then(Value::as_str))
        .collect();
    if text.trim().is_empty() {
        let reason = stop
            .clone()
            .or_else(|| {
                json.pointer("/promptFeedback/blockReason")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "no finish reason".into());
        return Err(LlmError::Empty {
            provider: NAME,
            reason,
        });
    }
    let n = |key: &str| {
        json.pointer(&format!("/usageMetadata/{key}"))
            .and_then(Value::as_i64)
            .unwrap_or(0)
    };
    let cached = n("cachedContentTokenCount");
    Ok(Reply {
        text,
        usage: Usage {
            input: (n("promptTokenCount") - cached).max(0),
            output: n("candidatesTokenCount") + n("thoughtsTokenCount"),
            cache_read: cached,
            cache_write: 0,
        },
        stop,
        latency_ms: 0,
    })
}

pub async fn chat(
    http: &reqwest::Client,
    cfg: &LlmConfig,
    model: &ModelSpec,
    req: &ChatRequest,
) -> Result<Reply, LlmError> {
    let key = cfg.gemini_key.as_deref().ok_or(LlmError::NoKey(NAME))?;
    let resp = http
        .post(format!(
            "{}/v1beta/models/{}:generateContent",
            cfg.gemini_url, model.model
        ))
        .header("x-goog-api-key", key)
        .json(&body(req))
        .send()
        .await
        .map_err(|e| LlmError::Transport {
            provider: NAME,
            message: e.without_url().to_string(),
        })?;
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
    let json: Value = serde_json::from_str(&text).map_err(|e| LlmError::Transport {
        provider: NAME,
        message: format!("bad json: {e}"),
    })?;
    parse(&json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Turn;

    #[test]
    fn the_body_maps_roles_and_puts_the_system_part_aside() {
        let b = body(&ChatRequest {
            pictures: Vec::new(),
            system: vec!["роль".into()],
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
            max_tokens: 50,
            effort: None,
        });
        assert_eq!(b["systemInstruction"]["parts"][0]["text"], "роль");
        assert_eq!(b["contents"][1]["role"], "model");
        assert_eq!(b["generationConfig"]["maxOutputTokens"], 50);
    }

    #[test]
    fn thoughts_are_billed_as_output_but_never_shown_and_cache_is_split_out() {
        let r = parse(&json!({
            "candidates": [{"content": {"parts": [{"text": "скрыто", "thought": true}, {"text": "ответ"}]}, "finishReason": "STOP"}],
            "usageMetadata": {"promptTokenCount": 1000, "cachedContentTokenCount": 800, "candidatesTokenCount": 40, "thoughtsTokenCount": 60}
        }))
        .unwrap();
        assert_eq!(r.text, "ответ");
        assert_eq!(
            r.usage,
            Usage {
                input: 200,
                output: 100,
                cache_read: 800,
                cache_write: 0
            }
        );
    }

    #[test]
    fn a_blocked_prompt_is_an_error_with_the_reason() {
        let e = parse(&json!({"promptFeedback": {"blockReason": "SAFETY"}})).unwrap_err();
        assert!(e.to_string().contains("SAFETY"), "{e}");
    }
}
