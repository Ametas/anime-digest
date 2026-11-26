//! API → боты через Redis Streams.
//!
//! Один stream (`EVENTS_STREAM`, по умолчанию `events`), у каждого бота своя consumer group
//! `bot-<name>`. Событие адресовано боту полем `target` (`*` — всем).

use anyhow::Result;
use redis::{AsyncCommands, aio::ConnectionManager, streams::StreamMaxlen};

/// Приблизительный потолок длины stream, чтобы он не рос бесконечно.
const MAX_LEN: usize = 10_000;

/// Кладёт событие в stream, возвращает его id.
pub async fn publish(
    redis: &mut ConnectionManager,
    stream: &str,
    target: &str,
    kind: &str,
    payload: &serde_json::Value,
) -> Result<String> {
    let id: String = redis
        .xadd_maxlen(
            stream,
            StreamMaxlen::Approx(MAX_LEN),
            "*",
            &[
                ("target", target),
                ("type", kind),
                ("payload", &payload.to_string()),
            ],
        )
        .await?;
    Ok(id)
}
