//! Переход фиксируем до вызова Telegram. При неизвестном результате повтор запрещён.
use super::*;
use crate::services::editorial_flow as flow;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialRequest {
    pub action: String,
    pub channel: i64,
    pub id: i64,
    pub revision: i32,
    pub message_id: i32,
    pub actor: i64,
    pub note: String,
}
#[derive(Serialize, ToSchema, FromRow)]
pub struct EditorialTask {
    pub id: i64,
    pub revision: i32,
    pub state: EditorialState,
    pub rubric: EditorialRubric,
    pub topic: String,
    pub markdown: String,
    pub cover_base64: String,
}
#[derive(Serialize, ToSchema)]
pub struct EditorialReply {
    pub accepted: bool,
    pub task: Option<EditorialTask>,
}

pub async fn exchange(db: &PgPool, r: EditorialRequest) -> Result<EditorialReply, ApiError> {
    let mut tx = db.begin().await?;
    let mut task = None;
    let accepted = match r.action.as_str() {
        "poll" => {
            task = claim(&mut tx, r.channel).await?;
            true
        }
        "reviewing" | "testing" | "publishing" => ack(&mut tx, &r).await?,
        _ => moderate(&mut tx, &r).await?,
    };
    tx.commit().await?;
    Ok(EditorialReply { accepted, task })
}

async fn claim(conn: &mut PgConnection, channel: i64) -> Result<Option<EditorialTask>, ApiError> {
    let codes = EditorialRubric::codes();
    loop {
        type Claim = (i64, i32, EditorialState, bool, EditorialRubric);
        let selected = sqlx::query_as::<_, Claim>(
            "select v.id,v.revision,v.state,p.channel is null,p.rubric
            from hub.editorial_versions v join hub.editorial_posts p using(id)
            where p.rubric=any($2) and v.state in ('ready','publish_ready')
            and (p.channel is null or (p.channel=$1 and p.day=(now() at time zone 'Europe/Moscow')::date))
            order by (v.state='publish_ready') desc,v.created_at,v.id limit 1 for update of v skip locked",
        )
        .bind(channel)
        .bind(&codes)
        .fetch_optional(&mut *conn)
        .await?;
        let Some((id, revision, state, test, rubric)) = selected else {
            return Ok(None);
        };
        if !rubric.valid(conn, id).await? {
            sqlx::query(
                "update hub.editorial_versions set state='failed',cover=null
                where id=$1 and revision=$2",
            )
            .bind(id)
            .bind(revision)
            .execute(&mut *conn)
            .await?;
            continue;
        }
        let Some(next) = flow::delivery(state, test, channel < 0, false) else {
            return Ok(None);
        };
        return Ok(sqlx::query_as(
            "update hub.editorial_versions set state=$3, started_at=now()
         where id=$1 and revision=$2 returning id,revision,state,markdown,
         encode(cover,'base64') as cover_base64,$4::text as rubric,$5::text as topic",
        )
        .bind(id)
        .bind(revision)
        .bind(next)
        .bind(rubric)
        .bind(rubric.topic())
        .fetch_optional(conn)
        .await?);
    }
}

async fn ack(conn: &mut PgConnection, r: &EditorialRequest) -> Result<bool, ApiError> {
    let stage = match r.action.as_str() {
        "testing" => EditorialState::Testing,
        "reviewing" => EditorialState::Reviewing,
        "publishing" => EditorialState::Publishing,
        _ => return Ok(false),
    };
    let test = stage == EditorialState::Testing;
    let Some(next) = flow::ack(stage, test, r.message_id) else {
        return Ok(false);
    };
    Ok(sqlx::query(
        "update hub.editorial_versions v set state=$4,
        preview_id=case when v.state='reviewing' then nullif($5,0) else preview_id end,
        message_id=case when v.state<>'reviewing' then nullif($5,0) end,
        cover=case when $4='waiting' then cover end
        from hub.editorial_posts p where p.id=v.id and v.id=$1 and v.revision=$2 and v.state=$3
        and ((p.channel is null and $6) or (not $6 and p.channel=$7))",
    )
    .bind(r.id)
    .bind(r.revision)
    .bind(stage)
    .bind(next)
    .bind(r.message_id)
    .bind(test)
    .bind(r.channel)
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

async fn moderate(conn: &mut PgConnection, r: &EditorialRequest) -> Result<bool, ApiError> {
    if r.actor <= 0 || r.message_id <= 0 {
        return Ok(false);
    }
    let Some((state, by, rubric)) = sqlx::query_as::<_, (EditorialState, String, EditorialRubric)>(
        "select v.state,v.author,p.rubric
        from hub.editorial_versions v join hub.editorial_posts p using(id)
        where v.id=$1 and v.revision=$2 and p.channel=$3 and v.preview_id=$4
        and p.day=(now() at time zone 'Europe/Moscow')::date for update of v",
    )
    .bind(r.id)
    .bind(r.revision)
    .bind(r.channel)
    .bind(r.message_id)
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(false);
    };
    let Some(next) = flow::decision(state, &r.action, &r.note, false) else {
        return Ok(false);
    };
    let target = if next == EditorialState::Queued {
        EditorialState::Superseded
    } else {
        next
    };
    sqlx::query(
        "update hub.editorial_versions set state=$3,cover=case when $3 not in ('superseded','rejected') then cover end
        where id=$1 and revision=$2",
    )
    .bind(r.id)
    .bind(r.revision)
    .bind(target)
    .execute(&mut *conn)
    .await?;
    if next == EditorialState::Queued {
        let mut author = by.as_str();
        if r.action == "author" {
            let index = Mascot::ALL
                .iter()
                .position(|m| m.name() == by)
                .ok_or_else(|| ApiError::invalid("invalid author"))?;
            author = Mascot::ALL[(index + 1) % Mascot::ALL.len()].name();
        }
        sqlx::query(
            "insert into hub.editorial_versions(id,revision,author,model,prompt,note)
            select $1,$2,$3,model,prompt,$4 from hub.editorial_rubrics where code=$5",
        )
        .bind(r.id)
        .bind(r.revision + 1)
        .bind(author)
        .bind(r.note.trim())
        .bind(rubric)
        .execute(&mut *conn)
        .await?;
    }
    events::audit(
        conn,
        "admin",
        &r.actor.to_string(),
        "editorial.moderate",
        "post",
        &r.id.to_string(),
        None,
        Some(serde_json::json!({"action":r.action,"revision":r.revision})),
    )
    .await?;
    if next == EditorialState::PublishReady {
        ready(conn, r.id, r.revision).await?
    }
    if matches!(next, EditorialState::Queued | EditorialState::Approved) {
        wake(conn).await?
    }
    Ok(true)
}

pub(super) async fn ready(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
) -> Result<(), sqlx::Error> {
    events::emit(
        conn,
        "editorial.ready",
        None,
        serde_json::json!({"id":id,"revision":revision}),
    )
    .await?;
    Ok(())
}
