//! Правила секретных наград в админке: список и создание или правка. Удаления нет: правило выключают (`enabled: false`),
//! чтобы выданное по нему осталось. Каждое изменение пишется в аудит с причиной.
use super::{
    art::{AchievementRarity, ICONS},
    custom::{Kind, Replies, RuleRow},
};
use crate::{error::ApiError, services::events};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct RuleView {
    pub code: String,
    /// Порядковый номер: из него строится нейтральный ключ закрытой награды `secret_<n>`.
    pub position: i32,
    /// `titles`, `franchise_complete`, `genre_completed`, `dropped_early`, `returned`, `planned_pile`, `mascot_favorite`, `awards`.
    pub kind: String,
    #[schema(value_type = Object)]
    pub params: Value,
    pub goal: i32,
    pub rarity: String,
    pub icon: String,
    pub title: String,
    pub condition: String,
    pub enabled: bool,
    /// Скрыты ли название, условие и прогресс до получения.
    pub secret: bool,
    /// Загруженная иконка (`icon: "custom"`).
    pub icon_id: Option<Uuid>,
    /// Намёк, видимый до получения.
    pub hint: Option<String>,
    /// Реплики маскота при получении, по характеру.
    pub replies: Replies,
    /// Картинка награды в base64: у встроенной иконки готовая, у загруженной только рамка (сама иконка по `artwork_url`).
    pub artwork: &'static str,
    /// Картинка с загруженной иконкой (добавьте `?size=`); путь админского маршрута.
    pub artwork_url: Option<String>,
    /// Названия тайтлов правила `titles` по внешним id Shikimori (в порядке `ids`); id, которого нет в каталоге, остаётся без названия.
    pub titles: Vec<NamedTitle>,
    /// Франшиза правила `franchise_complete` с названием (по первому тайтлу).
    pub franchise: Option<NamedFranchise>,
}

#[derive(Serialize, ToSchema)]
pub struct NamedTitle {
    /// Внешний id Shikimori.
    pub id: String,
    pub name: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct NamedFranchise {
    pub id: i64,
    pub name: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PutRule {
    pub kind: String,
    /// Параметры вида: `titles` — `{"ids": ["50392"]}`; `franchise_complete` — `{"franchise_id": 12, "all": true}`; `genre_completed` — `{"shikimori_id": 9, "names": ["ecchi"]}`;
    /// `dropped_early` — `{"max_progress": 3}`; `returned`, `planned_pile` — `{}`;
    /// `mascot_favorite` — `{"mascot": "aya"}`, `null` — по совету каждого маскота; `awards` — `{"codes": ["habit"]}`, получить столько наград из набора.
    #[schema(value_type = Object)]
    pub params: Value,
    /// Сколько единиц условия нужно (1..100000).
    pub goal: i32,
    /// `common`, `uncommon`, `rare`, `epic`, `legendary`, `mythic`.
    pub rarity: String,
    /// `bolt`, `calendar`, `credits`, `degree`, `heart`, `manga`, `paw`, `planet`, `play`, `star` или `custom` (тогда нужен `icon_id`).
    pub icon: String,
    /// Идентификатор загруженной иконки (`PUT /v1/admin/achievements/icons`); только вместе с `icon: "custom"`.
    pub icon_id: Option<Uuid>,
    /// Намёк до получения, до 120 символов (необязательный).
    pub hint: Option<String>,
    /// Реплики маскота при получении, каждая до 300 символов (необязательные).
    #[serde(default)]
    pub replies: Replies,
    /// Название (1..60 символов): видно после получения.
    pub title: String,
    /// Условие (1..200 символов): видно после получения.
    pub condition: String,
    pub enabled: bool,
    /// Секретная: до получения видны только рамка и намёк. По умолчанию да.
    #[serde(default = "yes")]
    pub secret: bool,
    /// Комментарий к изменению (необязательный, до 200 символов). В аудит и так пишется автоматическая запись о том, что именно изменилось; комментарий добавляется к ней.
    pub reason: Option<String>,
}

fn yes() -> bool {
    true
}

/// Колонки правила в одном месте: список, чтение перед правкой и ответ после неё.
macro_rules! rule_cols {
    () => {
        "code, position, kind, params, goal, rarity, icon, title, condition, enabled, icon_id, hint, replies, secret"
    };
}

fn view(r: RuleRow, names: &Names) -> RuleView {
    let rarity = AchievementRarity::parse(&r.rarity).unwrap_or(AchievementRarity::Common);
    let uploaded = r.icon == "custom";
    let artwork = super::art::artwork(rarity, if uploaded { "star" } else { &r.icon }, uploaded);
    let artwork_url = r
        .icon_id
        .filter(|_| uploaded)
        .map(|id| format!("/api/v1/admin/achievements/art/{id}/{}", rarity.as_str()));
    let (titles, franchise) = names.of(&r);
    RuleView {
        artwork,
        artwork_url,
        titles,
        franchise,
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
        secret: r.secret,
        icon_id: r.icon_id,
        hint: r.hint,
        replies: serde_json::from_value(r.replies).unwrap_or_default(),
    }
}

/// Названия из каталога для правил: тайтлы по внешним id Shikimori и франшизы (название берут у первого по выходу видимого тайтла).
#[derive(Default)]
struct Names {
    titles: HashMap<String, String>,
    franchises: HashMap<i64, String>,
}

impl Names {
    async fn load(db: &PgPool, rows: &[&RuleRow]) -> Result<Self, ApiError> {
        let mut ids: Vec<String> = Vec::new();
        let mut franchises: Vec<i64> = Vec::new();
        for r in rows {
            match Kind::parse(&r.kind, &r.params) {
                Ok(Kind::Titles { ids: i }) => ids.extend(i),
                Ok(Kind::FranchiseComplete { franchise_id, .. }) => franchises.push(franchise_id),
                _ => {}
            }
        }
        let titles: Vec<(String, String)> = sqlx::query_as(
            "select x.external_id, coalesce(t.name_ru, t.name_orig) from catalog.title_external_ids x
               join catalog.titles t on t.id = x.title_id
              where x.provider = 'shikimori' and x.media_type = 'anime' and x.external_id = any($1)",
        )
        .bind(&ids)
        .fetch_all(db)
        .await?;
        let franchises: Vec<(i64, String)> = sqlx::query_as(
            "select distinct on (ft.franchise_id) ft.franchise_id, coalesce(t.name_ru, t.name_orig)
               from catalog.franchise_titles ft join catalog.titles t on t.id = ft.title_id
              where ft.franchise_id = any($1)
              order by ft.franchise_id, t.aired_on nulls last, t.id",
        )
        .bind(&franchises)
        .fetch_all(db)
        .await?;
        Ok(Self {
            titles: titles.into_iter().collect(),
            franchises: franchises.into_iter().collect(),
        })
    }

    fn of(&self, r: &RuleRow) -> (Vec<NamedTitle>, Option<NamedFranchise>) {
        match Kind::parse(&r.kind, &r.params) {
            Ok(Kind::Titles { ids }) => (
                ids.into_iter()
                    .map(|id| NamedTitle {
                        name: self.titles.get(&id).cloned(),
                        id,
                    })
                    .collect(),
                None,
            ),
            Ok(Kind::FranchiseComplete { franchise_id, .. }) => (
                Vec::new(),
                Some(NamedFranchise {
                    id: franchise_id,
                    name: self.franchises.get(&franchise_id).cloned(),
                }),
            ),
            _ => (Vec::new(), None),
        }
    }
}

/// Что изменилось в правиле, словами для аудита («Изменено: название, иконка»); новое правило — «Создана награда».
fn summary(old: Option<&RuleRow>, new: &RuleRow) -> Option<String> {
    let Some(o) = old else {
        return Some(format!("Создана награда «{}»", new.title));
    };
    let changes = [
        (o.title != new.title, "название"),
        (o.condition != new.condition, "условие"),
        (o.hint != new.hint, "намёк"),
        (o.secret != new.secret, "секретность"),
        (
            o.kind != new.kind || o.params != new.params || o.goal != new.goal,
            "правило",
        ),
        (o.rarity != new.rarity, "редкость"),
        (o.icon != new.icon || o.icon_id != new.icon_id, "иконка"),
        (o.replies != new.replies, "реплики"),
    ];
    let mut parts: Vec<&str> = changes
        .iter()
        .filter(|(c, _)| *c)
        .map(|(_, n)| *n)
        .collect();
    if o.enabled != new.enabled {
        parts.push(if new.enabled {
            "включена"
        } else {
            "выключена"
        });
    }
    (!parts.is_empty()).then(|| format!("Изменено: {}", parts.join(", ")))
}

pub async fn list(db: &PgPool) -> Result<Vec<RuleView>, ApiError> {
    let rows: Vec<RuleRow> = sqlx::query_as(concat!(
        "select ",
        rule_cols!(),
        " from diary.achievement_rules order by position"
    ))
    .fetch_all(db)
    .await?;
    let names = Names::load(db, &rows.iter().collect::<Vec<_>>()).await?;
    Ok(rows.into_iter().map(|r| view(r, &names)).collect())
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
    match (b.icon.as_str(), b.icon_id) {
        ("custom", Some(_)) => {}
        ("custom", None) => {
            return Err(ApiError::invalid("icon_id: required with icon \"custom\""));
        }
        (name, None) if ICONS.contains(&name) => {}
        (_, Some(_)) => return Err(ApiError::invalid("icon_id: only with icon \"custom\"")),
        _ => return Err(ApiError::invalid("icon: unknown")),
    }
    let text = |s: &str, max: usize| {
        !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
    };
    let reply_ok = |r: &Option<String>| r.as_deref().is_none_or(|t| text(t, 300));
    if !b.hint.as_deref().is_none_or(|h| text(h, 120)) || !b.replies.all().into_iter().all(reply_ok)
    {
        return Err(ApiError::invalid(
            "hint: 1..120 chars, replies: 1..300 chars each, plain text",
        ));
    }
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
    let comment = body
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    if comment.is_some_and(|c| c.chars().count() > 200 || c.chars().any(char::is_control)) {
        return Err(ApiError::invalid("reason: up to 200 characters"));
    }
    let mut tx = db.begin().await?;
    // номера выдаются по очереди; два параллельных создания разведёт блокировка таблицы правил
    sqlx::query("lock table diary.achievement_rules in share row exclusive mode")
        .execute(&mut *tx)
        .await?;
    let old: Option<RuleRow> = sqlx::query_as(concat!(
        "select ",
        rule_cols!(),
        " from diary.achievement_rules where code = $1"
    ))
    .bind(code)
    .fetch_optional(&mut *tx)
    .await?;
    let row: RuleRow = sqlx::query_as(
        concat!("insert into diary.achievement_rules (code, position, kind, params, goal, rarity, icon, title, condition, enabled, icon_id, hint, replies, secret)
         values ($1, coalesce((select max(position) from diary.achievement_rules), 0) + 1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         on conflict (code) do update set kind = excluded.kind, params = excluded.params, goal = excluded.goal, rarity = excluded.rarity,
             icon = excluded.icon, title = excluded.title, condition = excluded.condition, enabled = excluded.enabled,
             icon_id = excluded.icon_id, hint = excluded.hint, replies = excluded.replies, secret = excluded.secret, updated_at = now()
         returning ", rule_cols!()),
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
    .bind(body.icon_id)
    .bind(body.hint.as_deref().map(str::trim))
    .bind(serde_json::to_value(&body.replies).unwrap_or_default())
    .bind(body.secret)
    .fetch_one(&mut *tx)
    .await?;
    // причину пишем сами по тому, что изменилось; комментарий админа дописывается; повторное сохранение того же правила в аудит не идёт
    if let Some(what) = summary(old.as_ref(), &row) {
        let reason: String = match comment {
            Some(c) => format!("{what}. {c}"),
            None => what,
        }
        .chars()
        .take(200)
        .collect();
        let new = serde_json::json!({"code": code, "kind": row.kind, "params": row.params, "goal": row.goal, "rarity": row.rarity, "icon": row.icon, "icon_id": row.icon_id, "title": row.title, "condition": row.condition, "hint": row.hint, "replies": row.replies, "enabled": row.enabled, "secret": row.secret, "reason": reason});
        let before = old.map(|o| serde_json::json!({"kind": o.kind, "params": o.params, "goal": o.goal, "rarity": o.rarity, "icon": o.icon, "icon_id": o.icon_id, "title": o.title, "condition": o.condition, "hint": o.hint, "replies": o.replies, "enabled": o.enabled, "secret": o.secret}));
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
    }
    tx.commit().await?;
    let names = Names::load(db, &[&row]).await?;
    Ok(view(row, &names))
}
