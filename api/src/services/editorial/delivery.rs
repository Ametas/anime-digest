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
    pub state: String,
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
    // Снимок могли одобрить до исправления каталога. Не отправляем устаревшие
    // сведения и не оставляем такие версии в очереди навсегда.
    sqlx::query(concat!(
        "update hub.editorial_versions v set state='failed',cover=null
         from hub.editorial_posts p where p.id=v.id and p.rubric='binge'
         and v.state in ('ready','publish_ready') and (p.channel is null or p.channel=$1)
         and exists(select from jsonb_array_elements(p.facts) f
           left join catalog.titles t on t.id=(f->>'id')::bigint
           where t.id is null or not ",
        visible!("t"),
        "
             or t.release_status is distinct from 'released'
             or t.episodes_total is distinct from (f->>'episodes')::int
             or t.episodes_total<>(select count(distinct d.episode)
                 from catalog.schedule_events d where d.title_id=t.id and d.kind='dub_ru'
                 and d.at<=now() and d.episode between 1 and t.episodes_total
                 and d.episode=trunc(d.episode)))"
    ))
    .bind(channel)
    .execute(&mut *conn)
    .await?;
    let Some((id, revision, state, test)) = sqlx::query_as::<_, (i64,i32,String,bool)>(
        "select v.id,v.revision,v.state,p.channel is null
         from hub.editorial_versions v join hub.editorial_posts p using(id)
         where p.rubric='binge' and v.state in ('ready','publish_ready')
         and (p.channel is null or (p.channel=$1 and p.day=(now() at time zone 'Europe/Moscow')::date))
         order by (v.state='publish_ready') desc,v.created_at,v.id limit 1 for update of v skip locked"
    )
    .bind(channel)
    .fetch_optional(&mut *conn)
    .await? else { return Ok(None) };
    let Some(next) = flow::delivery(&state, test, channel < 0, false) else {
        return Ok(None);
    };
    Ok(sqlx::query_as("update hub.editorial_versions set state=$3, started_at=now()
        where id=$1 and revision=$2 returning id,revision,state,markdown,encode(cover,'base64') as cover_base64")
        .bind(id).bind(revision).bind(next).fetch_optional(conn).await?)
}

async fn ack(conn: &mut PgConnection, r: &EditorialRequest) -> Result<bool, ApiError> {
    let test = r.action == "testing";
    let Some(next) = flow::ack(&r.action, test, r.message_id) else {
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
    .bind(&r.action)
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
    let Some((state, by)) = sqlx::query_as::<_, (String, String)>(
        "select v.state,v.author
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
    let Some(next) = flow::decision(&state, &r.action, &r.note, false) else {
        return Ok(false);
    };
    let target = if next == "queued" { "superseded" } else { next };
    sqlx::query("update hub.editorial_versions set state=$3,cover=case when $3 not in ('superseded','rejected') then cover end where id=$1 and revision=$2")
        .bind(r.id).bind(r.revision).bind(target).execute(&mut *conn).await?;
    if next == "queued" {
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
            select $1,$2,$3,model,prompt,$4 from hub.editorial_rubrics where code='binge'",
        )
        .bind(r.id)
        .bind(r.revision + 1)
        .bind(author)
        .bind(r.note.trim())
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
    if next == "publish_ready" {
        ready(conn, r.id, r.revision).await?
    }
    if matches!(next, "queued" | "approved") {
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
