//! Публикатор outbox → Redis Streams.
//!
//! * Берёт пакет неопубликованных записей `FOR UPDATE SKIP LOCKED`: несколько воркеров не публикуют одну запись дважды
//!   одновременно и не ждут друг друга.
//! * Публикует пакет в Redis одной транзакцией MULTI/EXEC и только потом помечает записи опубликованными. Если воркер
//!   упал между этими шагами, записи уйдут повторно: **минимум одна доставка (at-least-once)**. Дубликат несёт тот же
//!   `event_id`, консьюмеры дедуплицируют по нему.
//! * Порядок гарантирован внутри пакета и между пакетами одного воркера, между воркерами — нет.
//!
//! Стримы по доменам: домен = первый сегмент темы, `user`/`referral` → `hub`, `subscription`/`payment` → `billing`;
//! имя стрима `<prefix>.<домен>`, неизвестный домен = его первый сегмент.

use anyhow::Result;
use redis::aio::ConnectionManager;
use sqlx::PgPool;

pub fn domain_of(topic: &str) -> &str {
    let head = topic.split('.').next().unwrap_or(topic);
    match head {
        "user" | "referral" => "hub",
        "subscription" | "payment" => "billing",
        other => other,
    }
}

pub fn stream_for(prefix: &str, topic: &str) -> String {
    format!("{prefix}.{}", domain_of(topic))
}

/// Публикует один пакет, возвращает число опубликованных записей.
pub async fn publish_batch(
    db: &PgPool,
    redis: &mut ConnectionManager,
    prefix: &str,
    batch: i64,
    maxlen: usize,
) -> Result<usize> {
    let mut tx = db.begin().await?;
    let rows: Vec<(i64, String, serde_json::Value)> = sqlx::query_as(
        "select id, topic, payload from hub.outbox
         where published_at is null order by id limit $1 for update skip locked",
    )
    .bind(batch)
    .fetch_all(&mut *tx)
    .await?;
    if rows.is_empty() {
        tx.commit().await?;
        return Ok(0);
    }

    let mut pipe = redis::pipe();
    pipe.atomic();
    for (id, topic, payload) in &rows {
        // Событие без собственного id (записанное мимо hub.emit_event) получает детерминированный id из outbox.
        let event_id = payload["id"]
            .as_str()
            .map_or_else(|| format!("outbox-{id}"), str::to_string);
        let user_id = payload["user_id"]
            .as_i64()
            .map(|u| u.to_string())
            .unwrap_or_default();
        pipe.cmd("XADD")
            .arg(stream_for(prefix, topic))
            .arg("MAXLEN")
            .arg("~")
            .arg(maxlen)
            .arg("*")
            .arg("event_id")
            .arg(event_id)
            .arg("v")
            .arg(payload["v"].as_i64().unwrap_or(1))
            .arg("topic")
            .arg(topic)
            .arg("ts")
            .arg(payload["ts"].as_str().unwrap_or_default())
            .arg("user_id")
            .arg(user_id)
            .arg("data")
            .arg(payload["data"].to_string())
            .ignore();
    }
    pipe.query_async::<()>(redis).await?;

    let ids: Vec<i64> = rows.iter().map(|r| r.0).collect();
    sqlx::query("update hub.outbox set published_at = now() where id = any($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(rows.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_map_to_domain_streams() {
        assert_eq!(stream_for("events", "user.created"), "events.hub");
        assert_eq!(stream_for("events", "referral.attributed"), "events.hub");
        assert_eq!(
            stream_for("events", "subscription.renewed"),
            "events.billing"
        );
        assert_eq!(stream_for("events", "payment.refunded"), "events.billing");
        assert_eq!(stream_for("ev", "diary.entry_added"), "ev.diary");
    }
}
