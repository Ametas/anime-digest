//! Уведомления о выходе серий (схема `notify`, см. `docs/notify-design.md`).
//!
//! Сервисный слой: подписка на тайтл, время уведомления (тариф), реакция на уведомление. Расписание, постановка в очередь, отправка, жизненный цикл
//! подписки и напоминание — в воркере ([`crate::jobs::notify`]). Бот и сайт только спрашивают этот слой: правил в них нет.
//!
//! У манги та же подписка сообщает о вышедших главах (`docs/manga/chapters.md`): время «за N минут» к ней не относится, глава уже вышла.
//!
//! Подписка не требует записи в дневнике и доступна, пока тайтл не завершён (`release_status <> released`). Завершённый тайтл воркер снимает с суточной выборки сам,
//! но запись остаётся (`finishing` → `done`), чтобы напомнить, если человек не отреагировал на последнее уведомление.

pub mod lead;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    catalog::{
        brief::{TitleBrief, TitleBriefRow},
        language,
    },
    catalog::{chapters, visibility},
    diary::dub,
    entitlements,
    providers::ProvidersConfig,
};
use crate::error::ApiError;

/// Лимит числа активных подписок (тариф).
pub const FEATURE_SUBSCRIPTIONS: &str = "diary.notify_subscriptions";
/// Право выбирать момент уведомления (Pro).
pub const FEATURE_CUSTOM_LEAD: &str = "diary.notify_custom_lead";
/// За сколько минут до выхода шлём, если пользователь не выбрал другое или его тариф этого не позволяет.
pub const DEFAULT_LEAD_MINUTES: i32 = 15;

/// Подписка на тайтл (в списке).
#[derive(Debug, Serialize, ToSchema)]
pub struct Subscription {
    pub title: TitleBrief,
    /// `active`, `finishing` (тайтл завершён, ждём реакцию) — отменённые и закрытые в списке не показываются.
    pub state: String,
    /// В уведомление добавляется абзац о русской озвучке, если её время известно.
    pub with_dub: bool,
    pub subscribed_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Subscriptions {
    pub items: Vec<Subscription>,
    /// Предел активных подписок по тарифу; пусто — без предела.
    pub limit: Option<i64>,
    pub used: i64,
    pub remaining: Option<i64>,
}

/// Можно ли боту дневника написать пользователю: уведомления приходят только тем, кто открывал бота и не блокировал его.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BotReach {
    /// Пользователь писал боту дневника, блокировки нет: уведомление дойдёт.
    Ok,
    /// Telegram не привязан: человек вошёл на сайт через другой сервис, и бот, открытый сейчас, завёл бы ему второй дневник.
    NotLinked,
    /// Бот дневника ещё ни разу не видел пользователя (например, он вошёл на сайт, но бота не открывал).
    NeverStarted,
    /// Пользователь заблокировал бота.
    Blocked,
    /// Пользователь вышел из чата с ботом.
    Left,
}

impl BotReach {
    fn from_status(status: Option<&str>) -> Self {
        match status {
            Some("active") => Self::Ok,
            Some("blocked") => Self::Blocked,
            Some("left") => Self::Left,
            _ => Self::NeverStarted,
        }
    }
}

/// Настройки времени уведомления пользователя.
#[derive(Debug, Serialize, ToSchema)]
pub struct NotifySettings {
    /// Дойдёт ли уведомление: по состоянию пользователя у бота дневника (`hub.user_bots`). Сайт показывает плашку «Откройте бота», если не `ok`.
    pub bot_reachable: BotReach,
    /// За сколько минут до выхода серии придёт уведомление сейчас (0 — в момент выхода).
    pub lead_minutes: i32,
    /// Тариф позволяет выбирать время (Pro). У остальных всегда `default_lead_minutes`.
    pub custom_lead_allowed: bool,
    pub default_lead_minutes: i32,
    /// Наибольшее допустимое значение (минуты).
    pub max_lead_minutes: i32,
}

/// Состояние уведомлений по тайтлу: что показать в подменю тайтла.
#[derive(Debug, Serialize, ToSchema)]
pub struct TitleNotify {
    pub title_id: i64,
    /// Подписаться можно: тайтл виден и не завершён.
    pub available: bool,
    /// Почему нельзя: `finished` (тайтл завершён), `no_chapters` (манга: официальных глав на английском не знаем, уведомлять было бы не о чем) или `not_found`.
    pub unavailable_reason: Option<String>,
    pub subscribed: bool,
    pub with_dub: bool,
    /// Абзац об озвучке можно включить: функция включена и AniLiberty знает тайтл.
    pub dub_available: bool,
    /// Подписка на сам выход русской озвучки (отдельная, по факту выхода серии).
    pub dub_subscribed: bool,
    pub settings: NotifySettings,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutSubscription {
    /// Добавлять в уведомление абзац об озвучке (если время известно); отсутствует — не менять.
    pub with_dub: Option<bool>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutNotifySettings {
    /// Время текстом: «3ч», «1ч34м», «час 25», «1 час 25 минут», «45 минут», «0» — в момент выхода. Разбор делает API.
    pub lead: Option<String>,
    /// То же числом минут (0..=180). Нужно ровно одно из полей `lead` и `lead_minutes`.
    pub lead_minutes: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AckAction {
    /// Нажал «Перейти в дневник».
    Open,
    /// Нажал «Отписаться».
    Unsubscribe,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AckRequest {
    pub action: AckAction,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AckResult {
    pub title_id: i64,
    /// Подписка снята этим вызовом (или уже была снята).
    pub unsubscribed: bool,
}

async fn custom_lead_allowed(db: &PgPool, user_id: i64) -> Result<bool, ApiError> {
    Ok(entitlements::feature(db, user_id, FEATURE_CUSTOM_LEAD)
        .await?
        .is_some_and(|f| f.enabled))
}

/// Время уведомления пользователя с учётом тарифа (то же правило применяет воркер при постановке уведомления в очередь).
pub async fn effective_lead(db: &PgPool, user_id: i64) -> Result<i32, ApiError> {
    if !custom_lead_allowed(db, user_id).await? {
        return Ok(DEFAULT_LEAD_MINUTES);
    }
    let v: Option<Option<i32>> =
        sqlx::query_scalar("select lead_minutes from notify.settings where user_id = $1")
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    Ok(v.flatten().unwrap_or(DEFAULT_LEAD_MINUTES))
}

/// Состояние пользователя у бота дневника — то же, что читает воркер при доставке.
pub async fn bot_reach(db: &PgPool, user_id: i64) -> Result<BotReach, ApiError> {
    let (linked, status): (bool, Option<String>) = sqlx::query_as(
        "select exists(select 1 from hub.identities where user_id = $1 and provider = 'telegram'),
                (select status from hub.user_bots where user_id = $1 and bot_code = 'diary')",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    Ok(if linked {
        BotReach::from_status(status.as_deref())
    } else {
        BotReach::NotLinked
    })
}

pub async fn settings(db: &PgPool, user_id: i64) -> Result<NotifySettings, ApiError> {
    Ok(NotifySettings {
        bot_reachable: bot_reach(db, user_id).await?,
        lead_minutes: effective_lead(db, user_id).await?,
        custom_lead_allowed: custom_lead_allowed(db, user_id).await?,
        default_lead_minutes: DEFAULT_LEAD_MINUTES,
        max_lead_minutes: lead::MAX_LEAD_MINUTES,
    })
}

/// Сменить время уведомления. Только тариф с фичей `diary.notify_custom_lead`; иначе `feature_disabled`.
pub async fn put_settings(
    db: &PgPool,
    user_id: i64,
    req: PutNotifySettings,
) -> Result<NotifySettings, ApiError> {
    let minutes = match (req.lead.as_deref(), req.lead_minutes) {
        (Some(text), None) => lead::parse_lead(text)?,
        (None, Some(n)) if (0..=lead::MAX_LEAD_MINUTES).contains(&n) => n,
        (None, Some(_)) => {
            return Err(ApiError::invalid(format!(
                "lead_minutes must be between 0 and {}",
                lead::MAX_LEAD_MINUTES
            )));
        }
        _ => {
            return Err(ApiError::invalid(
                "send exactly one of lead and lead_minutes",
            ));
        }
    };
    if !custom_lead_allowed(db, user_id).await? {
        return Err(ApiError::FeatureDisabled {
            feature: FEATURE_CUSTOM_LEAD.into(),
        });
    }
    sqlx::query(
        "insert into notify.settings (user_id, lead_minutes) values ($1, $2)
         on conflict (user_id) do update set lead_minutes = excluded.lead_minutes, updated_at = now()",
    )
    .bind(user_id)
    .bind(minutes)
    .execute(db)
    .await?;
    settings(db, user_id).await
}

#[derive(FromRow)]
struct SubRow {
    id: i64,
    state: String,
}

/// Есть ли о чём уведомлять у манги: источник глав включён и хотя бы одну официальную главу мы видели.
async fn has_chapters<'e>(
    db: impl sqlx::PgExecutor<'e>,
    cfg: &ProvidersConfig,
    title_id: i64,
) -> Result<bool, ApiError> {
    if !chapters::is_enabled(cfg) {
        return Ok(false);
    }
    Ok(sqlx::query_scalar(
        "select exists (select 1 from catalog.schedule_events where title_id = $1 and kind = 'chapter_en')",
    )
    .bind(title_id)
    .fetch_one(db)
    .await?)
}

/// Состояние уведомлений по тайтлу для подменю.
pub async fn title_state(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
) -> Result<TitleNotify, ApiError> {
    let facts: Option<(String, bool)> = sqlx::query_as(concat!(
        "select t.release_status, t.media_type = 'manga' from catalog.titles t where t.id = $1 and ",
        visible_any!("t")
    ))
    .bind(title_id)
    .fetch_optional(db)
    .await?;
    let sub: Option<(String, bool)> = sqlx::query_as(
        "select state, with_dub from notify.subscriptions where user_id = $1 and title_id = $2 and kind = 'release'",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(db)
    .await?;
    let (subscribed, with_dub) = match &sub {
        Some((state, w)) => (matches!(state.as_str(), "active" | "finishing"), *w),
        None => (false, false),
    };
    let reason = match &facts {
        None => Some("not_found"),
        Some((status, _)) if status == "released" => Some("finished"),
        Some((_, true)) if !has_chapters(db, cfg, title_id).await? => Some("no_chapters"),
        Some(_) => None,
    };
    let dub_available =
        dub::available(db, cfg, user_id).await? && dub::title_has_dub(db, title_id).await?;
    let dub_subscribed = dub_available && dub::is_subscribed(db, user_id, title_id).await?;
    Ok(TitleNotify {
        title_id,
        available: reason.is_none(),
        unavailable_reason: reason.map(str::to_string),
        subscribed,
        with_dub: subscribed && with_dub,
        dub_available,
        dub_subscribed,
        settings: settings(db, user_id).await?,
    })
}

/// Подписаться на выход серий (идемпотентно; повторный вызов может изменить `with_dub`). Завершённый тайтл — `409 notify_unavailable`.
/// Лимит тарифа списывается в той же транзакции, когда подписка становится активной, и возвращается, когда перестаёт ею быть.
pub async fn subscribe(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
    req: PutSubscription,
) -> Result<TitleNotify, ApiError> {
    if req.with_dub == Some(true) && !dub::available(db, cfg, user_id).await? {
        return Err(ApiError::Conflict(
            "dub_unavailable: dub information is not available".into(),
        ));
    }
    let mut tx = db.begin().await?;
    let facts = visibility::require_visible_any(&mut tx, title_id).await?;
    let existing: Option<SubRow> = sqlx::query_as(
        "select id, state from notify.subscriptions where user_id = $1 and title_id = $2 and kind = 'release' for update",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(&mut *tx)
    .await?;
    let active_now = existing
        .as_ref()
        .is_some_and(|s| matches!(s.state.as_str(), "active" | "finishing"));
    if !active_now && facts.release_status == "released" {
        return Err(ApiError::Conflict(
            "notify_unavailable: the title is finished".into(),
        ));
    }
    if !active_now && !facts.media().is_anime() && !has_chapters(&mut *tx, cfg, title_id).await? {
        return Err(ApiError::Conflict(
            "notify_unavailable: no official chapters are known".into(),
        ));
    }
    match existing {
        None => {
            entitlements::consume_conn(&mut tx, user_id, FEATURE_SUBSCRIPTIONS, Some(1)).await?;
            sqlx::query("insert into notify.subscriptions (user_id, title_id, with_dub) values ($1, $2, $3)")
                .bind(user_id)
                .bind(title_id)
                .bind(req.with_dub.unwrap_or(false))
                .execute(&mut *tx)
                .await?;
        }
        Some(s) if !active_now => {
            // отписывался или закончилось: подписка начинается заново
            entitlements::consume_conn(&mut tx, user_id, FEATURE_SUBSCRIPTIONS, Some(1)).await?;
            sqlx::query(
                "update notify.subscriptions set state = 'active', remind_at = null, finished_at = null, updated_at = now(),
                        with_dub = coalesce($2, with_dub) where id = $1",
            )
            .bind(s.id)
            .bind(req.with_dub)
            .execute(&mut *tx)
            .await?;
        }
        Some(s) => {
            if let Some(w) = req.with_dub {
                sqlx::query("update notify.subscriptions set with_dub = $2, updated_at = now() where id = $1")
                    .bind(s.id)
                    .bind(w)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    tx.commit().await?;
    title_state(db, cfg, user_id, title_id).await
}

/// Снять подписку (идемпотентно). Возвращает `true`, если она была активной и место в лимите освободилось.
pub async fn cancel_in_tx(
    tx: &mut sqlx::PgConnection,
    user_id: i64,
    title_id: i64,
) -> Result<bool, ApiError> {
    let prev: Option<String> = sqlx::query_scalar(
        "select state from notify.subscriptions where user_id = $1 and title_id = $2 and kind = 'release' for update",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(prev) = prev else { return Ok(false) };
    if !matches!(prev.as_str(), "active" | "finishing") {
        return Ok(false);
    }
    sqlx::query(
        "update notify.subscriptions set state = 'cancelled', remind_at = null, finished_at = now(), updated_at = now()
         where user_id = $1 and title_id = $2 and kind = 'release'",
    )
    .bind(user_id)
    .bind(title_id)
    .execute(&mut *tx)
    .await?;
    // место в лимите занимала только активная подписка (завершающаяся его уже вернула)
    if prev == "active" {
        entitlements::release_conn(tx, user_id, FEATURE_SUBSCRIPTIONS, 1).await?;
    }
    Ok(true)
}

pub async fn unsubscribe(db: &PgPool, user_id: i64, title_id: i64) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    cancel_in_tx(&mut tx, user_id, title_id).await?;
    tx.commit().await?;
    Ok(())
}

#[derive(FromRow)]
struct ListRow {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    state: String,
    with_dub: bool,
    subscribed_at: DateTime<Utc>,
}

pub async fn list(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
) -> Result<Subscriptions, ApiError> {
    let rows: Vec<ListRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", s.state, s.with_dub, s.created_at as subscribed_at
         from notify.subscriptions s join catalog.titles t on t.id = s.title_id
         where s.user_id = $1 and s.kind = 'release' and s.state in ('active', 'finishing') and ",
        visible_any!("t"),
        " and (t.media_type = 'anime' or $2) order by s.created_at desc, s.id desc limit 200"
    ))
    .bind(user_id)
    .bind(cfg.manga.get())
    .fetch_all(db)
    .await?;
    let f = entitlements::feature(db, user_id, FEATURE_SUBSCRIPTIONS).await?;
    let used = rows.iter().filter(|r| r.state == "active").count() as i64;
    let mut list = Subscriptions {
        items: rows
            .into_iter()
            .map(|r| Subscription {
                title: r.title.into(),
                state: r.state,
                with_dub: r.with_dub,
                subscribed_at: r.subscribed_at,
            })
            .collect(),
        limit: f.as_ref().and_then(|f| f.limit),
        used: f.as_ref().and_then(|f| f.used).unwrap_or(used),
        remaining: f.and_then(|f| f.remaining),
    };
    language::briefs_for(
        db,
        user_id,
        list.items.iter_mut().map(|i| &mut i.title).collect(),
    )
    .await?;
    Ok(list)
}

/// Реакция на уведомление. `open` — человек открыл дневник; `unsubscribe` — отписался (подписка снимается). Идемпотентно.
/// Чужое или несуществующее уведомление — `404`.
pub async fn ack(
    db: &PgPool,
    user_id: i64,
    delivery_id: i64,
    action: AckAction,
) -> Result<AckResult, ApiError> {
    let mut tx = db.begin().await?;
    let row: Option<(i64, i64)> = sqlx::query_as(
        "select s.title_id, d.id from notify.deliveries d join notify.subscriptions s on s.id = d.subscription_id
         where d.id = $1 and s.user_id = $2 for update of d",
    )
    .bind(delivery_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((title_id, _)) = row else {
        return Err(ApiError::NotFound("notification not found".into()));
    };
    let kind = match action {
        AckAction::Open => "open",
        AckAction::Unsubscribe => "unsubscribe",
    };
    sqlx::query(
        "update notify.deliveries set acked_at = coalesce(acked_at, now()), ack_kind = coalesce(ack_kind, $2) where id = $1",
    )
    .bind(delivery_id)
    .bind(kind)
    .execute(&mut *tx)
    .await?;
    let unsubscribed = if action == AckAction::Unsubscribe {
        cancel_in_tx(&mut tx, user_id, title_id).await?;
        true
    } else {
        false
    };
    tx.commit().await?;
    Ok(AckResult {
        title_id,
        unsubscribed,
    })
}
