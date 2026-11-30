//! Отправка тайтла другу (рекомендация). Текста нет: у получателя три действия — принять, отклонить, проигнорировать.
//! Принятие добавляет тайтл в дневник получателя по обычным правилам дневника (лимит тарифа, дубли, общий предикат видимости каталога: хентай не добавляется).
//! Отправитель не узнаёт, отклонили ли рекомендацию, проигнорировали или у получателя выключен приём: для него всё выглядит одинаково.

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{FEATURE_SHARES, access, emit};
use crate::{
    error::ApiError,
    services::{
        diary::{
            Status,
            entries::{self, CreateEntry, TitleBrief},
        },
        entitlements,
    },
};

/// Сколько ожидающих рекомендаций от одного друга может быть у получателя.
const PENDING_PER_PAIR: i64 = 5;
/// Через сколько суток неотвеченная рекомендация истекает.
pub const EXPIRE_DAYS: i64 = 30;

#[derive(Debug, Serialize, ToSchema)]
pub struct SendResult {
    pub share_id: i64,
    /// `false` — такая рекомендация уже ждёт ответа (повтор безопасен, лимит не тратится).
    pub created: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IncomingShare {
    pub id: i64,
    /// Кто прислал (его alias, иначе имя из хаба).
    pub from_name: String,
    pub title: TitleBrief,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShareAcceptResult {
    pub title_id: i64,
    /// `false` — тайтл уже был в дневнике (запись не изменена).
    pub added: bool,
}

fn share_unavailable() -> ApiError {
    ApiError::Conflict("share_unavailable".into())
}

fn share_not_found() -> ApiError {
    ApiError::NotFound("share not found".into())
}

/// Отправить тайтл другу. Только друзьям; тайтл должен быть виден по общему предикату каталога (хентай и скрытые не отправляются, причина не раскрывается).
pub async fn send(
    db: &PgPool,
    user_id: i64,
    link_id: i64,
    title_id: i64,
) -> Result<SendResult, ApiError> {
    let other = access::require_friend(db, user_id, link_id).await?;
    let visible: bool = sqlx::query_scalar(concat!(
        "select exists (select 1 from catalog.titles t where t.id = $1 and ",
        visible!("t"),
        ")"
    ))
    .bind(title_id)
    .fetch_one(db)
    .await?;
    if !visible {
        return Err(share_unavailable());
    }
    // повтор той же рекомендации идемпотентен и лимит не тратит
    let existing: Option<i64> = sqlx::query_scalar(
        "select id from friends.shares where sender_id = $1 and recipient_id = $2 and title_id = $3 and state = 'pending'",
    )
    .bind(user_id)
    .bind(other)
    .bind(title_id)
    .fetch_optional(db)
    .await?;
    if let Some(share_id) = existing {
        return Ok(SendResult {
            share_id,
            created: false,
        });
    }
    let pending: i64 = sqlx::query_scalar(
        "select count(*) from friends.shares where sender_id = $1 and recipient_id = $2 and state = 'pending'",
    )
    .bind(user_id)
    .bind(other)
    .fetch_one(db)
    .await?;
    if pending >= PENDING_PER_PAIR {
        return Err(ApiError::LimitExceeded {
            feature: "friends.pending_per_friend".into(),
            limit: Some(PENDING_PER_PAIR),
            used: pending,
        });
    }
    // принимает ли получатель: общий выключатель и выключатель по этому другу; отправитель разницы не видит
    let accepts: bool = sqlx::query_scalar(
        "select coalesce((select accept_shares from friends.settings where user_id = $1), true)
            and coalesce((select accept_shares from friends.grants where owner_id = $1 and friend_id = $2), true)",
    )
    .bind(other)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let mut tx = db.begin().await?;
    entitlements::consume_conn(&mut tx, user_id, FEATURE_SHARES, Some(1)).await?;
    let expires = Utc::now() + Duration::days(EXPIRE_DAYS);
    let state = if accepts { "pending" } else { "declined" };
    let share_id: i64 = sqlx::query_scalar(
        "insert into friends.shares (sender_id, recipient_id, title_id, state, expires_at, resolved_at)
         values ($1, $2, $3, $4, $5, case when $4 = 'pending' then null else now() end)
         on conflict (sender_id, recipient_id, title_id) where state = 'pending' do update set sender_id = excluded.sender_id
         returning id",
    )
    .bind(user_id)
    .bind(other)
    .bind(title_id)
    .bind(state)
    .bind(expires)
    .fetch_one(&mut *tx)
    .await?;
    if accepts {
        sqlx::query("insert into friends.notices (user_id, kind, ref_id) values ($1, 'share_received', $2) on conflict do nothing")
            .bind(other)
            .bind(share_id)
            .execute(&mut *tx)
            .await?;
    }
    emit(
        &mut tx,
        "friends.share_sent",
        user_id,
        serde_json::json!({ "share_id": share_id, "title_id": title_id }),
    )
    .await?;
    tx.commit().await?;
    Ok(SendResult {
        share_id,
        created: true,
    })
}

#[derive(FromRow)]
struct IncomingRow {
    id: i64,
    from_name: String,
    created_at: DateTime<Utc>,
    t_id: i64,
    name: String,
    name_orig: String,
    kind: Option<String>,
    year: Option<i32>,
    release_status: String,
    episodes_total: Option<i32>,
    episodes_aired: i32,
    score: Option<f64>,
    poster_url: Option<String>,
}

/// Присланные мне рекомендации, которые ждут ответа (не истёкшие, от текущих друзей, только видимые тайтлы).
pub async fn incoming(db: &PgPool, user_id: i64) -> Result<Vec<IncomingShare>, ApiError> {
    let rows: Vec<IncomingRow> = sqlx::query_as(concat!(
        "select s.id, coalesce(nullif(fs.alias, ''), nullif(u.display_name, ''), 'Без имени') as from_name, s.created_at,
                t.id as t_id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind, extract(year from t.aired_on)::int as year,
                t.release_status, t.episodes_total, t.episodes_aired, t.score::float8 as score, t.poster_url
         from friends.shares s
         join hub.users u on u.id = s.sender_id
         left join friends.settings fs on fs.user_id = s.sender_id
         join catalog.titles t on t.id = s.title_id and ",
        visible!("t"),
        " where s.recipient_id = $1 and s.state = 'pending' and s.expires_at > now()
           and exists (select 1 from friends.links l where l.user_a = least(s.sender_id, s.recipient_id) and l.user_b = greatest(s.sender_id, s.recipient_id))
         order by s.created_at desc, s.id desc limit 50"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| IncomingShare {
            id: r.id,
            from_name: r.from_name,
            created_at: r.created_at,
            title: TitleBrief {
                id: r.t_id,
                name: r.name,
                name_orig: r.name_orig,
                kind: r.kind,
                year: r.year,
                release_status: r.release_status,
                episodes_total: r.episodes_total,
                episodes_aired: r.episodes_aired,
                score: r.score,
                poster_url: r.poster_url,
                sources: Vec::new(),
                franchise_id: None,
            },
        })
        .collect())
}

#[derive(FromRow)]
struct Pending {
    title_id: i64,
}

/// Ожидающая рекомендация этому получателю (не истёкшая); иначе единый `404`.
async fn pending_for(db: &PgPool, user_id: i64, share_id: i64) -> Result<Pending, ApiError> {
    sqlx::query_as(
        "select title_id from friends.shares where id = $1 and recipient_id = $2 and state = 'pending' and expires_at > now()",
    )
    .bind(share_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(share_not_found)
}

/// Принять: тайтл добавляется в дневник («в планах») по обычным правилам (лимит тарифа, дубли, видимость). Отказ дневника оставляет рекомендацию ожидающей.
pub async fn accept(
    db: &PgPool,
    user_id: i64,
    share_id: i64,
) -> Result<ShareAcceptResult, ApiError> {
    // повторное нажатие после принятия — идемпотентный успех
    let done: Option<i64> = sqlx::query_scalar(
        "select title_id from friends.shares where id = $1 and recipient_id = $2 and state = 'accepted'",
    )
    .bind(share_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    if let Some(title_id) = done {
        return Ok(ShareAcceptResult {
            title_id,
            added: false,
        });
    }
    let p = pending_for(db, user_id, share_id).await?;
    let res = entries::create_with(
        db,
        user_id,
        CreateEntry {
            title_id: p.title_id,
            status: Some(Status::Planned),
            progress: None,
            rating: None,
            note: None,
        },
        None,
    )
    .await
    .map_err(|e| match e {
        // тайтл перестал быть видимым (например, стал хентаем): рекомендация недоступна, причина не раскрывается
        ApiError::NotFound(_) => share_unavailable(),
        other => other,
    })?;
    let mut tx = db.begin().await?;
    let n = sqlx::query("update friends.shares set state = 'accepted', resolved_at = now() where id = $1 and state = 'pending'")
        .bind(share_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n > 0 {
        emit(
            &mut tx,
            "friends.share_accepted",
            user_id,
            serde_json::json!({ "share_id": share_id }),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(ShareAcceptResult {
        title_id: p.title_id,
        added: res.created,
    })
}

/// Отклонить (идемпотентно для уже закрытых моих рекомендаций; чужая и несуществующая — `404`). Отправителя не уведомляют.
pub async fn decline(db: &PgPool, user_id: i64, share_id: i64) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let n = sqlx::query("update friends.shares set state = 'declined', resolved_at = now() where id = $1 and recipient_id = $2 and state = 'pending'")
        .bind(share_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n > 0 {
        emit(
            &mut tx,
            "friends.share_declined",
            user_id,
            serde_json::json!({ "share_id": share_id }),
        )
        .await?;
        tx.commit().await?;
        return Ok(());
    }
    let mine: bool = sqlx::query_scalar(
        "select exists (select 1 from friends.shares where id = $1 and recipient_id = $2)",
    )
    .bind(share_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if mine { Ok(()) } else { Err(share_not_found()) }
}

/// Истечение неотвеченных рекомендаций (воркер). Возвращает число закрытых.
pub async fn expire_due(db: &PgPool) -> Result<u64, ApiError> {
    Ok(sqlx::query("update friends.shares set state = 'expired', resolved_at = now() where state = 'pending' and expires_at <= now()")
        .execute(db)
        .await?
        .rows_affected())
}
