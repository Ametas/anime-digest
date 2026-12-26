//! Друзья (docs/friends-design.md): связи между пользователями экосистемы по подтверждаемому приглашению, блокировка, уровни видимости дневника,
//! отправка тайтла другу. Бот и сайт только спрашивают этот слой: правила доступа живут здесь, в одном месте ([`access`]).
//!
//! Наружу друг виден только как `link_id` (идентификатор связи) и имя (alias, который человек задал сам, иначе имя из хаба). Telegram-идентификаторов,
//! никнеймов и сведений о ботах в ответах и событиях нет. Все причины «нет такого друга» (чужая связь, удалён, заблокирован) неразличимы.

/// Как человек называется у друга: alias, который он задал сам, иначе имя из Telegram (`hub.users.display_name`), иначе «Без имени».
/// Никнейм не показывается (см. docs/friends-design.md). Единственное место этого правила: все запросы друзей берут имя отсюда.
macro_rules! person_name {
    ($alias:literal, $display:literal) => {
        concat!(
            "coalesce(nullif(",
            $alias,
            ", ''), nullif(",
            $display,
            ", ''), 'Без имени')"
        )
    };
}

/// Какой уровень видимости действует: личная настройка для друга (`friends.grants.level`), иначе общий уровень владельца
/// (`friends.settings.default_level`), иначе `none`. Единственное место этого правила: личная настройка всегда выше общей.
macro_rules! effective_level {
    ($grant:literal, $settings:literal) => {
        concat!("coalesce(", $grant, ", ", $settings, ", 'none')")
    };
}

pub mod access;
pub mod blocks;
pub mod feed;
pub mod invites;
pub mod links;
pub mod names;
pub mod notices;
pub mod profile;
pub mod profile_settings;
pub mod settings;
pub mod shares;
pub mod view;

use crate::{
    error::ApiError,
    services::{entitlements, events},
};
use serde_json::{Value, json};
use sqlx::PgConnection;

/// Лимит числа друзей (тариф; счётчик без периода).
pub const FEATURE_FRIENDS: &str = "friends.max_friends";
/// Приглашений в сутки (тариф).
pub const FEATURE_INVITES: &str = "friends.invites_day";
/// Отправок тайтла в сутки (тариф).
pub const FEATURE_SHARES: &str = "friends.shares_day";

/// Единый ответ «нет такого друга»: чужая связь, удалённая, заблокированная и несуществующая неразличимы.
pub fn friend_not_found() -> ApiError {
    ApiError::NotFound("friend not found".into())
}

/// Единый ответ для любой причины, по которой приглашение не сработало.
pub fn invite_invalid() -> ApiError {
    ApiError::NotFound("invite_invalid".into())
}

/// Событие в outbox в транзакции изменения. В данных только идентификаторы и уровни, не содержимое дневников и не имена.
pub(crate) async fn emit(
    tx: &mut PgConnection,
    topic: &str,
    user_id: i64,
    data: Value,
) -> Result<(), ApiError> {
    events::emit(tx, topic, Some(user_id), data)
        .await
        .map_err(|e| ApiError::internal(anyhow::Error::from(e)))?;
    Ok(())
}

/// Занять место друга у пользователя (лимит тарифа); `LimitExceeded` — лимит исчерпан.
pub(crate) async fn take_friend_slot(tx: &mut PgConnection, user_id: i64) -> Result<(), ApiError> {
    entitlements::consume_conn(tx, user_id, FEATURE_FRIENDS, Some(1)).await?;
    Ok(())
}

pub(crate) async fn free_friend_slot(tx: &mut PgConnection, user_id: i64) -> Result<(), ApiError> {
    entitlements::release_conn(tx, user_id, FEATURE_FRIENDS, 1).await
}

/// Разорвать связь двух пользователей: связь, уровни доступа в обе стороны, ожидающие отправки и неотправленные уведомления между ними,
/// место в лимите у обоих. Возвращает `true`, если связь была. Вызывающий открывает транзакцию и пишет события.
pub(crate) async fn sever(tx: &mut PgConnection, a: i64, b: i64) -> Result<bool, ApiError> {
    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
    let removed = sqlx::query("delete from friends.links where user_a = $1 and user_b = $2")
        .bind(lo)
        .bind(hi)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    sqlx::query(
        "delete from friends.grants where (owner_id = $1 and friend_id = $2) or (owner_id = $2 and friend_id = $1)",
    )
    .bind(a)
    .bind(b)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "update friends.shares set state = 'withdrawn', resolved_at = now()
         where state = 'pending' and ((sender_id = $1 and recipient_id = $2) or (sender_id = $2 and recipient_id = $1))",
    )
    .bind(a)
    .bind(b)
    .execute(&mut *tx)
    .await?;
    // неотправленные уведомления о рекомендациях между ними гасим
    sqlx::query(
        "update friends.notices n set state = 'skipped', skip_reason = 'unfriended'
         where n.state = 'pending' and n.kind = 'share_received'
           and exists (select 1 from friends.shares s where s.id = n.ref_id
                       and ((s.sender_id = $1 and s.recipient_id = $2) or (s.sender_id = $2 and s.recipient_id = $1)))",
    )
    .bind(a)
    .bind(b)
    .execute(&mut *tx)
    .await?;
    if removed > 0 {
        free_friend_slot(tx, a).await?;
        free_friend_slot(tx, b).await?;
    }
    Ok(removed > 0)
}

pub(crate) fn link_event(link_id: i64) -> Value {
    json!({ "link_id": link_id })
}
