//! Что происходит, когда выпуск не вышел: тайтлы возвращаются в отбор, день освобождается, в тему модерации уходит сообщение с причиной.
use super::*;
use crate::services::{
    channel_posts::{self, Origin},
    channel_runtime::{RETRIES, retry_pause},
    editorial_flow::{self as flow, Outcome},
};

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
    /// Рассуждение пишет только модель, а она не выбрана или не ответила.
    Voice,
    /// Пост вышел, а опрос Telegram не принял.
    Poll,
    /// Режим без одобрения: выпуск выйдет сам, если не вмешаться.
    Auto,
    /// Наступил день выпуска, а одобренной темы нет.
    Topic,
    /// Администратор убрал выпуск из очереди.
    Withdrawn,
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
            Loss::Voice => "voice",
            Loss::Poll => "poll",
            Loss::Auto => "auto",
            Loss::Topic => "topic",
            Loss::Withdrawn => "withdrawn",
        }
    }
}

/// Сообщение рубрики без выпуска: собирать было нечего.
pub(super) async fn remind_rubric(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    loss: Loss,
) -> Result<(), sqlx::Error> {
    let data = serde_json::json!({
        "id": 0, "revision": 0, "rubric": rubric, "topic": rubric.topic(),
        "test": false, "reason": loss.code(), "detail": "",
    });
    events::emit(conn, "editorial.notice", None, data).await?;
    Ok(())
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

/// Закреп в теме модерации показывает, что выйдет само: одобренное превью закреплено, а как только версию заменили, отклонили, опубликовали или
/// она не вышла, закреп снимается. Старое превью снимаем в любом случае: его мог закрепить и человек. Без превью делать нечего.
pub(super) async fn pin(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
    pinned: bool,
) -> Result<(), sqlx::Error> {
    let preview: Option<i32> = sqlx::query_scalar(
        "select v.preview_id from hub.editorial_versions v join hub.editorial_posts p using(id)
        where v.id=$1 and v.revision=$2 and p.channel is not null",
    )
    .bind(id)
    .bind(revision)
    .fetch_optional(&mut *conn)
    .await?
    .flatten();
    if let Some(message_id) = preview {
        let data = serde_json::json!({"message_id": message_id, "pinned": pinned});
        events::emit(conn, "editorial.pin", None, data).await?;
    }
    Ok(())
}

/// Освобождает день, тайтлы и тему выпуска, который не вышел.
async fn close(conn: &mut PgConnection, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update hub.editorial_posts set closed_at=now() where id=$1 and channel is not null",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("delete from hub.editorial_items where post_id=$1")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("update hub.editorial_news set post_id=null where post_id=$1")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    // тема вернётся в следующий раз
    sqlx::query("update hub.editorial_topics set post_id=null where post_id=$1")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Освобождает материал выпуска вне расписания, когда его пост удалили из канала. Плановый выпуск остаётся закрытым для повтора.
pub(in crate::services) async fn release_forced(
    conn: &mut PgConnection,
    id: i64,
) -> Result<(), sqlx::Error> {
    let forced: bool = sqlx::query_scalar("select forced from hub.editorial_posts where id=$1")
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
    if forced {
        close(conn, id).await?;
    }
    Ok(())
}

pub(super) async fn fail(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
    loss: Loss,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update hub.editorial_versions set state='failed',cover=null,slides='{}',reason=$3
        where id=$1 and revision=$2",
    )
    .bind(id)
    .bind(revision)
    .bind(loss.code())
    .execute(&mut *conn)
    .await?;
    pin(conn, id, revision, false).await?;
    close(conn, id).await?;
    notice(conn, id, revision, loss, "").await
}

/// Убирает версию из очереди по просьбе администратора. Тайтлы и тема возвращаются в отбор, но сам автосбор в этот день нового выпуска не
/// начнёт: иначе убранное вернулось бы через четверть часа.
pub async fn withdraw(
    db: &PgPool,
    actor: &str,
    rubric: EditorialRubric,
    id: i64,
    revision: i32,
) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let state: EditorialState = sqlx::query_scalar(
        "select v.state from hub.editorial_versions v join hub.editorial_posts p using(id)
        where v.id=$1 and v.revision=$2 and p.rubric=$3 for update of v",
    )
    .bind(id)
    .bind(revision)
    .bind(rubric)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::NotFound("edition is not found".into()))?;
    if !flow::withdrawable(state) {
        return Err(ApiError::Conflict("edition is not in the queue".into()));
    }
    sqlx::query(
        "update hub.editorial_versions set state='rejected',cover=null,slides='{}',reason=$3
        where id=$1 and revision=$2",
    )
    .bind(id)
    .bind(revision)
    .bind(Loss::Withdrawn.code())
    .execute(&mut *tx)
    .await?;
    pin(&mut tx, id, revision, false).await?;
    close(&mut tx, id).await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.withdraw",
        "post",
        &id.to_string(),
        None,
        Some(serde_json::json!({"revision":revision})),
    )
    .await?;
    tx.commit().await?;
    Ok(())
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
            -- у теста со слайдами обложка нужна «Другим кадрам»
            cover=case when $4 or ($3='tested' and cardinality(slides)>0) then cover end,
            slides=case when $4 then slides else '{}' end,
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
        if let (EditorialState::Published, Some(message)) = (next, message_id) {
            let channel: Option<i64> =
                sqlx::query_scalar("select channel from hub.editorial_posts where id=$1")
                    .bind(id)
                    .fetch_one(&mut *conn)
                    .await?;
            if let Some(channel) = channel {
                channel_posts::record(conn, channel, message, Origin::Edition(id)).await?;
            }
        }
        if matches!(next, EditorialState::Published | EditorialState::Uncertain) {
            pin(conn, id, revision, false).await?;
        }
        if next == EditorialState::Uncertain {
            notice(conn, id, revision, Loss::Unconfirmed, "").await?;
        }
        if next == EditorialState::Waiting {
            approve_auto(conn, id, revision).await?;
        }
        return Ok(true);
    }
    // Сигнал боту повторяет `delivery::remind`.
    let attempts: i32 = sqlx::query_scalar(concat!(
        "update hub.editorial_versions set state=$3,attempts=attempts+1,retry_at=",
        retry_pause!(),
        " where id=$1 and revision=$2 returning attempts"
    ))
    .bind(id)
    .bind(revision)
    .bind(next)
    .fetch_one(&mut *conn)
    .await?;
    if attempts >= RETRIES {
        fail(conn, id, revision, Loss::Delivery).await?;
    }
    Ok(true)
}

/// «19:05» из минут от полуночи.
pub(in crate::services) fn clock(minute: i16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// В режиме `auto` доставленное превью сразу одобрено: до часа публикации модератор может его отклонить или переписать.
async fn approve_auto(conn: &mut PgConnection, id: i64, revision: i32) -> Result<(), sqlx::Error> {
    let minute: Option<i16> = sqlx::query_scalar(
        "update hub.editorial_versions v set state='approved' from hub.editorial_posts p
        where p.id=v.id and p.auto and v.id=$1 and v.revision=$2 returning (select r.publish_minute from hub.editorial_rubrics r where r.code=p.rubric)",
    )
    .bind(id)
    .bind(revision)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(minute) = minute {
        pin(conn, id, revision, true).await?;
        let at = clock(minute);
        notice(conn, id, revision, Loss::Auto, &at).await?;
        wake(conn).await?;
    }
    Ok(())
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
        "update hub.editorial_versions v set state='expired',cover=null,slides='{}',reason=$2
        from hub.editorial_posts p where v.id=p.id and p.channel is not null and p.day<$1
        and v.state in ('queued','preparing','ready','waiting','approved','publish_ready')
        returning v.id,v.revision",
    )
    .bind(day)
    .bind(Loss::Expired.code())
    .fetch_all(&mut *conn)
    .await?;
    for (id, revision) in rows {
        pin(conn, id, revision, false).await?;
        close(conn, id).await?;
        notice(conn, id, revision, Loss::Expired, "").await?;
    }
    Ok(())
}
