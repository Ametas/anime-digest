//! Утренний выпуск. Снимок для проверки неизменяем до публикации.
//! Не повторяем отправку вслепую при потере ответа Telegram.
mod alarm;
mod editorial;
mod preparation;
mod recovery;
use crate::{
    error::ApiError,
    services::{
        bots, channel_reaction::Reaction, channel_site::Site, editorial_flow::Outcome, events,
    },
};
use anime_mascots::Mascot;
use chrono::{DateTime, NaiveDate, Utc};
use editorial::render;
use preparation::ready;
pub use preparation::{prepare_one, refresh, run};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;

pub(super) use alarm::{schedule_changed, wake};

/// Метка дайджеста в ссылках: по ней аналитика узнаёт, откуда пришли.
const RUBRIC: &str = "digest";

/// Окно утреннего выпуска в минутах от полуночи по Москве: за двадцать минут до выхода превью, час на одобрение и отправку.
struct Window {
    preview: i32,
    publish: i32,
    close: i32,
}

impl Window {
    fn at(publish_minute: i16) -> Self {
        let publish = i32::from(publish_minute);
        Self {
            preview: publish - 20,
            publish,
            close: publish + 60,
        }
    }
    fn publishing(&self, minute: i32) -> bool {
        (self.publish..self.close).contains(&minute)
    }
}

#[derive(Deserialize, Serialize, ToSchema)]
pub struct DigestSettings {
    pub enabled: bool,
}
#[derive(Serialize, ToSchema, FromRow)]
pub struct DigestStatus {
    pub enabled: bool,
    /// Выходит сам, если превью не отклонили.
    pub auto: bool,
    /// Время выхода, минуты от полуночи по Москве.
    pub publish_minute: i16,
    pub test_state: Option<String>,
    pub test_generated: bool,
    pub test_seconds: Option<i32>,
    pub preview: Option<String>,
    pub daily_state: Option<String>,
}
#[derive(Serialize, Deserialize, ToSchema)]
pub struct DigestTest {
    pub day: Option<NaiveDate>,
    pub author: Option<String>,
}
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DigestPublish {
    /// Автор, если выпуск ещё не собран; пусто — маскот дня.
    pub author: Option<String>,
}
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DigestUpdate {
    /// Написать реплику заново; иначе обновляется только расписание.
    pub rewrite: bool,
}
#[derive(Deserialize, ToSchema)]
pub struct DigestRequest {
    pub action: String,
    pub channel: i64,
    pub id: i64,
    /// Сообщение Telegram; 0 — операция не подтверждена.
    pub message_id: i32,
    /// Telegram точно не выполнил операцию: повтор не создаст дубль.
    #[serde(default)]
    pub refused: bool,
}
#[derive(Serialize, ToSchema)]
pub struct DigestReply {
    pub accepted: bool,
    pub task: Option<DigestTask>,
}
#[derive(Serialize, ToSchema, FromRow)]
pub struct DigestTask {
    pub markdown: Option<String>,
    pub cover_base64: Option<String>,
    pub id: i64,
    pub state: String,
    pub author: String,
    pub caption: String,
    pub date_label: String,
    pub message_id: i32,
}

pub async fn status(db: &PgPool) -> Result<DigestStatus, ApiError> {
    Ok(sqlx::query_as("select enabled,auto,publish_minute, floor(extract(epoch from (coalesce(t.finished_at,now())-t.started_at)))::int test_seconds, t.state test_state,t.caption preview, t.remark is not null test_generated,
 (select state from hub.channel_digest where day=(now() at time zone 'Europe/Moscow')::date and channel is not null) daily_state
 from hub.digest_settings left join lateral
 (select state,caption,remark,started_at,finished_at from hub.channel_digest where channel is null order by id desc limit 1) t on true").fetch_one(db).await?)
}
pub async fn save(db: &PgPool, actor: &str, body: DigestSettings) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let before: bool = sqlx::query_scalar("select enabled from hub.digest_settings for update")
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("update hub.digest_settings set enabled=$1")
        .bind(body.enabled)
        .execute(&mut *tx)
        .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "digest.settings",
        "channel",
        "morning",
        Some(serde_json::json!({"enabled":before})),
        Some(serde_json::json!(body)),
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

#[derive(FromRow, Serialize, Deserialize)]
pub(super) struct Episode {
    /// Нет у строк, отложенных до появления поля.
    #[serde(default)]
    pub(super) title_id: i64,
    /// Оригинальное название: из него часть адреса страницы.
    #[serde(default)]
    orig: String,
    name: String,
    pub(super) episode: f64,
    pub(super) dub: bool,
    pub(super) aired: bool,
    #[serde(default)]
    pub(super) at: Option<DateTime<Utc>>,
    /// Время эфира по Москве, `ЧЧ:ММ`.
    air: Option<String>,
    pub(super) finale: bool,
}
/// Что выходит в этот день по Москве: из этого собирается выпуск и список тайтлов на сайте.
pub(super) async fn schedule(
    db: &mut PgConnection,
    day: NaiveDate,
) -> Result<Vec<Episode>, ApiError> {
    Ok(sqlx::query_as(concat!("with daily as (
 select e.title_id,e.episode,bool_or(e.kind='dub_ru') dub,
 min(e.at) filter(where e.kind='air_jp' and e.precision='exact') air_at
 from catalog.schedule_events e
 where (e.kind='air_jp' or (e.kind='dub_ru' and e.at<=now()))
 and e.at >= $1::date::timestamp at time zone 'Europe/Moscow'
 and e.at < ($1::date+1)::timestamp at time zone 'Europe/Moscow'
 group by e.title_id,e.episode)
 select t.id as title_id,d.air_at as at,coalesce(nullif(t.name_ru,''),t.name_orig) as name,t.name_orig as orig,d.episode::float8 episode,
 (d.dub or exists(select 1 from catalog.schedule_events s where s.title_id=d.title_id and s.episode=d.episode and s.kind='dub_ru' and s.at<=now() and s.at<($1::date+1)::timestamp at time zone 'Europe/Moscow')) dub,
 coalesce(d.air_at<=now(),false) aired,
 to_char(d.air_at at time zone 'Europe/Moscow','HH24:MI') air,
 coalesce(t.episodes_total=d.episode,false) finale
 from daily d join catalog.titles t on t.id=d.title_id where ",visible!("t"),
 " order by d.air_at nulls last,t.id,d.episode"))
 .bind(day).fetch_all(db).await?)
}

pub async fn enqueue(db: &PgPool, actor: &str, body: DigestTest) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let day: NaiveDate =
        sqlx::query_scalar("select coalesce($1::date,(now() at time zone 'Europe/Moscow')::date)")
            .bind(body.day)
            .fetch_one(&mut *tx)
            .await?;
    let by = body
        .author
        .as_deref()
        .unwrap_or_else(|| Mascot::of_day(day).name());
    if Mascot::from_name(by).is_none() {
        return Err(ApiError::invalid("unknown author"));
    }
    sqlx::query(
        "insert into hub.channel_digest(day,author,caption,state) values($1,$2,'','queued')",
    )
    .bind(day)
    .bind(by)
    .execute(&mut *tx)
    .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "digest.test",
        "channel",
        "morning",
        None,
        Some(serde_json::json!(body)),
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Публикует сегодняшний дайджест вне расписания: без одобрения и окна с 9 до 10. На день по-прежнему один выпуск, поэтому вышедший
/// второй раз не публикуем, а собранный или несостоявшийся доводим до канала.
pub async fn publish(
    db: &PgPool,
    actor: &str,
    body: DigestPublish,
    channel: Option<i64>,
) -> Result<(), ApiError> {
    let channel = channel.ok_or_else(|| ApiError::invalid("missing channel"))?;
    let author = body.author.as_deref();
    if author.is_some_and(|a| Mascot::from_name(a).is_none()) {
        return Err(ApiError::invalid("unknown author"));
    }
    let mut tx = db.begin().await?;
    let day: NaiveDate = sqlx::query_scalar("select (now() at time zone 'Europe/Moscow')::date")
        .fetch_one(&mut *tx)
        .await?;
    if schedule(&mut tx, day).await?.is_empty() {
        return Err(ApiError::Conflict("no episodes today".into()));
    }
    // готовое превью уходит как есть, несостоявшийся выпуск собираем заново
    let row: Option<(i64, i64, String)> = sqlx::query_as(
        "insert into hub.channel_digest as d(day,channel,state,author,caption,forced,previous_id)
         values($1,$2,'queued',$3,'',true,
            (select message_id from hub.channel_digest where channel=$2 and day<$1
             and message_id is not null and state<>'rejected' order by day desc limit 1))
         on conflict (day) where channel is not null do update set forced=true,attempts=0,retry_at=null,message_id=null,
            author=case when d.state in ('queued','rejected','expired','failed') then coalesce($4,d.author) else d.author end,
            state=case when d.state in ('ready','waiting','approved') then 'approved'
                when d.state='preparing' then d.state else 'queued' end
         where d.state in ('queued','preparing','ready','waiting','approved','rejected','expired','failed')
            and (d.message_id is null or d.state='rejected')
         returning id,revision,state",
    )
    .bind(day)
    .bind(channel)
    .bind(author.unwrap_or_else(|| Mascot::of_day(day).name()))
    .bind(author)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, revision, state)) = row else {
        // отказ всё равно запер строку, а брошенная транзакция откатывается в фоне: сборка пропустила бы занятый выпуск до следующего сигнала
        tx.rollback().await?;
        return Err(ApiError::Conflict("already published".into()));
    };
    if state == "approved" {
        ready(&mut tx, id, revision).await?;
    }
    events::audit(
        &mut tx,
        "admin",
        actor,
        "digest.publish",
        "channel",
        "morning",
        None,
        Some(serde_json::json!(body)),
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Обновляет сегодняшний вышедший дайджест прямо в канале: расписание сразу, а с `rewrite` ещё и реплику.
pub async fn update(
    db: &PgPool,
    actor: &str,
    body: DigestUpdate,
    channel: Option<i64>,
    site: Option<&str>,
) -> Result<(), ApiError> {
    let app = bots::hub_app(db).await?;
    let site = Site::new(site, app.as_deref(), RUBRIC);
    let mut tx = db.begin().await?;
    let post: Option<Published> = sqlx::query_as(
        "select id,day,revision,author,markdown,remark,reaction from hub.channel_digest
         where channel=$1 and day=(now() at time zone 'Europe/Moscow')::date and state='published' and message_id is not null for update",
    )
    .bind(channel)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(post) = post else {
        return Err(ApiError::Conflict("no published digest today".into()));
    };
    if body.rewrite {
        sqlx::query("update hub.channel_digest set state='queued',attempts=0,retry_at=null,draft_rows=null where id=$1")
            .bind(post.id)
            .execute(&mut *tx)
            .await?;
    } else if !post.reschedule(&mut tx, site).await? {
        return Err(ApiError::Conflict("schedule has not changed".into()));
    }
    // правка уйдёт и ночью, и при выключенном расписании
    sqlx::query("update hub.channel_digest set forced=true where id=$1")
        .bind(post.id)
        .execute(&mut *tx)
        .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "digest.update",
        "channel",
        "morning",
        None,
        Some(serde_json::json!(body)),
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Дайджест, который уже стоит в канале.
#[derive(FromRow)]
struct Published {
    id: i64,
    day: NaiveDate,
    revision: i64,
    author: String,
    markdown: Option<String>,
    remark: Option<String>,
    #[sqlx(json(nullable))]
    reaction: Option<Reaction>,
}

impl Published {
    /// Ставит правку в очередь, если расписание изменилось. Реплика прежняя.
    async fn reschedule(
        &self,
        conn: &mut PgConnection,
        site: Option<Site<'_>>,
    ) -> Result<bool, ApiError> {
        let rows = schedule(conn, self.day).await?;
        let edition = render(
            self.day,
            &self.author,
            &rows,
            self.remark.as_deref(),
            self.reaction.as_ref(),
            site,
        );
        if rows.is_empty()
            || self.markdown.is_none()
            || self.markdown.as_ref() == Some(&edition.markdown)
        {
            return Ok(false);
        }
        sqlx::query("update hub.channel_digest set state='edit_ready',caption=$2,markdown=$3,revision=revision+1 where id=$1")
            .bind(self.id)
            .bind(edition.plain)
            .bind(edition.markdown)
            .execute(&mut *conn)
            .await?;
        ready(conn, self.id, self.revision + 1).await?;
        Ok(true)
    }
}

pub async fn exchange(db: &PgPool, r: DigestRequest) -> Result<DigestReply, ApiError> {
    exchange_at(db, r, chrono::Utc::now()).await
}

/// Время задаёт сервер. Вынесено отдельно для проверки границ окна отправки.
pub async fn exchange_at(
    db: &PgPool,
    r: DigestRequest,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<DigestReply, ApiError> {
    let mut tx = db.begin().await?;
    // Все экземпляры бота забирают задания под одной короткой блокировкой.
    // К моменту сетевого запроса в Telegram транзакция уже завершена.
    let (enabled, day, minute, publish_minute): (bool, NaiveDate, i32, i16) = sqlx::query_as(
        "select enabled, local_now::date,
                (extract(hour from local_now)*60+extract(minute from local_now))::int, publish_minute
         from hub.digest_settings,
              lateral (select $1::timestamptz at time zone 'Europe/Moscow' local_now) t
         for update of digest_settings",
    )
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;

    let window = Window::at(publish_minute);
    let mut task = None;
    let accepted = match r.action.as_str() {
        "poll" => {
            let mut claim = None;
            if r.channel < 0 {
                let open = enabled && minute >= window.preview;
                claim = daily(&mut tx, day, minute, r.channel, open, &window).await?;
            }
            if claim.is_none() {
                claim = sqlx::query_as(
                    "select id, 'testing'::text from hub.channel_digest
                     where state='ready' and channel is null and (retry_at is null or retry_at<=now()) order by id limit 1",
                )
                .fetch_optional(&mut *tx)
                .await?;
            }
            if let Some((id, state)) = claim {
                task=Some(sqlx::query_as(
                    "update hub.channel_digest set state=$2, checked_at=now() where id=$1
                     returning case when state not in ('pinning','unpinning') then replace(encode(cover,'base64'),chr(10),'') end cover_base64,id, state, author, caption, markdown, to_char(day,'DD.MM.YYYY') date_label,
                     coalesce(case when state='unpinning' then previous_id else message_id end,0) message_id"
                ).bind(id).bind(state).fetch_one(&mut *tx).await?);
            }
            true
        }
        "approve" | "reject" => {
            let next = if r.action == "approve" {
                "approved"
            } else {
                "rejected"
            };
            enabled
                && minute < window.close
                && sqlx::query(
                    "update hub.channel_digest set state=$3
                 where id=$1 and channel=$2 and day=$4 and (state='waiting' or (state='approved' and $3='rejected' and (select auto from hub.digest_settings)))",
                )
                .bind(r.id)
                .bind(r.channel)
                .bind(next)
                .bind(day)
                .execute(&mut *tx)
                .await?
                .rows_affected()
                    == 1
        }
        _ => acknowledge(&mut tx, &r).await?,
    };
    // состояние выпуска изменилось, вместе с ним и время следующей проверки
    if accepted && (r.action != "poll" || task.is_some()) {
        wake(&mut tx).await?;
    }
    tx.commit().await?;
    Ok(DigestReply { accepted, task })
}

async fn acknowledge(db: &mut PgConnection, r: &DigestRequest) -> Result<bool, ApiError> {
    let outcome = match r.message_id {
        1.. => Outcome::Sent,
        0 if r.refused => Outcome::Refused,
        0 => Outcome::Unknown,
        _ => return Ok(false),
    };
    recovery::settle(db, r.id, &r.action, Some(r.channel), outcome, r.message_id).await
}

async fn daily(
    db: &mut PgConnection,
    day: NaiveDate,
    minute: i32,
    channel: i64,
    open: bool,
    window: &Window,
) -> Result<Option<(i64, String)>, ApiError> {
    let row: Option<(i64, String, bool)> = sqlx::query_as(
        "select id,state,forced from hub.channel_digest where day=$1 and channel=$2
            and (retry_at is null or retry_at<=now())",
    )
    .bind(day)
    .bind(channel)
    .fetch_optional(db)
    .await?;
    // выпуск вне расписания не ждёт ни окна, ни включённого расписания
    let Some((id, state, forced)) = row.filter(|(_, _, forced)| open || *forced) else {
        return Ok(None);
    };
    let action = match state.as_str() {
        "ready" if minute < window.close => "reviewing",
        "approved" if forced || window.publishing(minute) => "publishing",
        "pin" => "pinning",
        "unpin" => "unpinning",
        "edit_ready" => "editing",
        _ => return Ok(None),
    };
    Ok(Some((id, action.into())))
}
