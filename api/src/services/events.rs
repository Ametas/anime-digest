//! Запись доменных событий в `hub.outbox`. Конверт собирает SQL-функция `hub.emit_event`
//! (один формат для Rust и для функций БД); вызывать нужно в той же транзакции, что и изменение данных.

use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

/// Топики каталога событий (см. README, «События»).
pub mod topic {
    pub const USER_CREATED: &str = "user.created";
    pub const USER_STARTED_BOT: &str = "user.started_bot";
    pub const USER_BLOCKED_BOT: &str = "user.blocked_bot";
    pub const USER_UNBLOCKED_BOT: &str = "user.unblocked_bot";
    pub const REFERRAL_ATTRIBUTED: &str = "referral.attributed";
    pub const SUBSCRIPTION_ACTIVATED: &str = "subscription.activated";
    pub const SUBSCRIPTION_RENEWED: &str = "subscription.renewed";
    pub const SUBSCRIPTION_CANCELED: &str = "subscription.canceled";
    pub const SUBSCRIPTION_RESUMED: &str = "subscription.resumed";
    pub const SUBSCRIPTION_EXPIRED: &str = "subscription.expired";
    pub const PAYMENT_RECORDED: &str = "payment.recorded";
    pub const PAYMENT_REFUNDED: &str = "payment.refunded";
    pub const DIARY_ENTRY_ADDED: &str = "diary.entry_added";
    pub const DIARY_ENTRY_UPDATED: &str = "diary.entry_updated";
    pub const DIARY_ENTRY_COMPLETED: &str = "diary.entry_completed";
    pub const DIARY_ENTRY_REMOVED: &str = "diary.entry_removed";
    /// Вышла серия с русской озвучкой у тайтла, на который подписан пользователь (адресное событие: `chat_id` в данных).
    pub const DIARY_DUB_RELEASED: &str = "diary.dub_released";
    /// Скоро выйдет (или уже вышла) серия тайтла, на который подписан пользователь (адресное событие: `chat_id` в данных; домен `diary` — стрим бота).
    pub const DIARY_NOTIFY_RELEASE: &str = "diary.notify_release";
    /// Напоминание: тайтл завершён, а пользователь не отреагировал на последнее уведомление.
    pub const DIARY_NOTIFY_REMINDER: &str = "diary.notify_reminder";
    /// Уведомление о дружбе: приглашение принято или другу прислали тайтл (адресное событие: `chat_id` в данных; домен `diary` — стрим бота).
    pub const DIARY_FRIEND_NOTICE: &str = "diary.friend_notice";
    /// Новый сайт в ссылке «где смотрел» ждёт проверки админами (домен `moderation` — стрим бота модерации; без адресата).
    pub const MODERATION_SITE_REVIEW: &str = "moderation.site_review";
    /// Браузер сообщил о новом нарушении CSP сайта (домен `moderation` — стрим бота модерации; без адресата). Только сводка без личных данных.
    pub const MODERATION_CSP_VIOLATION: &str = "moderation.csp_violation";
    /// Сайт просит подтвердить опасное действие в боте хаба (домен `hub`; адресное: `chat_id` в данных).
    pub const HUB_CONFIRM_REQUEST: &str = "hub.confirm_request";
}

pub async fn emit(
    conn: &mut PgConnection,
    topic: &str,
    user_id: Option<i64>,
    data: Value,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar("select hub.emit_event($1, $2, $3)")
        .bind(topic)
        .bind(user_id)
        .bind(data)
        .fetch_one(conn)
        .await
}

/// Запись в `hub.audit_log` (без внешних ключей: журнал живёт дольше пользователей). Вызывать в транзакции действия.
#[allow(clippy::too_many_arguments)]
pub async fn audit(
    conn: &mut PgConnection,
    actor_type: &str,
    actor_id: &str,
    action: &str,
    entity: &str,
    entity_id: &str,
    before: Option<Value>,
    after: Option<Value>,
) -> Result<(), sqlx::Error> {
    let ctx = crate::auth::audit_context();
    sqlx::query(
        "insert into hub.audit_log (actor_type, actor_id, action, entity, entity_id, before_data, after_data, ip, request_id)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(actor_type)
    .bind(actor_id)
    .bind(action)
    .bind(entity)
    .bind(entity_id)
    .bind(before)
    .bind(after)
    .bind(ctx.as_ref().map(|c| c.ip.clone()))
    .bind(ctx.and_then(|c| c.request_id))
    .execute(conn)
    .await
    .map(|_| ())
}
