//! Пользователь: создание по Telegram id, профиль, общие настройки, связь «пользователь × бот».

use chrono::{DateTime, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    diary::{list_view::ListView, settings::DiarySettings},
    entitlements::Entitlements,
    events::{self, topic},
    logins::TELEGRAM,
    site::Appearance,
};
use crate::{
    auth::{AdminStatus, AuthContext},
    error::ApiError,
    services::{catalog::language::Lang, dubs::Dubs},
};

/// Заблокированному пользователю любой пользовательский запрос отвечает отказом (единственное место правила: боты и сайт).
pub(crate) fn refuse_blocked(status: &str) -> Result<(), ApiError> {
    if status == "blocked" {
        return Err(ApiError::AccountBlocked);
    }
    Ok(())
}

/// Статус пользователя сайта по сессии: блокировка действует сразу, не дожидаясь конца сессии.
pub(crate) async fn ensure_not_blocked(db: &PgPool, user_id: i64) -> Result<(), ApiError> {
    let status: Option<String> = sqlx::query_scalar("select status from hub.users where id = $1")
        .bind(user_id)
        .fetch_optional(db)
        .await?;
    refuse_blocked(status.as_deref().ok_or(ApiError::Unauthorized)?)
}

/// Создаёт пользователя при первом обращении (`hub.ensure_user_ex`). Реферальный код учитывается только при создании.
pub async fn ensure(
    db: &PgPool,
    telegram_id: i64,
    referral_code: Option<&str>,
) -> Result<(i64, bool), ApiError> {
    ensure_by(db, TELEGRAM, &telegram_id.to_string(), None, referral_code).await
}

/// То же для любого способа входа (`hub.identities.provider`). `names` — имя в сервисе и имя для нового аккаунта.
pub async fn ensure_by(
    db: &PgPool,
    provider: &str,
    external_id: &str,
    names: Option<(&str, &str)>,
    referral_code: Option<&str>,
) -> Result<(i64, bool), ApiError> {
    let (user_id, created): (i64, bool) =
        sqlx::query_as("select uid, was_created from hub.ensure_user_ex($1, $2, $3, $4, $5)")
            .bind(provider)
            .bind(external_id)
            .bind(names.map(|n| n.0))
            .bind(names.map(|n| n.1))
            .bind(referral_code)
            .fetch_one(db)
            .await?;
    // статус читаем отдельным запросом: строка, созданная функцией, в её же команде для соединения не видна
    ensure_not_blocked(db, user_id).await?;
    Ok((user_id, created))
}

/// Язык только что созданного человека: с какой страницы он пришёл, на той и продолжит. Потом язык меняет только он сам.
pub async fn greet_in(db: &PgPool, user_id: i64, lang: Lang) -> Result<(), sqlx::Error> {
    sqlx::query("update hub.users set language = $2 where id = $1")
        .bind(user_id)
        .bind(lang.as_str())
        .execute(db)
        .await?;
    Ok(())
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Settings {
    /// Время ежедневного дайджеста `HH:MM` в часовом поясе пользователя.
    pub digest_time: String,
    pub notifications_enabled: bool,
    /// Тихие часы `HH:MM`; обе границы заданы или обе пусты.
    pub quiet_from: Option<String>,
    pub quiet_to: Option<String>,
}

/// Включённые функции, от которых зависят пункты меню и настройки. Приходят вместе с профилем: его клиент запрашивает первым, и меню рисуется сразу целиком.
#[derive(Debug, Clone, Copy, Default, Serialize, ToSchema)]
pub struct Features {
    pub recommendations: bool,
    /// «Что за аниме»: поиск по кадру.
    pub identify: bool,
    /// Распознавание речи в браузере: можно ли установить модель и диктовать без сервера.
    pub speech_device: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Profile {
    pub user_id: i64,
    pub display_name: Option<String>,
    pub language: String,
    /// Русская озвучка: выбор человека.
    pub dubs: Dubs,
    /// Что из выбора следует: предлагать ли её сейчас.
    pub ru_dubs: bool,
    /// Название IANA, например `Europe/Moscow`.
    pub timezone: String,
    pub status: String,
    /// Код приглашения; в ссылке бота-хаба: `?start=ref_<код>`.
    pub referral_code: String,
    pub created_at: DateTime<Utc>,
    pub settings: Settings,
    pub features: Features,
    /// Остальное, что нужно первому экрану сайта; есть только при `start=true`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub start: Option<Box<Start>>,
}

/// То, что сайт спрашивал при каждом открытии отдельными запросами. Каждая часть совпадает с ответом своей ручки.
#[derive(Debug, Serialize, ToSchema)]
pub struct Start {
    pub entitlements: Entitlements,
    pub appearance: Appearance,
    pub diary_settings: DiarySettings,
    pub list_view: ListView,
    /// Вход в админку: `null` — не администратор. Поля нет — ответа под рукой не было, его даёт `GET /v1/auth/access/status`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<AdminStatus>, required = false)]
    pub access: Option<Option<AdminStatus>>,
}

pub async fn profile(db: &PgPool, user_id: i64) -> Result<Profile, ApiError> {
    type Row = (
        i64,
        Option<String>,
        String,
        String,
        String,
        String,
        DateTime<Utc>,
        String,
        bool,
        Option<String>,
        Option<String>,
        Option<String>,
        bool,
    );
    let row: Option<Row> = sqlx::query_as(concat!(
        "select u.id, u.display_name, u.language, u.timezone, u.status, u.referral_code, u.created_at,
                coalesce(to_char(s.digest_time, 'HH24:MI'), '09:00'), coalesce(s.notifications_enabled, true),
                to_char(s.quiet_from, 'HH24:MI'), to_char(s.quiet_to, 'HH24:MI'), u.dubs, ",
        ru_dubs!("u"),
        " from hub.users u left join hub.user_settings s on s.user_id = u.id
         where u.id = $1"
    ))
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let r = row.ok_or_else(|| ApiError::NotFound("user not found".into()))?;
    Ok(Profile {
        user_id: r.0,
        display_name: r.1,
        language: r.2,
        dubs: Dubs::from_column(r.11.as_deref()),
        ru_dubs: r.12,
        timezone: r.3,
        status: r.4,
        referral_code: r.5,
        created_at: r.6,
        settings: Settings {
            digest_time: r.7,
            notifications_enabled: r.8,
            quiet_from: r.9,
            quiet_to: r.10,
        },
        features: Features::default(),
        start: None,
    })
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchProfile {
    /// Название IANA; проверяется по базе часовых поясов Postgres, сохраняется в каноническом написании.
    pub timezone: Option<String>,
    pub language: Option<String>,
    /// Русская озвучка: `auto` — как язык, `ru` — показывать, `none` — нет.
    pub dubs: Option<Dubs>,
    pub display_name: Option<String>,
}

/// Каноническое название часового пояса IANA или None, если такого нет.
pub async fn canonical_timezone(db: &PgPool, name: &str) -> Result<Option<String>, ApiError> {
    let valid_chars = !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_+-/".contains(&b));
    if !valid_chars {
        return Ok(None);
    }
    // Базу часовых поясов Postgres используем же, которой считаются периоды лимитов: валидация и расчёт согласованы.
    let found: Option<String> = sqlx::query_scalar(
        "select name from pg_timezone_names where lower(name) = lower($1) limit 1",
    )
    .bind(name)
    .fetch_optional(db)
    .await?;
    Ok(found)
}

pub async fn patch_profile(
    db: &PgPool,
    supported_languages: &[String],
    user_id: i64,
    patch: PatchProfile,
) -> Result<Profile, ApiError> {
    let timezone = match &patch.timezone {
        Some(name) => Some(
            canonical_timezone(db, name.trim())
                .await?
                .ok_or_else(|| ApiError::invalid(format!("unknown IANA time zone {name:?}")))?,
        ),
        None => None,
    };
    if let Some(lang) = &patch.language
        && !supported_languages.iter().any(|l| l == lang)
    {
        return Err(ApiError::invalid(format!(
            "language must be one of {supported_languages:?}"
        )));
    }
    let display_name = match patch.display_name.as_deref().map(str::trim) {
        Some(n) if n.is_empty() || n.chars().count() > 64 => {
            return Err(ApiError::invalid("display_name must be 1..64 characters"));
        }
        other => other.map(str::to_string),
    };
    sqlx::query(
        "update hub.users set timezone = coalesce($2, timezone), language = coalesce($3, language),
                display_name = coalesce($4, display_name), dubs = case when $5 then $6 else dubs end
         where id = $1",
    )
    .bind(user_id)
    .bind(timezone)
    .bind(patch.language)
    .bind(display_name)
    .bind(patch.dubs.is_some())
    .bind(patch.dubs.and_then(Dubs::column))
    .execute(db)
    .await?;
    profile(db, user_id).await
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutSettings {
    pub digest_time: String,
    pub notifications_enabled: bool,
    pub quiet_from: Option<String>,
    pub quiet_to: Option<String>,
}

fn parse_hhmm(field: &str, value: &str) -> Result<NaiveTime, ApiError> {
    let ok_shape = value.len() == 5 && value.as_bytes()[2] == b':';
    NaiveTime::parse_from_str(value, "%H:%M")
        .ok()
        .filter(|_| ok_shape)
        .ok_or_else(|| ApiError::invalid(format!("{field} must be HH:MM (00:00..23:59)")))
}

pub async fn put_settings(
    db: &PgPool,
    user_id: i64,
    body: PutSettings,
) -> Result<Settings, ApiError> {
    let digest = parse_hhmm("digest_time", &body.digest_time)?;
    let (from, to) = match (&body.quiet_from, &body.quiet_to) {
        (Some(f), Some(t)) => (
            Some(parse_hhmm("quiet_from", f)?),
            Some(parse_hhmm("quiet_to", t)?),
        ),
        (None, None) => (None, None),
        _ => {
            return Err(ApiError::invalid(
                "quiet_from and quiet_to must be set together or both empty",
            ));
        }
    };
    sqlx::query(
        "insert into hub.user_settings (user_id, digest_time, notifications_enabled, quiet_from, quiet_to)
         values ($1, $2, $3, $4, $5)
         on conflict (user_id) do update set digest_time = excluded.digest_time,
             notifications_enabled = excluded.notifications_enabled,
             quiet_from = excluded.quiet_from, quiet_to = excluded.quiet_to",
    )
    .bind(user_id)
    .bind(digest)
    .bind(body.notifications_enabled)
    .bind(from)
    .bind(to)
    .execute(db)
    .await?;
    Ok(profile(db, user_id).await?.settings)
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BotEvent {
    /// Пользователь нажал /start.
    Start,
    /// Пользователь написал боту (обновить last_seen_at).
    Seen,
    /// Пользователь заблокировал бота (`my_chat_member`: kicked).
    Blocked,
    /// Пользователь разблокировал бота (`my_chat_member`: member).
    Unblocked,
    /// Бот покинул чат или чат закрыт (`my_chat_member`: left).
    Left,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BotStateRequest {
    pub event: BotEvent,
    pub chat_id: Option<i64>,
    /// Telegram username пользователя (без @), чтобы обновить его в identities.
    pub username: Option<String>,
    /// Имя пользователя в Telegram (имя и фамилия): так его видят друзья, если он не задал своё. Обновляется при каждом обращении.
    pub display_name: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BotState {
    pub bot_code: String,
    /// `active`, `blocked` или `left`: можно ли писать пользователю от имени этого бота.
    pub status: String,
    pub last_seen_at: Option<DateTime<Utc>>,
    /// Язык профиля: на нём бот и говорит.
    pub language: String,
}

/// Как часто пишем last_seen_at при обычных сообщениях: не чаще раза в минуту на пару «пользователь × бот».
const SEEN_THROTTLE_SECS: i64 = 60;

pub async fn bot_state(
    db: &PgPool,
    ctx: &AuthContext,
    req: BotStateRequest,
) -> Result<BotState, ApiError> {
    // Бота нет в реестре `hub.bots`: внешний ключ не даст записать связь. Отвечаем понятной ошибкой, а не 500.
    bot_state_inner(db, ctx, req)
        .await
        .map_err(|err| match err {
            ApiError::Internal(source) => match source.downcast_ref::<sqlx::Error>() {
                Some(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => {
                    ApiError::NotFound(format!("bot {} is not in the registry", ctx.bot_code))
                }
                _ => ApiError::Internal(source),
            },
            other => other,
        })
}

async fn bot_state_inner(
    db: &PgPool,
    ctx: &AuthContext,
    req: BotStateRequest,
) -> Result<BotState, ApiError> {
    let mut tx = db.begin().await?;
    let prev: Option<(String, Option<DateTime<Utc>>, Option<i64>)> = sqlx::query_as(
        "select status, last_seen_at, chat_id from hub.user_bots where user_id = $1 and bot_code = $2 for update",
    )
    .bind(ctx.user_id)
    .bind(&ctx.bot_code)
    .fetch_optional(&mut *tx)
    .await?;
    let was_inactive = prev.as_ref().is_some_and(|(s, _, _)| s != "active");

    if let Some(username) = &req.username {
        sqlx::query(
            "update hub.identities set username = $2
             where user_id = $1 and provider = 'telegram' and username is distinct from $2",
        )
        .bind(ctx.user_id)
        .bind(username)
        .execute(&mut *tx)
        .await?;
    }

    if let Some(name) = req
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        sqlx::query(
            "update hub.users set display_name = $2 where id = $1 and display_name is distinct from $2",
        )
        .bind(ctx.user_id)
        .bind(name.chars().take(64).collect::<String>())
        .execute(&mut *tx)
        .await?;
    }

    let now = Utc::now();
    let (status, last_seen_at) = match req.event {
        BotEvent::Blocked | BotEvent::Left => {
            let new_status = if req.event == BotEvent::Blocked {
                "blocked"
            } else {
                "left"
            };
            sqlx::query(
                "insert into hub.user_bots (user_id, bot_code, chat_id, status, blocked_at)
                 values ($1, $2, $3, $4, now())
                 on conflict (user_id, bot_code) do update
                   set status = excluded.status,
                       blocked_at = case when hub.user_bots.status = 'active' then now() else hub.user_bots.blocked_at end",
            )
            .bind(ctx.user_id)
            .bind(&ctx.bot_code)
            .bind(req.chat_id)
            .bind(new_status)
            .execute(&mut *tx)
            .await?;
            if prev.as_ref().is_none_or(|(s, _, _)| s == "active") {
                events::emit(
                    &mut tx,
                    topic::USER_BLOCKED_BOT,
                    Some(ctx.user_id),
                    serde_json::json!({ "bot_code": ctx.bot_code, "reason": new_status }),
                )
                .await?;
            }
            (new_status.to_string(), prev.and_then(|p| p.1))
        }
        BotEvent::Start | BotEvent::Seen | BotEvent::Unblocked => {
            let recent = prev.as_ref().is_some_and(|(s, seen, chat)| {
                s == "active"
                    && req.event == BotEvent::Seen
                    && (req.chat_id.is_none() || *chat == req.chat_id)
                    && seen.is_some_and(|t| (now - t).num_seconds() < SEEN_THROTTLE_SECS)
            });
            if recent {
                ("active".to_string(), prev.and_then(|p| p.1))
            } else {
                let seen: DateTime<Utc> = sqlx::query_scalar(
                    "insert into hub.user_bots (user_id, bot_code, chat_id, status, last_seen_at)
                     values ($1, $2, $3, 'active', now())
                     on conflict (user_id, bot_code) do update
                       set status = 'active', blocked_at = null, last_seen_at = now(),
                           chat_id = coalesce(excluded.chat_id, hub.user_bots.chat_id)
                     returning last_seen_at",
                )
                .bind(ctx.user_id)
                .bind(&ctx.bot_code)
                .bind(req.chat_id)
                .fetch_one(&mut *tx)
                .await?;
                sqlx::query("update hub.users set last_active_at = now() where id = $1")
                    .bind(ctx.user_id)
                    .execute(&mut *tx)
                    .await?;
                let data = serde_json::json!({ "bot_code": ctx.bot_code });
                if prev.is_none() {
                    events::emit(&mut tx, topic::USER_STARTED_BOT, Some(ctx.user_id), data).await?;
                } else if was_inactive {
                    events::emit(&mut tx, topic::USER_UNBLOCKED_BOT, Some(ctx.user_id), data)
                        .await?;
                }
                ("active".to_string(), Some(seen))
            }
        }
    };
    let language = sqlx::query_scalar("select language from hub.users where id = $1")
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(BotState {
        bot_code: ctx.bot_code.clone(),
        status,
        last_seen_at,
        language,
    })
}
