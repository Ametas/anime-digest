//! Правила секретных наград в админке: список и создание или правка. Удаления нет: правило выключают (`enabled: false`),
//! чтобы выданное по нему осталось. Каждое изменение пишется в аудит с причиной.
use super::{
    art::{AchievementRarity, ICONS},
    custom::{Kind, RuleRow},
};
use crate::{
    error::ApiError,
    services::{
        admin_users::{ReasonBody, clean_reason},
        events,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct RuleView {
    pub code: String,
    /// Порядковый номер: из него строится нейтральный ключ закрытой награды `secret_<n>`.
    pub position: i32,
    /// `titles`, `genre_completed`, `dropped_early`, `returned`, `planned_pile`.
    pub kind: String,
    #[schema(value_type = Object)]
    pub params: Value,
    pub goal: i32,
    pub rarity: String,
    pub icon: String,
    pub title: String,
    pub condition: String,
    pub enabled: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutRule {
    pub kind: String,
    /// Параметры вида: `titles` — `{"ids": ["50392"]}`; `genre_completed` — `{"shikimori_id": 9, "names": ["ecchi"]}`;
    /// `dropped_early` — `{"max_progress": 3}`; `returned`, `planned_pile` — `{}`.
    #[schema(value_type = Object)]
    pub params: Value,
    /// Сколько единиц условия нужно (1..100000).
    pub goal: i32,
    /// `common`, `uncommon`, `rare`, `epic`, `legendary`, `mythic`.
    pub rarity: String,
    /// `bolt`, `calendar`, `credits`, `degree`, `heart`, `manga`, `paw`, `planet`, `play`, `star`.
    pub icon: String,
    /// Название (1..60 символов): видно после получения.
    pub title: String,
    /// Условие (1..200 символов): видно после получения.
    pub condition: String,
    pub enabled: bool,
    /// Причина изменения для аудита, 1..200 символов.
    pub reason: String,
}

fn view(r: RuleRow) -> RuleView {
    RuleView {
        code: r.code,
        position: r.position,
        kind: r.kind,
        params: r.params,
        goal: r.goal,
        rarity: r.rarity,
        icon: r.icon,
        title: r.title,
        condition: r.condition,
        enabled: r.enabled,
    }
}

pub async fn list(db: &PgPool) -> Result<Vec<RuleView>, ApiError> {
    let rows: Vec<RuleRow> = sqlx::query_as("select code, position, kind, params, goal, rarity, icon, title, condition, enabled from diary.achievement_rules order by position").fetch_all(db).await?;
    Ok(rows.into_iter().map(view).collect())
}

fn check(code: &str, b: &PutRule) -> Result<(), ApiError> {
    let ok_code = (2..=41).contains(&code.len())
        && code.starts_with(|c: char| c.is_ascii_lowercase())
        && code
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !ok_code {
        return Err(ApiError::invalid(
            "code: 2..41 chars, a-z 0-9 _, starts with a letter",
        ));
    }
    Kind::parse(&b.kind, &b.params).map_err(ApiError::invalid)?;
    if !(1..=100_000).contains(&b.goal) {
        return Err(ApiError::invalid("goal: 1..100000"));
    }
    if AchievementRarity::parse(&b.rarity).is_none() {
        return Err(ApiError::invalid("rarity: unknown"));
    }
    if !ICONS.contains(&b.icon.as_str()) {
        return Err(ApiError::invalid("icon: unknown"));
    }
    let text = |s: &str, max: usize| {
        !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
    };
    if !text(&b.title, 60) || !text(&b.condition, 200) {
        return Err(ApiError::invalid(
            "title: 1..60 chars, condition: 1..200 chars, plain text",
        ));
    }
    Ok(())
}

pub async fn put(
    db: &PgPool,
    actor: &str,
    code: &str,
    body: PutRule,
) -> Result<RuleView, ApiError> {
    check(code, &body)?;
    let reason_body = ReasonBody {
        reason: body.reason.clone(),
    };
    let reason = clean_reason(&reason_body)?;
    let mut tx = db.begin().await?;
    // номера выдаются по очереди; два параллельных создания разведёт блокировка таблицы правил
    sqlx::query("lock table diary.achievement_rules in share row exclusive mode")
        .execute(&mut *tx)
        .await?;
    let old: Option<RuleRow> = sqlx::query_as("select code, position, kind, params, goal, rarity, icon, title, condition, enabled from diary.achievement_rules where code = $1").bind(code).fetch_optional(&mut *tx).await?;
    let row: RuleRow = sqlx::query_as(
        "insert into diary.achievement_rules (code, position, kind, params, goal, rarity, icon, title, condition, enabled)
         values ($1, coalesce((select max(position) from diary.achievement_rules), 0) + 1, $2, $3, $4, $5, $6, $7, $8, $9)
         on conflict (code) do update set kind = excluded.kind, params = excluded.params, goal = excluded.goal, rarity = excluded.rarity,
             icon = excluded.icon, title = excluded.title, condition = excluded.condition, enabled = excluded.enabled, updated_at = now()
         returning code, position, kind, params, goal, rarity, icon, title, condition, enabled",
    )
    .bind(code)
    .bind(&body.kind)
    .bind(&body.params)
    .bind(body.goal)
    .bind(&body.rarity)
    .bind(&body.icon)
    .bind(body.title.trim())
    .bind(body.condition.trim())
    .bind(body.enabled)
    .fetch_one(&mut *tx)
    .await?;
    let new = serde_json::json!({"code": code, "kind": row.kind, "params": row.params, "goal": row.goal, "rarity": row.rarity, "icon": row.icon, "title": row.title, "condition": row.condition, "enabled": row.enabled, "reason": reason});
    let before = old.map(|o| serde_json::json!({"kind": o.kind, "params": o.params, "goal": o.goal, "rarity": o.rarity, "icon": o.icon, "title": o.title, "condition": o.condition, "enabled": o.enabled}));
    events::audit(
        &mut tx,
        "admin",
        actor,
        "achievement_rule.put",
        "achievement_rule",
        code,
        before,
        Some(new),
    )
    .await?;
    tx.commit().await?;
    Ok(view(row))
}
