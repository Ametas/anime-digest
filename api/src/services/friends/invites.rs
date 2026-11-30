//! Приглашения в друзья. Код — 16 знаков `a-z2-7` (80 бит), в БД только sha256; код возвращается один раз при создании.
//! Принятие осознанное (предпросмотр → подтверждение), в одной транзакции под блокировкой строки приглашения. Любая причина отказа
//! (нет кода, истёк, отозван, исчерпан, блокировка, своё приглашение, лимит друзей у пригласившего) — один и тот же ответ `invite_invalid`.
//! Попытки ввода кода ограничены (перебор): 10 в минуту и 50 в сутки на пользователя.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{FEATURE_INVITES, emit, invite_invalid, link_event, take_friend_slot};
use crate::{error::ApiError, services::entitlements, state::AppState};

const DEFAULT_DAYS: i32 = 7;
const MAX_DAYS: i32 = 30;
const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
const ATTEMPTS_PER_MINUTE: i64 = 10;
const ATTEMPTS_PER_DAY: i64 = 50;

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInvite {
    /// Срок действия, суток: 1..30 (по умолчанию 7).
    pub days: Option<i32>,
    /// Сколько человек может воспользоваться: 1..10 (по умолчанию 1).
    pub max_uses: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InviteCreated {
    pub id: i64,
    /// Код приглашения: показывается только сейчас. В ссылке `…?start=inv_<код>`.
    pub code: String,
    pub expires_at: DateTime<Utc>,
    pub max_uses: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InviteItem {
    pub id: i64,
    pub expires_at: DateTime<Utc>,
    pub max_uses: i32,
    pub uses: i32,
    /// Приглашение ещё можно принять (не отозвано, не истекло, есть свободные использования).
    pub active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CodeBody {
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InvitePreview {
    /// Кто приглашает (его alias, иначе имя из хаба).
    pub inviter_name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AcceptResult {
    pub link_id: i64,
    /// `false` — вы уже были друзьями, ничего не изменилось.
    pub created: bool,
}

/// Новый код: 10 случайных байт из двух UUIDv4 (в байтах 10..15 UUIDv4 нет фиксированных битов), 16 знаков base32.
fn new_code() -> String {
    let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
    let mut bytes = [0u8; 10];
    bytes[..5].copy_from_slice(&a.as_bytes()[10..15]);
    bytes[5..].copy_from_slice(&b.as_bytes()[10..15]);
    let mut out = String::with_capacity(16);
    let mut buf: u32 = 0;
    let mut bits = 0;
    for byte in bytes {
        buf = (buf << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buf >> bits) & 31) as usize] as char);
        }
    }
    out
}

/// Хеш кода или `None`, если запись не похожа на код (длина и алфавит): такой ввод всё равно считается попыткой.
fn hash_code(input: &str) -> Option<String> {
    let norm = input.trim().to_ascii_lowercase();
    if norm.len() != 16 || !norm.bytes().all(|b| ALPHABET.contains(&b)) {
        return None;
    }
    Some(
        Sha256::digest(norm.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

/// Учесть попытку ввода кода; сверх лимита — `429`.
async fn take_attempt(state: &AppState, user_id: i64) -> Result<(), ApiError> {
    const SCRIPT: &str = "local n = redis.call('INCR', KEYS[1])
        if n == 1 then redis.call('EXPIRE', KEYS[1], tonumber(ARGV[1])) end
        return {n, redis.call('TTL', KEYS[1])}";
    let mut conn = state.redis.clone();
    for (suffix, window, limit) in [
        ("m", 60, ATTEMPTS_PER_MINUTE),
        ("d", 86_400, ATTEMPTS_PER_DAY),
    ] {
        let key = format!("{}friendcode:{suffix}:{user_id}", state.config.rate.prefix);
        let res: Result<(i64, i64), _> = redis::Script::new(SCRIPT)
            .key(&key)
            .arg(window)
            .invoke_async(&mut conn)
            .await;
        if let Ok((n, ttl)) = res
            && n > limit
        {
            return Err(ApiError::RateLimited {
                retry_after_secs: ttl.max(1) as u64,
            });
        }
    }
    Ok(())
}

/// Создать приглашение. Лимит приглашений в сутки — тариф.
pub async fn create(
    db: &PgPool,
    user_id: i64,
    req: CreateInvite,
) -> Result<InviteCreated, ApiError> {
    let days = req.days.unwrap_or(DEFAULT_DAYS);
    let max_uses = req.max_uses.unwrap_or(1);
    if !(1..=MAX_DAYS).contains(&days) || !(1..=10).contains(&max_uses) {
        return Err(ApiError::invalid("days must be 1..30 and max_uses 1..10"));
    }
    let code = new_code();
    let hash = hash_code(&code).expect("generated code is valid");
    let expires_at = Utc::now() + Duration::days(i64::from(days));
    let mut tx = db.begin().await?;
    entitlements::consume_conn(&mut tx, user_id, FEATURE_INVITES, Some(1)).await?;
    let id: i64 = sqlx::query_scalar(
        "insert into friends.invites (owner_id, code_hash, expires_at, max_uses) values ($1, $2, $3, $4) returning id",
    )
    .bind(user_id)
    .bind(&hash)
    .bind(expires_at)
    .bind(max_uses)
    .fetch_one(&mut *tx)
    .await?;
    emit(
        &mut tx,
        "friends.invite_created",
        user_id,
        serde_json::json!({ "invite_id": id }),
    )
    .await?;
    tx.commit().await?;
    Ok(InviteCreated {
        id,
        code,
        expires_at,
        max_uses,
    })
}

#[derive(FromRow)]
struct InviteRow {
    id: i64,
    expires_at: DateTime<Utc>,
    max_uses: i32,
    uses: i32,
    revoked_at: Option<DateTime<Utc>>,
}

/// Мои приглашения (без кодов): активные и недавние.
pub async fn list(db: &PgPool, user_id: i64) -> Result<Vec<InviteItem>, ApiError> {
    let rows: Vec<InviteRow> = sqlx::query_as(
        "select id, expires_at, max_uses, uses, revoked_at from friends.invites where owner_id = $1 order by created_at desc, id desc limit 50",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let now = Utc::now();
    Ok(rows
        .into_iter()
        .map(|r| InviteItem {
            id: r.id,
            expires_at: r.expires_at,
            max_uses: r.max_uses,
            uses: r.uses,
            active: r.revoked_at.is_none() && r.expires_at > now && r.uses < r.max_uses,
        })
        .collect())
}

/// Отозвать приглашение (идемпотентно; чужой или несуществующий id — тоже успех, ничего не раскрывая).
pub async fn revoke(db: &PgPool, user_id: i64, invite_id: i64) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let n = sqlx::query("update friends.invites set revoked_at = now() where id = $1 and owner_id = $2 and revoked_at is null")
        .bind(invite_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n > 0 {
        emit(
            &mut tx,
            "friends.invite_revoked",
            user_id,
            serde_json::json!({ "invite_id": invite_id }),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

struct Found {
    id: i64,
    owner: i64,
    name: String,
}

/// Найти действующее приглашение для `user_id`; все причины отказа неразличимы. `lock` — взять строку под `for update` (принятие).
async fn find(
    tx: &mut sqlx::PgConnection,
    user_id: i64,
    hash: Option<&str>,
    lock: bool,
) -> Result<Found, ApiError> {
    let Some(hash) = hash else {
        return Err(invite_invalid());
    };
    let sql = if lock {
        "select i.id, i.owner_id, coalesce(nullif(s.alias, ''), nullif(u.display_name, ''), 'Без имени')
         from friends.invites i join hub.users u on u.id = i.owner_id and u.status = 'active'
         left join friends.settings s on s.user_id = i.owner_id
         where i.code_hash = $1 and i.revoked_at is null and i.expires_at > now() and i.owner_id <> $2
           and (i.uses < i.max_uses or exists (select 1 from friends.invite_uses iu where iu.invite_id = i.id and iu.user_id = $2))
           and not exists (select 1 from friends.blocks b where (b.blocker_id = i.owner_id and b.blocked_id = $2) or (b.blocker_id = $2 and b.blocked_id = i.owner_id))
         for update of i"
    } else {
        "select i.id, i.owner_id, coalesce(nullif(s.alias, ''), nullif(u.display_name, ''), 'Без имени')
         from friends.invites i join hub.users u on u.id = i.owner_id and u.status = 'active'
         left join friends.settings s on s.user_id = i.owner_id
         where i.code_hash = $1 and i.revoked_at is null and i.expires_at > now() and i.owner_id <> $2
           and (i.uses < i.max_uses or exists (select 1 from friends.invite_uses iu where iu.invite_id = i.id and iu.user_id = $2))
           and not exists (select 1 from friends.blocks b where (b.blocker_id = i.owner_id and b.blocked_id = $2) or (b.blocker_id = $2 and b.blocked_id = i.owner_id))"
    };
    let row: Option<(i64, i64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_string()))
        .bind(hash)
        .bind(user_id)
        .fetch_optional(tx)
        .await?;
    row.map(|(id, owner, name)| Found { id, owner, name })
        .ok_or_else(invite_invalid)
}

/// Предпросмотр: кто приглашает. Ничего не меняет, но считается попыткой (перебор).
pub async fn preview(
    state: &AppState,
    user_id: i64,
    req: CodeBody,
) -> Result<InvitePreview, ApiError> {
    take_attempt(state, user_id).await?;
    let mut conn = state.db.acquire().await?;
    let f = find(&mut conn, user_id, hash_code(&req.code).as_deref(), false).await?;
    Ok(InvitePreview {
        inviter_name: f.name,
    })
}

/// Принять приглашение: осознанное действие человека. Если вы уже друзья — идемпотентный успех без расхода использования.
pub async fn accept(
    state: &AppState,
    user_id: i64,
    req: CodeBody,
) -> Result<AcceptResult, ApiError> {
    take_attempt(state, user_id).await?;
    let mut tx = state.db.begin().await?;
    let f = find(&mut tx, user_id, hash_code(&req.code).as_deref(), true).await?;
    let (lo, hi) = if user_id < f.owner {
        (user_id, f.owner)
    } else {
        (f.owner, user_id)
    };
    // одна пара — одна очередь: встречные и повторные принятия не гоняются друг с другом
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('friends:' || $1::text || ':' || $2::text, 0))")
        .bind(lo)
        .bind(hi)
        .execute(&mut *tx)
        .await?;
    let existing: Option<i64> =
        sqlx::query_scalar("select id from friends.links where user_a = $1 and user_b = $2")
            .bind(lo)
            .bind(hi)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(link_id) = existing {
        return Ok(AcceptResult {
            link_id,
            created: false,
        });
    }
    // тот, кто уже пользовался этим кодом и перестал быть другом, тем же кодом заново не возвращается
    let used: bool = sqlx::query_scalar(
        "select exists (select 1 from friends.invite_uses where invite_id = $1 and user_id = $2)",
    )
    .bind(f.id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    if used {
        return Err(invite_invalid());
    }
    // место у принимающего: понятный отказ; у пригласившего: неотличимо от «приглашение недействительно»
    // места списываются в порядке возрастания id: параллельные принятия разных пар не ждут друг друга по кругу
    for id in [lo, hi] {
        take_friend_slot(&mut tx, id).await.map_err(|e| match e {
            ApiError::LimitExceeded { .. } | ApiError::FeatureDisabled { .. } if id == f.owner => {
                invite_invalid()
            }
            other => other,
        })?;
    }
    let link_id: i64 = sqlx::query_scalar(
        "insert into friends.links (user_a, user_b) values ($1, $2) on conflict (user_a, user_b) do update set user_a = excluded.user_a returning id",
    )
    .bind(lo)
    .bind(hi)
    .fetch_one(&mut *tx)
    .await?;
    for (owner, friend) in [(user_id, f.owner), (f.owner, user_id)] {
        sqlx::query("insert into friends.grants (owner_id, friend_id) values ($1, $2) on conflict do nothing")
            .bind(owner)
            .bind(friend)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("insert into friends.invite_uses (invite_id, user_id) values ($1, $2) on conflict do nothing")
        .bind(f.id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update friends.invites set uses = uses + 1 where id = $1")
        .bind(f.id)
        .execute(&mut *tx)
        .await?;
    // уведомление пригласившему (идемпотентно по приглашению и принявшему: ref — id связи)
    sqlx::query("insert into friends.notices (user_id, kind, ref_id) values ($1, 'invite_accepted', $2) on conflict do nothing")
        .bind(f.owner)
        .bind(link_id)
        .execute(&mut *tx)
        .await?;
    emit(
        &mut tx,
        "friends.link_created",
        user_id,
        link_event(link_id),
    )
    .await?;
    tx.commit().await?;
    Ok(AcceptResult {
        link_id,
        created: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_16_chars_unique_and_hash_stably() {
        let a = new_code();
        assert_eq!(a.len(), 16);
        assert!(a.bytes().all(|b| ALPHABET.contains(&b)));
        assert_ne!(a, new_code());
        assert_eq!(hash_code(&a), hash_code(&a.to_uppercase()));
        assert_eq!(hash_code(&a).unwrap().len(), 64);
    }

    #[test]
    fn malformed_codes_have_no_hash() {
        for bad in [
            "",
            "short",
            "abcdefghijklmnopq", // 17 знаков
            "abcdefghijklmno",   // 15 знаков
            "abcdefghijklmn!!",
            "0189abcdefghijkl",
        ] {
            assert!(hash_code(bad).is_none(), "{bad}");
        }
    }
}
