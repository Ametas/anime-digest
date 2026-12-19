//! Утренний выпуск. Снимок для проверки неизменяем до публикации.
//! Не повторяем отправку вслепую при потере ответа Telegram.
use crate::{error::ApiError, services::events};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;

#[derive(Deserialize, Serialize, ToSchema)]
pub struct DigestSettings {
    pub enabled: bool,
}
#[derive(Serialize, ToSchema, FromRow)]
pub struct DigestStatus {
    pub enabled: bool,
    pub test_state: Option<String>,
    pub preview: Option<String>,
    pub daily_state: Option<String>,
}
#[derive(Serialize, Deserialize, ToSchema)]
pub struct DigestTest {
    pub day: Option<NaiveDate>,
    pub author: Option<String>,
}
#[derive(Deserialize, ToSchema)]
pub struct DigestRequest {
    pub action: String,
    pub channel: i64,
    pub id: i64,
    pub message_id: i32,
}
#[derive(Serialize, ToSchema)]
pub struct DigestReply {
    pub accepted: bool,
    pub task: Option<DigestTask>,
}
#[derive(Serialize, ToSchema, FromRow)]
pub struct DigestTask {
    pub id: i64,
    pub state: String,
    pub author: String,
    pub caption: String,
    pub date_label: String,
    pub message_id: i32,
}

pub async fn status(db: &PgPool) -> Result<DigestStatus, ApiError> {
    Ok(sqlx::query_as("select enabled, t.state test_state,t.caption preview,
 (select state from hub.channel_digest where day=(now() at time zone 'Europe/Moscow')::date and channel is not null) daily_state
 from hub.digest_settings left join lateral
 (select state,caption from hub.channel_digest where channel is null order by id desc limit 1) t on true").fetch_one(db).await?)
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
    tx.commit().await?;
    Ok(())
}

#[derive(FromRow)]
struct Episode {
    name: String,
    episode: f64,
    dub: bool,
    air: Option<String>,
    finale: bool,
}
async fn schedule(db: &mut PgConnection, day: NaiveDate) -> Result<Vec<Episode>, ApiError> {
    Ok(sqlx::query_as(concat!("with daily as (
 select e.title_id,e.episode,bool_or(e.kind='dub_ru') dub,
 min(e.at) filter(where e.kind='air_jp' and e.precision='exact') air_at
 from catalog.schedule_events e
 where (e.kind='air_jp' or (e.kind='dub_ru' and e.at<=now()))
 and e.at >= $1::date::timestamp at time zone 'Europe/Moscow'
 and e.at < ($1::date+1)::timestamp at time zone 'Europe/Moscow'
 group by e.title_id,e.episode)
 select coalesce(nullif(t.name_ru,''),t.name_orig) as name,d.episode::float8 episode,
 (d.dub or exists(select 1 from catalog.schedule_events s where s.title_id=d.title_id and s.episode=d.episode and s.kind='dub_ru' and s.at<=now() and s.at<($1::date+1)::timestamp at time zone 'Europe/Moscow')) dub,
 to_char(d.air_at at time zone 'Europe/Moscow','HH24:MI') air,
 coalesce(t.episodes_total=d.episode,false) finale
 from daily d join catalog.titles t on t.id=d.title_id where ",visible!("t"),
 " order by (d.episode=1 or coalesce(t.episodes_total=d.episode,false)) desc,d.air_at,t.id,d.episode"))
 .bind(day).fetch_all(db).await?)
}

const AUTHORS: [(&str, &str); 4] = [
    ("Ая", "Доброе утро! На какую серию сегодня оставишь вечер?"),
    ("Юки", "Сверила календарь. Вот что в нём на сегодня."),
    ("Кай", "Кофе готов? Тогда проверим, что сегодня выходит."),
    ("Рэй", "Утренний отчёт готов. Расставляй приоритеты."),
];
fn author(day: NaiveDate) -> &'static str {
    AUTHORS[day.num_days_from_ce().rem_euclid(4) as usize].0
}

fn caption(day: NaiveDate, by: &str, rows: &[Episode]) -> String {
    let intro = AUTHORS.iter().find(|a| a.0 == by).map_or("", |a| a.1);
    let mut sections = [
        String::from("🎙 Уже с русской озвучкой"),
        String::from("🕒 Эфир в Японии · озвучка пока не подтверждена"),
    ];
    let footer = format!("\n\nВремя московское · {by}");
    let mut out = format!("Утренний дайджест · {}\n{intro}", day.format("%d.%m.%Y"));
    let mut left = rows.len();
    // Резерв под счётчик и пустые разделы. Telegram считает длину в UTF-16.
    let mut budget = 960usize.saturating_sub(
        out.encode_utf16().count()
            + footer.encode_utf16().count()
            + sections
                .iter()
                .map(|s| s.encode_utf16().count())
                .sum::<usize>(),
    );
    let mut groups = sections
        .iter_mut()
        .enumerate()
        .map(|(i, section)| {
            (
                section,
                rows.iter().filter(move |r| r.dub == (i == 0)).peekable(),
            )
        })
        .collect::<Vec<_>>();
    for (section, items) in &mut groups {
        if items.peek().is_none() {
            section.push_str("\nПока нет данных")
        }
    }
    loop {
        let mut more = false;
        for (section, items) in &mut groups {
            let Some(r) = items.next() else { continue };
            more = true;
            let mut name = r.name.split_whitespace().collect::<Vec<_>>().join(" ");
            if let Some((idx, _)) = name.char_indices().nth(64) {
                name.truncate(idx);
                name.push('…')
            }
            let tag = if r.episode == 1.0 {
                " · премьера"
            } else if r.finale {
                " · финал"
            } else {
                ""
            };
            let time = if r.dub {
                ""
            } else {
                r.air.as_deref().unwrap_or("•")
            };
            let line = format!(
                "\n{} {name} — {}{tag}",
                if r.dub { "•" } else { time },
                r.episode
            );
            let size = line.encode_utf16().count();
            if size <= budget {
                section.push_str(&line);
                budget -= size;
                left -= 1;
            }
        }
        if !more {
            break;
        }
    }
    for s in sections {
        out.push_str("\n\n");
        out.push_str(&s)
    }
    if left > 0 {
        out.push_str(&format!("\n\nЕщё серий в расписании — {left}"))
    }
    out + &footer
}

pub async fn enqueue(db: &PgPool, actor: &str, body: DigestTest) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let day: NaiveDate =
        sqlx::query_scalar("select coalesce($1::date,(now() at time zone 'Europe/Moscow')::date)")
            .bind(body.day)
            .fetch_one(&mut *tx)
            .await?;
    let by = body.author.as_deref().unwrap_or_else(|| author(day));
    if !AUTHORS.iter().any(|a| a.0 == by) {
        return Err(ApiError::invalid("unknown author"));
    }
    let rows = schedule(&mut tx, day).await?;
    sqlx::query(
        "insert into hub.channel_digest(day,author,caption,state) values($1,$2,$3,'queued')",
    )
    .bind(day)
    .bind(by)
    .bind(caption(day, by, &rows))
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
    tx.commit().await?;
    Ok(())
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
    let (enabled, day, minute): (bool, NaiveDate, i32) = sqlx::query_as(
        "select enabled, local_now::date,
                (extract(hour from local_now)*60+extract(minute from local_now))::int
         from hub.digest_settings,
              lateral (select $1::timestamptz at time zone 'Europe/Moscow' local_now) t
         for update of digest_settings",
    )
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;

    let mut task = None;
    let accepted = match r.action.as_str() {
        "poll" => {
            let mut claim = None;
            if enabled && r.channel < 0 && minute >= 520 {
                claim = daily(&mut tx, day, minute, r.channel).await?;
            }
            if claim.is_none() {
                claim = sqlx::query_as(
                    "select id, 'testing'::text from hub.channel_digest
                     where state='queued' order by id limit 1",
                )
                .fetch_optional(&mut *tx)
                .await?;
            }
            if let Some((id, state)) = claim {
                task=Some(sqlx::query_as(
                    "update hub.channel_digest set state=$2, checked_at=now() where id=$1
                     returning id, state, author, caption, to_char(day,'DD.MM.YYYY') date_label,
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
                && minute < 600
                && sqlx::query(
                    "update hub.channel_digest set state=$3
                 where id=$1 and channel=$2 and day=$4 and state='waiting'",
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
    tx.commit().await?;
    Ok(DigestReply { accepted, task })
}

async fn acknowledge(db: &mut PgConnection, r: &DigestRequest) -> Result<bool, ApiError> {
    let next = match r.action.as_str() {
        "testing" => "tested",
        "reviewing" => "waiting",
        "publishing" => "pin",
        "pinning" => "unpin",
        "editing" | "unpinning" => "published",
        _ => return Err(ApiError::invalid("unknown digest action")),
    };
    let result = sqlx::query(
        "update hub.channel_digest
         set state=case when $4<=0 then 'failed'
                        when $3='unpin' and previous_id is null then 'published' else $3 end,
             message_id=case when state='publishing' and $4>0 then $4 else message_id end,
             checked_at=now()
         where id=$1 and state=$2 and (channel=$5 or channel is null)",
    )
    .bind(r.id)
    .bind(&r.action)
    .bind(next)
    .bind(r.message_id)
    .bind(r.channel)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

async fn daily(
    db: &mut PgConnection,
    day: NaiveDate,
    minute: i32,
    channel: i64,
) -> Result<Option<(i64, String)>, ApiError> {
    let row:Option<(i64,String,String,String,bool)>=sqlx::query_as("select id,state,author,caption,checked_at < now()-interval '15 minutes' from hub.channel_digest where day=$1 and channel=$2")
 .bind(day).bind(channel).fetch_optional(&mut *db).await?;
    let Some((id, state, by, old, due)) = row else {
        if minute >= 600 {
            return Ok(None);
        }
        let rows = schedule(db, day).await?;
        if rows.is_empty() {
            return Ok(None);
        }
        let by = author(day);
        let id=sqlx::query_scalar("insert into hub.channel_digest(day,channel,state,author,caption,previous_id)
 values($1,$2,'reviewing',$3,$4,(select message_id from hub.channel_digest where channel=$2 and day<$1 and message_id is not null order by day desc limit 1))
 on conflict do nothing returning id").bind(day).bind(channel).bind(by).bind(caption(day,by,&rows)).fetch_optional(db).await?;
        return Ok(id.map(|id| (id, "reviewing".into())));
    };
    let action = match state.as_str() {
        "approved" if (540..600).contains(&minute) => "publishing",
        "pin" => "pinning",
        "unpin" => "unpinning",
        "published" if due => {
            let rows = schedule(db, day).await?;
            let new = if rows.is_empty() {
                old.clone()
            } else {
                caption(day, &by, &rows)
            };
            sqlx::query("update hub.channel_digest set caption=$2,checked_at=now() where id=$1")
                .bind(id)
                .bind(&new)
                .execute(db)
                .await?;
            if old == new {
                return Ok(None);
            }
            "editing"
        }
        _ => return Ok(None),
    };
    Ok(Some((id, action.into())))
}
