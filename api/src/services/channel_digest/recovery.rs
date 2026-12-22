//! Сбои утреннего выпуска: тот же повтор, что у рубрик редакции (`editorial/recovery.rs`). Тест, превью, закреп и правку повторять безопасно,
//! публикацию — только после явного отказа Telegram. О том, что не удалось, бот пишет в тему модерации.
use super::*;
use crate::services::{
    channel_posts::{self, Origin},
    channel_runtime::{RETRIES, retry_pause},
    editorial,
    editorial_flow::Outcome,
};
use chrono::{DateTime, Utc};

/// Что делать после операции бота: следующее состояние при успехе и куда вернуться для повтора.
fn steps(action: &str) -> Option<(&'static str, &'static str)> {
    Some(match action {
        "testing" => ("tested", "ready"),
        "reviewing" => ("waiting", "ready"),
        "publishing" => ("pin", "approved"),
        "pinning" => ("unpin", "pin"),
        "unpinning" => ("published", "unpin"),
        "editing" => ("published", "edit_ready"),
        _ => return None,
    })
}

/// Куда попадает выпуск, когда попытки кончились, и код сообщения модераторам.
fn gave_up(action: &str) -> (&'static str, &'static str) {
    match action {
        // пост вышел: без закрепа и со старым текстом он всё равно полезен
        "pinning" => ("unpin", "digest_pin"),
        "unpinning" => ("published", "digest_unpin"),
        "editing" => ("published", "digest_edit"),
        _ => ("failed", "digest_delivery"),
    }
}

/// Сообщение в тему «Редакция · Утренний дайджест» (для теста — в тестовую).
async fn notice(
    conn: &mut PgConnection,
    id: i64,
    reason: &str,
    detail: &str,
) -> Result<(), sqlx::Error> {
    let test: bool =
        sqlx::query_scalar("select channel is null from hub.channel_digest where id=$1")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
    let data = serde_json::json!({
        "id": id, "revision": 0, "rubric": "morning", "topic": "Утренний дайджест",
        "test": test, "reason": reason, "detail": detail,
    });
    events::emit(conn, "editorial.notice", None, data).await?;
    Ok(())
}

/// Итог операции бота. `false` — выпуск уже в другом состоянии.
pub(super) async fn settle(
    conn: &mut PgConnection,
    id: i64,
    action: &str,
    channel: Option<i64>,
    outcome: Outcome,
    message_id: i32,
) -> Result<bool, ApiError> {
    let Some((done, again)) = steps(action) else {
        return Err(ApiError::invalid("unknown digest action"));
    };
    let attempts: Option<i32> = sqlx::query_scalar(
        "select attempts from hub.channel_digest where id=$1 and state=$2
        and (channel is null or $3::bigint is null or channel=$3) for update",
    )
    .bind(id)
    .bind(action)
    .bind(channel)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(attempts) = attempts else {
        return Ok(false);
    };
    if outcome == Outcome::Sent {
        sqlx::query(
            "update hub.channel_digest
            set state=case when $2='unpin' and previous_id is null then 'published' else $2 end,
                message_id=case when state='publishing' then $3 else message_id end,
                cover=case when state='testing' then null else cover end,
                checked_at=now(),draft_rows=null,attempts=0,retry_at=null where id=$1",
        )
        .bind(id)
        .bind(done)
        .bind(message_id)
        .execute(&mut *conn)
        .await?;
        if action == "reviewing" {
            approve_auto(conn, id).await?;
        }
        if let ("publishing", Some(channel)) = (action, channel) {
            channel_posts::record(conn, channel, message_id, Origin::Digest(id)).await?;
        }
        return Ok(true);
    }
    let (state, reason) = if action == "publishing" && outcome == Outcome::Unknown {
        // сообщение могло выйти: повтор дал бы дубль
        ("uncertain", Some("digest_unconfirmed"))
    } else if attempts + 1 >= RETRIES {
        let (state, reason) = gave_up(action);
        (state, Some(reason))
    } else {
        (again, None)
    };
    sqlx::query(concat!(
        "update hub.channel_digest
        set state=case when $2='unpin' and previous_id is null then 'published' else $2 end,checked_at=now(),
            attempts=case when $3 then 0 else attempts+1 end,
            retry_at=case when $3 then null else ",
        retry_pause!(),
        " end where id=$1"
    ))
    .bind(id)
    .bind(state)
    .bind(reason.is_some())
    .execute(&mut *conn)
    .await?;
    if let Some(reason) = reason {
        notice(conn, id, reason, "").await?;
    }
    Ok(true)
}

/// Режим без одобрения: доставленное превью сразу одобрено, до выхода его можно отклонить.
async fn approve_auto(conn: &mut PgConnection, id: i64) -> Result<(), ApiError> {
    let minute: Option<i16> = sqlx::query_scalar(
        "update hub.channel_digest d set state='approved' from hub.digest_settings s
        where d.id=$1 and d.state='waiting' and s.auto returning s.publish_minute",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(minute) = minute {
        notice(conn, id, "digest_auto", &editorial::clock(minute)).await?;
        wake(conn).await?;
    }
    Ok(())
}

/// Не собралась обложка: пробуем снова с той же паузой, потом сдаёмся.
pub(super) async fn unprepared(
    conn: &mut PgConnection,
    id: i64,
    revision: i64,
) -> Result<(), sqlx::Error> {
    let state: Option<String> = sqlx::query_scalar(concat!(
        "update hub.channel_digest set state=case when attempts+1<$3 then 'queued' when message_id is not null then 'published' else 'failed' end,
            finished_at=now(),attempts=attempts+1,retry_at=",
        retry_pause!(),
        " where id=$1 and revision=$2 and state='preparing' returning state"
    ))
    .bind(id)
    .bind(revision)
    .bind(RETRIES)
    .fetch_optional(&mut *conn)
    .await?;
    if matches!(state.as_deref(), Some("failed" | "published")) {
        notice(conn, id, "digest_preparation", "").await?;
    }
    Ok(())
}

/// Операции без подтверждения дольше пяти минут: бот перезапустился или потерял ответ API.
pub(super) async fn overdue(conn: &mut PgConnection) -> Result<(), ApiError> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "select id,state from hub.channel_digest
        where state in ('testing','reviewing','publishing','pinning','unpinning','editing')
        and checked_at<now()-interval '5 minutes' for update skip locked",
    )
    .fetch_all(&mut *conn)
    .await?;
    for (id, state) in rows {
        settle(conn, id, &state, None, Outcome::Unknown, 0).await?;
    }
    Ok(())
}

/// Окно публикации закрылось, а выпуск так и не одобрили или не отправили.
pub(super) async fn expire(conn: &mut PgConnection, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "update hub.channel_digest set state='expired',cover=null,draft_rows=null
        where channel is not null and message_id is null and state in ('queued','ready','waiting','approved')
        and (day+case when forced then interval '24 hours'
            else make_interval(mins=>(select publish_minute+60 from hub.digest_settings)) end) at time zone 'Europe/Moscow'<=$1 returning id",
    )
    .bind(now)
    .fetch_all(&mut *conn)
    .await?;
    for id in ids {
        notice(conn, id, "digest_expired", "").await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_published_digest_never_falls_back_to_failed() {
        for action in ["pinning", "unpinning", "editing"] {
            assert_ne!(gave_up(action).0, "failed", "{action}");
        }
        for action in ["testing", "reviewing", "publishing"] {
            assert_eq!(gave_up(action).0, "failed", "{action}");
        }
        assert_eq!(steps("approve"), None);
    }
}
