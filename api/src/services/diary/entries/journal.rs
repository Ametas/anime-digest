use super::*;

pub(super) async fn journal(
    conn: &mut PgConnection,
    user_id: i64,
    title_id: i64,
    kind: &str,
    payload: Value,
) -> Result<(), ApiError> {
    sqlx::query(
        "insert into diary.events (user_id, title_id, kind, payload) values ($1, $2, $3, $4)",
    )
    .bind(user_id)
    .bind(title_id)
    .bind(kind)
    .bind(payload)
    .execute(conn)
    .await?;
    Ok(())
}

pub(super) fn changes_json(c: &Changes) -> Value {
    let mut m = serde_json::Map::new();
    if let Some((from, to)) = c.status {
        m.insert("status".into(), json!({"from": from, "to": to}));
    }
    if let Some((from, to)) = c.progress {
        m.insert("progress".into(), json!({"from": from, "to": to}));
    }
    if let Some((from, to)) = c.volumes {
        m.insert("volumes".into(), json!({"from": from, "to": to}));
    }
    if let Some((from, to)) = c.rating {
        m.insert("rating".into(), json!({"from": from, "to": to}));
    }
    if c.note {
        m.insert("note".into(), json!(true));
    }
    Value::Object(m)
}

pub(super) fn event_data(entry_id: i64, title_id: i64, s: &EntryState, extra: Value) -> Value {
    let mut v = json!({
        "entry_id": entry_id, "title_id": title_id,
        "status": s.status, "progress": s.progress, "rating": s.rating,
    });
    if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    v
}

/// Журнал `diary.events` по изменениям: по записи на каждое изменённое поле. Текст заметки в журнал не пишется.
pub(super) async fn journal_changes(
    conn: &mut PgConnection,
    user_id: i64,
    title_id: i64,
    c: &Changes,
) -> Result<(), ApiError> {
    if let Some((from, to)) = c.status {
        journal(
            conn,
            user_id,
            title_id,
            "status",
            json!({"from": from, "to": to}),
        )
        .await?;
    }
    for (kind, change) in [("progress", c.progress), ("volumes", c.volumes)] {
        if let Some((from, to)) = change {
            let payload = json!({"from": from, "to": to});
            journal(conn, user_id, title_id, kind, payload).await?;
        }
    }
    if let Some((from, to)) = c.rating {
        journal(
            conn,
            user_id,
            title_id,
            "rating",
            json!({"from": from, "to": to}),
        )
        .await?;
    }
    if c.note {
        journal(conn, user_id, title_id, "note", json!({})).await?;
    }
    Ok(())
}
