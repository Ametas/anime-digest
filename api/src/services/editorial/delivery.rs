//! Переход фиксируем до вызова Telegram. При неизвестном результате повтор запрещён.
use super::{rubric::Check, thoughts::EditorialPoll, *};
use crate::services::{
    channel_memory::Echo,
    channel_reaction::ReactionVerdict,
    editorial_flow::{self as flow, Outcome},
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditorialRequest {
    pub action: String,
    pub channel: i64,
    pub id: i64,
    pub revision: i32,
    /// Сообщение Telegram; 0 — отправка не подтверждена.
    pub message_id: i32,
    pub actor: i64,
    pub note: String,
    /// Telegram точно не принял сообщение: повтор не создаст дубль.
    #[serde(default)]
    pub refused: bool,
    /// Сообщение с опросом, отправленное вслед за постом.
    #[serde(default)]
    pub poll_id: Option<i32>,
}
#[derive(Serialize, ToSchema)]
pub struct EditorialTask {
    pub id: i64,
    pub revision: i32,
    pub state: EditorialState,
    pub rubric: EditorialRubric,
    pub topic: String,
    /// Необязательные кнопки превью: `rewrite`, `reselect`.
    pub actions: Vec<String>,
    /// Выйдет сам: кнопка «По расписанию» не нужна.
    pub auto: bool,
    /// Опрос отдельным сообщением вслед за постом.
    pub poll: Option<EditorialPoll>,
    /// Справка модератору отдельным сообщением под превью: факты с цитатами и пост коллеги, на который отвечает автор. В канал не идёт.
    pub evidence: Option<String>,
    /// Пост канала, на который отвечает публикация.
    pub reply_to: Option<i32>,
    pub markdown: String,
    pub cover_base64: String,
    /// Слайды карусели после обложки (`slide1`, `slide2`…); пусто — обычный пост.
    pub slides_base64: Vec<String>,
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
            and (v.retry_at is null or v.retry_at<=now())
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
        match rubric.recheck(conn, id).await? {
            Check::Valid => {}
            Check::Invalid => {
                recovery::fail(conn, id, revision, Loss::Facts).await?;
                continue;
            }
            Check::Shrunk { facts, lost } => {
                shrink(conn, id, revision, rubric, facts, &lost).await?;
                if state == EditorialState::PublishReady {
                    let names: Vec<_> = lost.iter().map(|(_, name)| name.as_str()).collect();
                    recovery::notice(conn, id, revision, Loss::Shrunk, &names.join(", ")).await?;
                }
                continue;
            }
        }
        let facts = snapshot(conn, id).await?;
        let Some(next) = flow::delivery(state, test, channel < 0, false) else {
            return Ok(None);
        };
        type Sent = (
            String,
            String,
            bool,
            Option<sqlx::types::Json<Echo>>,
            Option<String>,
            bool,
            Option<sqlx::types::Json<ReactionVerdict>>,
            bool,
            Vec<String>,
            Option<String>,
        );
        let (markdown, cover_base64, auto, echo, model, remarked, verdict, reacted, slides_base64, cast): Sent = sqlx::query_as(
            "update hub.editorial_versions v set state=$3,started_at=now() from hub.editorial_posts p
            where p.id=v.id and v.id=$1 and v.revision=$2 returning v.markdown,encode(v.cover,'base64'),p.auto,v.echo,
            v.model,v.remark is not null,v.reaction_verdict,v.reaction is not null,
            array(select encode(s,'base64') from unnest(v.slides) with ordinality u(s,n) order by n),v.slides_note",
        )
        .bind(id)
        .bind(revision)
        .bind(next)
        .fetch_one(conn)
        .await?;
        let publishing = next == EditorialState::Publishing;
        return Ok(Some(EditorialTask {
            id,
            revision,
            state: next,
            rubric,
            topic: rubric.topic().into(),
            actions: rubric
                .actions(&facts)
                .iter()
                .copied()
                .chain((!slides_base64.is_empty()).then_some(slides::REFRAME))
                .map(Into::into)
                .collect(),
            auto,
            poll: thoughts::poll(rubric, &facts),
            evidence: (!publishing)
                .then(|| {
                    let reaction = verdict.map(|v| v.note(reacted));
                    let written = listing::written(rubric, &facts, model.as_deref(), remarked);
                    moderator_note(rubric, &facts, echo.as_ref(), written, reaction, cast)
                })
                .flatten(),
            reply_to: publishing
                .then(|| thoughts::reply_to(rubric, &facts).or(echo.as_ref().map(|e| e.message_id)))
                .flatten(),
            markdown: slides::carousel(&markdown, slides_base64.len()),
            cover_base64,
            slides_base64,
        }));
    }
}

/// Справка под превью: цитаты источника, пост коллеги, на который отвечает автор, и что в тексте не от модели.
fn moderator_note(
    rubric: EditorialRubric,
    facts: &serde_json::Value,
    echo: Option<&sqlx::types::Json<Echo>>,
    written: Option<String>,
    reaction: Option<String>,
    slides: Option<String>,
) -> Option<String> {
    let parts: Vec<_> = [
        stories::evidence(rubric, facts),
        echo.map(|e| e.note()),
        slides,
        written,
        reaction,
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

async fn snapshot(conn: &mut PgConnection, id: i64) -> Result<serde_json::Value, sqlx::Error> {
    sqlx::query_scalar("select facts from hub.editorial_posts where id=$1")
        .bind(id)
        .fetch_one(conn)
        .await
}

/// Выпуск без выпавших тайтлов: новая версия с тем же автором, одобрять её нужно заново.
async fn shrink(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
    rubric: EditorialRubric,
    facts: serde_json::Value,
    lost: &[(i64, String)],
) -> Result<(), sqlx::Error> {
    sqlx::query("update hub.editorial_posts set facts=$2 where id=$1")
        .bind(id)
        .bind(facts)
        .execute(&mut *conn)
        .await?;
    sqlx::query("delete from hub.editorial_items where post_id=$1 and title_id=any($2)")
        .bind(id)
        .bind(lost.iter().map(|(id, _)| *id).collect::<Vec<_>>())
        .execute(&mut *conn)
        .await?;
    revise(conn, id, revision, rubric, None, "").await
}

/// Заменяет версию следующей. Модель и пожелания — из текущих настроек рубрики, факты и (без `author`) автор прежние.
async fn revise(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
    rubric: EditorialRubric,
    author: Option<&str>,
    note: &str,
) -> Result<(), sqlx::Error> {
    let by: String = sqlx::query_scalar(
        "update hub.editorial_versions set state='superseded',cover=null,slides='{}'
        where id=$1 and revision=$2 returning author",
    )
    .bind(id)
    .bind(revision)
    .fetch_one(&mut *conn)
    .await?;
    recovery::pin(conn, id, revision, false).await?;
    sqlx::query(
        "insert into hub.editorial_versions(id,revision,author,model,prompt,note)
        select $1,$2,$3,model,prompt,$4 from hub.editorial_rubrics where code=$5",
    )
    .bind(id)
    .bind(revision + 1)
    .bind(author.unwrap_or(&by))
    .bind(note)
    .bind(rubric)
    .execute(&mut *conn)
    .await?;
    wake(conn).await
}

async fn ack(conn: &mut PgConnection, r: &EditorialRequest) -> Result<bool, ApiError> {
    let stage = match r.action.as_str() {
        "testing" => EditorialState::Testing,
        "reviewing" => EditorialState::Reviewing,
        "publishing" => EditorialState::Publishing,
        _ => return Ok(false),
    };
    let outcome = match r.message_id {
        1.. => Outcome::Sent,
        0 if r.refused => Outcome::Refused,
        0 => Outcome::Unknown,
        _ => return Ok(false),
    };
    let test = stage == EditorialState::Testing;
    let owned: Option<bool> = sqlx::query_scalar(
        "select true from hub.editorial_versions v join hub.editorial_posts p using(id)
        where v.id=$1 and v.revision=$2 and v.state=$3
        and ((p.channel is null and $4) or (not $4 and p.channel=$5)) for update of v",
    )
    .bind(r.id)
    .bind(r.revision)
    .bind(stage)
    .bind(test)
    .bind(r.channel)
    .fetch_optional(&mut *conn)
    .await?;
    if owned.is_none() {
        return Ok(false);
    }
    let message = (r.message_id > 0).then_some(r.message_id);
    if stage == EditorialState::Publishing && outcome == Outcome::Sent {
        keep_poll(conn, r).await?;
    }
    Ok(recovery::settle(conn, r.id, r.revision, (stage, test), outcome, message).await?)
}

/// Запоминает опрос опубликованного поста: по нему потом выходят «Итоги».
async fn keep_poll(conn: &mut PgConnection, r: &EditorialRequest) -> Result<(), sqlx::Error> {
    let rubric: EditorialRubric = sqlx::query_scalar(
        "update hub.editorial_posts set poll_id=$2 where id=$1 returning rubric",
    )
    .bind(r.id)
    .bind(r.poll_id.filter(|id| *id > 0))
    .fetch_one(&mut *conn)
    .await?;
    if rubric.is(EditorialRubric::Thoughts) && r.poll_id.is_none_or(|id| id <= 0) {
        recovery::notice(conn, r.id, r.revision, Loss::Poll, "").await?;
    }
    Ok(())
}

async fn moderate(conn: &mut PgConnection, r: &EditorialRequest) -> Result<bool, ApiError> {
    if r.actor <= 0 || r.message_id <= 0 {
        return Ok(false);
    }
    let Some((state, by, rubric, test, framed)) = sqlx::query_as::<_, (EditorialState, String, EditorialRubric, bool, bool)>(
        "select v.state,v.author,p.rubric,p.channel is null,
        -- у теста слайды стёрты после отправки, но обложка оставлена только ради них
        v.cover is not null and (p.channel is null or cardinality(v.slides)>0)
        from hub.editorial_versions v join hub.editorial_posts p using(id)
        where v.id=$1 and v.revision=$2 and ((p.channel=$3 and v.preview_id=$4
        and p.day=(now() at time zone 'Europe/Moscow')::date) or (p.channel is null and v.message_id=$4)) for update of v",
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
    if matches!(r.action.as_str(), "rewrite" | "reselect")
        && !rubric
            .actions(&snapshot(conn, r.id).await?)
            .contains(&r.action.as_str())
    {
        return Ok(false);
    }
    if r.action == slides::REFRAME && !framed {
        return Ok(false);
    }
    let Some(next) = flow::decision(state, &r.action, &r.note, test) else {
        return Ok(false);
    };
    if r.action == "reselect" && !reselect(conn, r, rubric).await? {
        return Ok(false);
    }
    if r.action == slides::REFRAME {
        slides::reframe(conn, r.id, r.revision).await?;
    } else if next == EditorialState::Queued {
        let author = if r.action == "author" {
            let now = Mascot::from_name(&by).ok_or_else(|| ApiError::invalid("invalid author"))?;
            Some(thoughts::following(now).name())
        } else {
            None
        };
        // человек вмешался: новую версию сам пост без него уже не выпустит
        sqlx::query("update hub.editorial_posts set auto=false where id=$1")
            .bind(r.id)
            .execute(&mut *conn)
            .await?;
        revise(conn, r.id, r.revision, rubric, author, r.note.trim()).await?;
    } else {
        sqlx::query(
            "update hub.editorial_versions set state=$3,cover=case when $3<>'rejected' then cover end,
            slides=case when $3<>'rejected' then slides else '{}' end
            where id=$1 and revision=$2",
        )
        .bind(r.id)
        .bind(r.revision)
        .bind(next)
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
    if next == EditorialState::Approved {
        recovery::pin(conn, r.id, r.revision, true).await?;
        wake(conn).await?
    }
    if next == EditorialState::Rejected {
        recovery::pin(conn, r.id, r.revision, false).await?;
    }
    Ok(true)
}

/// Публикует ожидающий выпуск сразу: то же, что «Опубликовать сейчас» под превью, но из админки.
pub async fn publish(
    db: &PgPool,
    actor: &str,
    rubric: EditorialRubric,
    id: i64,
    revision: i32,
) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let (state, test): (EditorialState, bool) = sqlx::query_as(
        "select v.state,p.channel is null or p.day<>(now() at time zone 'Europe/Moscow')::date
        from hub.editorial_versions v join hub.editorial_posts p using(id)
        where v.id=$1 and v.revision=$2 and p.rubric=$3 for update of v",
    )
    .bind(id)
    .bind(revision)
    .bind(rubric)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::NotFound("edition is not found".into()))?;
    let next = flow::decision(state, "publish", "", test)
        .ok_or_else(|| ApiError::Conflict("edition is not waiting for a decision".into()))?;
    sqlx::query("update hub.editorial_versions set state=$3 where id=$1 and revision=$2")
        .bind(id)
        .bind(revision)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.publish",
        "post",
        &id.to_string(),
        None,
        Some(serde_json::json!({"revision":revision})),
    )
    .await?;
    ready(&mut tx, id, revision).await?;
    tx.commit().await?;
    Ok(())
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

/// Другой набор тайтлов на тот же день. Прежние остаются занятыми за выпуском, поэтому повторно не выпадут.
async fn reselect(
    conn: &mut PgConnection,
    r: &EditorialRequest,
    rubric: EditorialRubric,
) -> Result<bool, ApiError> {
    lock_settings(conn, rubric).await?;
    let day: NaiveDate = sqlx::query_scalar("select day from hub.editorial_posts where id=$1")
        .bind(r.id)
        .fetch_one(&mut *conn)
        .await?;
    let Some(snapshot) = rubric.collect(conn, day, Target::Live(r.channel)).await? else {
        recovery::notice(conn, r.id, r.revision, Loss::Exhausted, "").await?;
        return Ok(false);
    };
    reserve(conn, rubric, r.id, &snapshot.ids).await?;
    sqlx::query("update hub.editorial_posts set facts=$2 where id=$1")
        .bind(r.id)
        .bind(snapshot.facts)
        .execute(conn)
        .await?;
    Ok(true)
}

/// Повторяет сигнал боту: подошёл срок новой попытки или прежний сигнал потерялся. Одно событие разбирает всю очередь.
pub(super) async fn remind(conn: &mut PgConnection, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    let stuck: Option<(i64, i32)> = sqlx::query_as(
        "select id,revision from hub.editorial_versions where state in ('ready','publish_ready')
        and coalesce(retry_at,started_at+interval '2 minutes')<=$1 order by created_at limit 1",
    )
    .bind(now)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((id, revision)) = stuck {
        ready(conn, id, revision).await?;
    }
    Ok(())
}
