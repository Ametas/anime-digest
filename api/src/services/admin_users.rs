//! Админка: список и поиск пользователей, блокировка и разблокировка с обязательной причиной (причина попадает в `hub.audit_log`).
//! Заблокированному отвечают отказом и боты, и сайт ([`super::users::refuse_blocked`]); сессии сайта при блокировке сбрасываются.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{events, logins};
use crate::{auth::session::SessionStore, error::ApiError};

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UserListQuery {
    /// Поиск: Telegram id точно, имя или @ник по вхождению (регистр не важен). Пусто — все.
    pub q: Option<String>,
    /// `all` (по умолчанию), `pro` (платный тариф, в том числе подарок), `free`, `blocked`.
    pub filter: Option<String>,
    /// Постраничный обход: внутренний id последнего пользователя прошлой страницы (`next_after`).
    pub after: Option<i64>,
    /// 1..=100, по умолчанию 25.
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserListItem {
    pub user_id: i64,
    /// Чем называть человека в остальных ручках админки: Telegram id, а без Telegram — минус `user_id`.
    pub key: i64,
    /// Нет — Telegram не привязан.
    pub telegram_id: Option<i64>,
    pub username: Option<String>,
    pub display_name: Option<String>,
    /// `active`, `blocked` или `deleted` (ждёт удаления).
    pub status: String,
    pub plan_code: String,
    pub plan_name: String,
    pub created_at: DateTime<Utc>,
    pub last_active_at: Option<DateTime<Utc>>,
}

/// Сколько пользователей в каждом фильтре (для счётчиков чипов; не зависит от поиска).
#[derive(Debug, Serialize, ToSchema)]
pub struct UserCounts {
    pub all: i64,
    pub pro: i64,
    pub free: i64,
    pub blocked: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserList {
    pub items: Vec<UserListItem>,
    pub counts: UserCounts,
    /// Значение для `after` следующей страницы; нет — это конец списка.
    pub next_after: Option<i64>,
}

type Row = (
    i64,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    String,
    String,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
);

/// Шаблон для `ilike`: подстрока без служебных символов `%`, `_` и `\`.
fn like_pattern(q: &str) -> String {
    let escaped: String = q
        .chars()
        .flat_map(|c| match c {
            '%' | '_' | '\\' => vec!['\\', c],
            c => vec![c],
        })
        .collect();
    format!("%{escaped}%")
}

pub async fn list(db: &PgPool, q: &UserListQuery) -> Result<UserList, ApiError> {
    let filter = q.filter.as_deref().unwrap_or("all");
    if !["all", "pro", "free", "blocked"].contains(&filter) {
        return Err(ApiError::invalid(
            "filter must be all, pro, free or blocked",
        ));
    }
    let limit = q.limit.unwrap_or(25).clamp(1, 100);
    let text =
        q.q.as_deref()
            .map(|s| s.trim().trim_start_matches('@'))
            .filter(|s| !s.is_empty());
    let exact = text.filter(|s| s.bytes().all(|b| b.is_ascii_digit()));
    let pattern = text.map(like_pattern);
    // План берём через view строго с `where user_id` (правило db/README): боковое соединение даёт по одному обращению на строку.
    let mut rows: Vec<Row> = sqlx::query_as(
        "select u.id, i.external_id, i.username, u.display_name, u.status, pl.plan_code, p.name, u.created_at, u.last_active_at
         from hub.users u
         left join hub.identities i on i.user_id = u.id and i.provider = 'telegram'
         cross join lateral (select plan_code from billing.v_user_plan where user_id = u.id) pl
         join billing.plans p on p.code = pl.plan_code
         where ($2::text is null or i.external_id = $1 or i.username ilike $2 or u.display_name ilike $2)
           and case $3 when 'pro' then pl.plan_code <> 'free' when 'free' then pl.plan_code = 'free'
                       when 'blocked' then u.status = 'blocked' else true end
           and ($4::bigint is null or u.id < $4)
         order by u.id desc
         limit $5",
    )
    .bind(exact)
    .bind(pattern)
    .bind(filter)
    .bind(q.after)
    .bind(limit + 1)
    .fetch_all(db)
    .await?;
    let next_after = (rows.len() as i64 > limit).then(|| rows[limit as usize - 1].0);
    rows.truncate(limit as usize);
    let (all, pro, blocked): (i64, i64, i64) = sqlx::query_as(
        "select count(*), count(*) filter (where pl.plan_code <> 'free'), count(*) filter (where u.status = 'blocked')
         from hub.users u
         left join hub.identities i on i.user_id = u.id and i.provider = 'telegram'
         cross join lateral (select plan_code from billing.v_user_plan where user_id = u.id) pl",
    )
    .fetch_one(db)
    .await?;
    Ok(UserList {
        items: rows
            .into_iter()
            .map(|r| (r.1.as_deref().and_then(|id| id.parse().ok()), r))
            .map(|(telegram_id, r)| UserListItem {
                user_id: r.0,
                key: logins::admin_key(r.0, telegram_id),
                telegram_id,
                username: r.2,
                display_name: r.3,
                status: r.4,
                plan_code: r.5,
                plan_name: r.6,
                created_at: r.7,
                last_active_at: r.8,
            })
            .collect(),
        counts: UserCounts {
            all,
            pro,
            free: all - pro,
            blocked,
        },
        next_after,
    })
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReasonBody {
    /// Причина (1..200 символов): попадает в аудит и в карточку пользователя.
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BlockResult {
    /// Статус после операции: `blocked` или `active`.
    pub status: String,
    /// Операция что-то изменила; повтор на уже заблокированном (или уже обычном) пользователе — `false`.
    pub changed: bool,
}

pub(crate) fn clean_reason(body: &ReasonBody) -> Result<&str, ApiError> {
    let reason = body.reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(ApiError::invalid("reason is required (1..200 characters)"));
    }
    Ok(reason)
}

/// Меняет статус `active` ⇄ `blocked`. Удаляемого (`deleted`) блокировать нельзя. При блокировке сессии сайта пользователя сбрасываются.
async fn set_status(
    db: &PgPool,
    sessions: &SessionStore,
    actor: &str,
    telegram_id: i64,
    body: &ReasonBody,
    block: bool,
) -> Result<BlockResult, ApiError> {
    let reason = clean_reason(body)?;
    let (from, to, action) = if block {
        ("active", "blocked", "user.block")
    } else {
        ("blocked", "active", "user.unblock")
    };
    let mut tx = db.begin().await?;
    let user_id = logins::by_admin_key(&mut *tx, telegram_id).await?;
    let status: String =
        sqlx::query_scalar("select status from hub.users where id = $1 for update")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
    if status == "deleted" {
        return Err(ApiError::Conflict(
            "the account is pending deletion and cannot be changed".into(),
        ));
    }
    if status != from {
        tx.commit().await?;
        return Ok(BlockResult {
            status,
            changed: false,
        });
    }
    sqlx::query("update hub.users set status = $2, updated_at = now() where id = $1")
        .bind(user_id)
        .bind(to)
        .execute(&mut *tx)
        .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        action,
        "user",
        &user_id.to_string(),
        Some(serde_json::json!({ "status": from })),
        Some(serde_json::json!({ "status": to, "telegram_id": telegram_id, "reason": reason })),
    )
    .await?;
    tx.commit().await?;
    if block {
        sessions.revoke_all(user_id).await?;
        sessions.admin_twin().revoke_all(user_id).await?;
    }
    Ok(BlockResult {
        status: to.into(),
        changed: true,
    })
}

pub async fn block(
    db: &PgPool,
    sessions: &SessionStore,
    actor: &str,
    telegram_id: i64,
    body: &ReasonBody,
) -> Result<BlockResult, ApiError> {
    set_status(db, sessions, actor, telegram_id, body, true).await
}

pub async fn unblock(
    db: &PgPool,
    sessions: &SessionStore,
    actor: &str,
    telegram_id: i64,
    body: &ReasonBody,
) -> Result<BlockResult, ApiError> {
    set_status(db, sessions, actor, telegram_id, body, false).await
}

/// Причина и время последней блокировки (для карточки заблокированного пользователя).
pub async fn last_block(
    db: &PgPool,
    user_id: i64,
) -> Result<Option<(String, DateTime<Utc>)>, ApiError> {
    Ok(sqlx::query_as(
        "select coalesce(after_data->>'reason', ''), created_at from hub.audit_log
         where entity = 'user' and entity_id = $1 and action = 'user.block' order by id desc limit 1",
    )
    .bind(user_id.to_string())
    .fetch_optional(db)
    .await?)
}
