//! Message Batches API Anthropic (`/v1/messages/batches`): запросы уходят пачкой и обрабатываются асинхронно за половину цены. Ответ приходит не сразу
//! (обычно минуты, до суток), поэтому клиент только создаёт пакет, спрашивает его состояние и читает результаты; ожидание ведёт вызывающий.
//! Кэш подсказки в пакетах работает «по возможности», поэтому точка кэша ставится на час (`ttl: 1h`).

use std::time::Duration;

use serde_json::{Value, json};

use super::{ChatRequest, LlmConfig, LlmError, ModelSpec, Reply, anthropic};

const VERSION: &str = "2023-06-01";
const NAME: &str = "anthropic";
/// Создание пакета загружает много запросов разом, таймаут обычного запроса мал.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(600);

/// Один запрос пакета: `custom_id` вернётся в результате (1–64 знака из `[A-Za-z0-9_-]`).
pub struct BatchRequest {
    pub custom_id: String,
    pub req: ChatRequest,
}

/// Исход одного запроса пакета.
pub enum Outcome {
    Done(Reply),
    /// Ошибка, отмена или истечение срока: текст для журнала.
    Failed(String),
}

pub struct BatchLine {
    pub custom_id: String,
    pub outcome: Outcome,
}

fn key(cfg: &LlmConfig) -> Result<&str, LlmError> {
    cfg.anthropic_key.as_deref().ok_or(LlmError::NoKey(NAME))
}

fn transport(e: reqwest::Error) -> LlmError {
    LlmError::Transport {
        provider: NAME,
        message: e.without_url().to_string(),
    }
}

fn bad_json(e: serde_json::Error) -> LlmError {
    LlmError::Transport {
        provider: NAME,
        message: format!("bad json: {e}"),
    }
}

/// Создаёт пакет и возвращает его идентификатор.
pub async fn create(
    http: &reqwest::Client,
    cfg: &LlmConfig,
    model: &ModelSpec,
    items: &[BatchRequest],
) -> Result<String, LlmError> {
    let requests: Vec<Value> = items
        .iter()
        .map(|i| json!({ "custom_id": i.custom_id, "params": anthropic::body_with(model, &i.req, true) }))
        .collect();
    let resp = http
        .post(format!("{}/v1/messages/batches", cfg.anthropic_url))
        .header("x-api-key", key(cfg)?)
        .header("anthropic-version", VERSION)
        .timeout(UPLOAD_TIMEOUT)
        .json(&json!({ "requests": requests }))
        .send()
        .await
        .map_err(transport)?;
    let json: Value =
        serde_json::from_str(&anthropic::read_body(resp, key(cfg)?).await?).map_err(bad_json)?;
    json.get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| LlmError::Transport {
            provider: NAME,
            message: "the batch answer has no id".into(),
        })
}

/// Закончилась ли обработка пакета (`processing_status = ended`).
pub async fn ended(http: &reqwest::Client, cfg: &LlmConfig, id: &str) -> Result<bool, LlmError> {
    let resp = http
        .get(format!("{}/v1/messages/batches/{id}", cfg.anthropic_url))
        .header("x-api-key", key(cfg)?)
        .header("anthropic-version", VERSION)
        .send()
        .await
        .map_err(transport)?;
    let json: Value =
        serde_json::from_str(&anthropic::read_body(resp, key(cfg)?).await?).map_err(bad_json)?;
    Ok(json.get("processing_status").and_then(Value::as_str) == Some("ended"))
}

/// Разбирает JSONL результатов: по строке на запрос, порядок не гарантирован. Нечитаемая строка пропускается: тайтл останется без результата.
pub fn parse_results(text: &str) -> Vec<BatchLine> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|v| {
            let custom_id = v.get("custom_id")?.as_str()?.to_string();
            let result = v.get("result")?;
            let outcome = match result.get("type").and_then(Value::as_str) {
                Some("succeeded") => match result.get("message").map(anthropic::parse) {
                    Some(Ok(reply)) => Outcome::Done(reply),
                    Some(Err(e)) => Outcome::Failed(e.to_string()),
                    None => Outcome::Failed("no message in the result".into()),
                },
                Some("errored") => Outcome::Failed(
                    result
                        .pointer("/error/error/message")
                        .and_then(Value::as_str)
                        .unwrap_or("errored")
                        .to_string(),
                ),
                Some(other) => Outcome::Failed(other.to_string()),
                None => Outcome::Failed("unknown result".into()),
            };
            Some(BatchLine { custom_id, outcome })
        })
        .collect()
}

/// Результаты закончившегося пакета.
pub async fn results(
    http: &reqwest::Client,
    cfg: &LlmConfig,
    id: &str,
) -> Result<Vec<BatchLine>, LlmError> {
    let resp = http
        .get(format!(
            "{}/v1/messages/batches/{id}/results",
            cfg.anthropic_url
        ))
        .header("x-api-key", key(cfg)?)
        .header("anthropic-version", VERSION)
        .timeout(UPLOAD_TIMEOUT)
        .send()
        .await
        .map_err(transport)?;
    Ok(parse_results(&anthropic::read_body(resp, key(cfg)?).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_read_line_by_line_with_failures_kept_as_text() {
        let ok = r#"{"custom_id":"t1","result":{"type":"succeeded","message":{"content":[{"type":"text","text":"{}"}],"stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":3,"cache_creation_input_tokens":0}}}}"#;
        let err = r#"{"custom_id":"t2","result":{"type":"errored","error":{"type":"error","error":{"type":"invalid_request_error","message":"too long"}}}}"#;
        let expired = r#"{"custom_id":"t3","result":{"type":"expired"}}"#;
        let lines = parse_results(&format!("{ok}\n\n{err}\nnot json\n{expired}\n"));
        assert_eq!(lines.len(), 3);
        assert!(
            matches!(&lines[0].outcome, Outcome::Done(r) if r.usage.cache_read == 3 && r.usage.output == 5)
        );
        assert!(matches!(&lines[1].outcome, Outcome::Failed(m) if m == "too long"));
        assert!(matches!(&lines[2].outcome, Outcome::Failed(m) if m == "expired"));
        assert_eq!(lines[2].custom_id, "t3");
    }
}
