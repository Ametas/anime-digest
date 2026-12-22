//! Что происходит, когда выпуск не вышел: тайтлы возвращаются в отбор, день освобождается, в тему модерации уходит сообщение с причиной.
use super::*;
use crate::services::editorial_flow::{self as flow, Outcome};

/// После стольких неудачных отправок подряд версия закрывается.
const ATTEMPTS: i32 = 5;

/// Почему версия не вышла. Код хранится в `reason` и уходит боту; тексты — у бота и в админке.
#[derive(Clone, Copy)]
pub(super) enum Loss {
    /// Не собралась обложка или снимок.
    Preparation,
    /// Telegram отказал несколько раз подряд.
    Delivery,
    /// Факты больше не подтверждаются.
    Facts,
    /// Неизвестно, вышла ли публикация: нужна проверка канала вручную.
    Unconfirmed,
    /// До конца дня не одобрили или не отправили.
    Expired,
    /// Часть материала выпала: готовится новая версия, прежнее одобрение снято.
    Shrunk,
    /// Модератор попросил другой набор, а подходящих тайтлов больше нет. Выпуск не меняется.
    Exhausted,
}

impl Loss {
    fn code(self) -> &'static str {
        match self {
            Loss::Preparation => "preparation",
            Loss::Delivery => "delivery",
            Loss::Facts => "facts",
            Loss::Unconfirmed => "unconfirmed",
            Loss::Expired => "expired",
            Loss::Shrunk => "shrunk",
            Loss::Exhausted => "exhausted",
        }
    }
}

/// Сообщение в тему модерации (для теста — в тестовую). `detail` — названия или пусто.
pub(super) async fn notice(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
    loss: Loss,
    detail: &str,
) -> Result<(), sqlx::Error> {
    let (rubric, test): (EditorialRubric, bool) =
        sqlx::query_as("select rubric,channel is null from hub.editorial_posts where id=$1")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
    events::emit(
        conn,
        "editorial.notice",
        None,
        serde_json::json!({
            "id": id, "revision": revision, "rubric": rubric, "topic": rubric.topic(),
            "test": test, "reason": loss.code(), "detail": detail,
        }),
    )
    .await?;
    Ok(())
}

/// Освобождает день и тайтлы выпуска, который не вышел.
async fn close(conn: &mut PgConnection, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update hub.editorial_posts set closed_at=now() where id=$1 and channel is not null",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("delete from hub.editorial_items where post_id=$1")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub(super) async fn fail(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
    loss: Loss,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update hub.editorial_versions set state='failed',cover=null,reason=$3
        where id=$1 and revision=$2",
    )
    .bind(id)
    .bind(revision)
    .bind(loss.code())
    .execute(&mut *conn)
    .await?;
    close(conn, id).await?;
    notice(conn, id, revision, loss, "").await
}

/// Итог отправки. `message_id` — сообщение Telegram при успехе.
pub(super) async fn settle(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
    (state, test): (EditorialState, bool),
    outcome: Outcome,
    message_id: Option<i32>,
) -> Result<bool, sqlx::Error> {
    let Some(next) = flow::ack(state, test, outcome) else {
        return Ok(false);
    };
    if outcome == Outcome::Sent || next == EditorialState::Uncertain {
        let preview = state == EditorialState::Reviewing;
        sqlx::query(
            "update hub.editorial_versions set state=$3,attempts=0,
            preview_id=case when $4 then $5 else preview_id end,
            message_id=case when $4 then message_id else $5 end,
            cover=case when $4 then cover end,
            reason=case when $3='uncertain' then $6 end
            where id=$1 and revision=$2",
        )
        .bind(id)
        .bind(revision)
        .bind(next)
        .bind(preview)
        .bind(message_id)
        .bind(Loss::Unconfirmed.code())
        .execute(&mut *conn)
        .await?;
        if next == EditorialState::Uncertain {
            notice(conn, id, revision, Loss::Unconfirmed, "").await?;
        }
        return Ok(true);
    }
    // Паузы между попытками: 1, 2, 4 и 8 минут. Сигнал боту повторяет `delivery::remind`.
    let attempts: i32 = sqlx::query_scalar(
        "update hub.editorial_versions set state=$3,attempts=attempts+1,
        retry_at=now()+interval '1 minute'*power(2,attempts)
        where id=$1 and revision=$2 returning attempts",
    )
    .bind(id)
    .bind(revision)
    .bind(next)
    .fetch_one(&mut *conn)
    .await?;
    if attempts >= ATTEMPTS {
        fail(conn, id, revision, Loss::Delivery).await?;
    }
    Ok(true)
}

/// Отправки без подтверждения дольше пяти минут: бот перезапустился или потерял ответ API.
pub(super) async fn overdue(
    conn: &mut PgConnection,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let rows: Vec<(i64, i32, EditorialState, bool)> = sqlx::query_as(
        "select v.id,v.revision,v.state,p.channel is null
        from hub.editorial_versions v join hub.editorial_posts p using(id)
        where v.state in ('reviewing','publishing','testing')
        and v.started_at<$1::timestamptz-interval '5 minutes' for update of v skip locked",
    )
    .bind(now)
    .fetch_all(&mut *conn)
    .await?;
    for (id, revision, state, test) in rows {
        settle(conn, id, revision, (state, test), Outcome::Unknown, None).await?;
    }
    Ok(())
}

/// Вчерашние выпуски, которые не успели одобрить или отправить.
pub(super) async fn expire(conn: &mut PgConnection, day: NaiveDate) -> Result<(), sqlx::Error> {
    let rows: Vec<(i64, i32)> = sqlx::query_as(
        "update hub.editorial_versions v set state='expired',cover=null,reason=$2
        from hub.editorial_posts p where v.id=p.id and p.channel is not null and p.day<$1
        and v.state in ('queued','preparing','ready','waiting','approved','publish_ready')
        returning v.id,v.revision",
    )
    .bind(day)
    .bind(Loss::Expired.code())
    .fetch_all(&mut *conn)
    .await?;
    for (id, revision) in rows {
        close(conn, id).await?;
        notice(conn, id, revision, Loss::Expired, "").await?;
    }
    Ok(())
}
