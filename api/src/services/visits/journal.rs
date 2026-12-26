//! Журнал визитов для админки: список с отбором, что было внутри визита и другие визиты того же посетителя.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::report::{Audience, period, skipped, start};
use crate::error::ApiError;

const PAGE: i64 = 30;
/// Сколько других визитов посетителя показываем в подробностях.
const HISTORY: i64 = 20;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct VisitListQuery {
    /// Сколько последних дней, считая сегодняшний: 1..=90.
    pub days: Option<i32>,
    #[param(inline)]
    pub who: Option<Audience>,
    /// Показать и администраторов.
    pub staff: Option<bool>,
    /// Только из этого источника.
    pub source: Option<String>,
    /// Визиты одного пользователя по Telegram id; администратор показывается и без `staff`.
    pub telegram_id: Option<i64>,
    /// Номер последнего визита прошлой страницы.
    pub before: Option<i64>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct VisitRow {
    pub id: i64,
    pub started_at: DateTime<Utc>,
    pub last_at: DateTime<Utc>,
    /// Пусто у гостя.
    pub telegram_id: Option<i64>,
    pub name: Option<String>,
    /// Начало случайного номера гостя: отличить одного гостя от другого.
    pub guest: Option<String>,
    pub repeated: bool,
    pub source: String,
    pub referrer: String,
    pub tag: String,
    pub country: Option<String>,
    pub device: String,
    pub browser: String,
    pub os: String,
    pub entry_page: String,
    pub exit_page: String,
    pub views: i32,
    pub actions: i32,
    pub seconds: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VisitList {
    pub items: Vec<VisitRow>,
    /// Значение `before` для следующей страницы; пусто — это конец списка.
    pub next: Option<i64>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct VisitHit {
    pub at: DateTime<Utc>,
    /// `view` — открыли страницу, `action` — что-то сделали.
    pub kind: String,
    pub name: String,
    /// Тайтл страницы, если он ещё есть в каталоге.
    pub title: Option<String>,
    pub seconds: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VisitDetails {
    pub visit: VisitRow,
    pub hits: Vec<VisitHit>,
    /// Другие визиты того же посетителя, новые первыми.
    pub others: Vec<VisitRow>,
    /// Сколько всего визитов посетителя хранится.
    pub total: i64,
}

macro_rules! visit_rows {
    ($where:expr) => {
        concat!(
            "select v.id,v.started_at,v.last_at,i.external_id::bigint as telegram_id,coalesce(u.display_name,'@'||i.username) as name,left(v.guest::text,4) as guest,
             v.repeated,v.source,v.referrer,v.tag,v.country,v.device,v.browser,v.os,v.entry_page,v.exit_page,v.views,v.actions,v.seconds
             from hub.site_visits v left join hub.users u on u.id=v.user_id left join hub.identities i on i.user_id=v.user_id and i.provider='telegram' where ",
            $where
        )
    };
}

pub async fn list(db: &PgPool, q: &VisitListQuery) -> Result<VisitList, ApiError> {
    let from = start(db, period(q.days)?).await?;
    // визиты названного человека показываем, кем бы он ни был
    let skip = skipped(db, Some(q.staff == Some(true) || q.telegram_id.is_some())).await?;
    let mut items: Vec<VisitRow> = sqlx::query_as(visit_rows!(
        "v.started_at>=$1 and ($2='all' or ($2='user')=(v.user_id is not null)) and (v.user_id is null or v.user_id<>all($3))
         and ($4::text is null or v.source=$4) and ($5::text is null or i.external_id=$5) and ($6::bigint is null or v.id<$6)
         order by v.id desc limit $7"
    ))
    .bind(from)
    .bind(Audience::code(q.who))
    .bind(&skip)
    .bind(&q.source)
    .bind(q.telegram_id.map(|id| id.to_string()))
    .bind(q.before)
    .bind(PAGE + 1)
    .fetch_all(db)
    .await?;
    let more = items.len() as i64 > PAGE;
    items.truncate(PAGE as usize);
    let next = items.last().filter(|_| more).map(|v| v.id);
    Ok(VisitList { items, next })
}

pub async fn details(db: &PgPool, id: i64) -> Result<VisitDetails, ApiError> {
    let visit: VisitRow = sqlx::query_as(visit_rows!("v.id=$1"))
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| ApiError::NotFound("visit not found".into()))?;
    let hits = sqlx::query_as(concat!(
        "select h.at,h.kind,h.name,coalesce(t.name_ru,t.name_orig) as title,h.seconds from hub.site_hits h
         left join catalog.titles t on t.id=h.title_id and ",
        visible!("t"),
        " where h.visit_id=$1 order by h.id"
    ))
    .bind(id)
    .fetch_all(db)
    .await?;
    let (user, guest): (Option<i64>, Option<Uuid>) =
        sqlx::query_as("select user_id,guest from hub.site_visits where id=$1")
            .bind(id)
            .fetch_one(db)
            .await?;
    let others = sqlx::query_as(visit_rows!(
        "(v.user_id=$1 or v.guest=$2) and v.id<>$3 order by v.id desc limit $4"
    ))
    .bind(user)
    .bind(guest)
    .bind(id)
    .bind(HISTORY)
    .fetch_all(db)
    .await?;
    let total =
        sqlx::query_scalar("select count(*) from hub.site_visits where user_id=$1 or guest=$2")
            .bind(user)
            .bind(guest)
            .fetch_one(db)
            .await?;
    Ok(VisitDetails {
        visit,
        hits,
        others,
        total,
    })
}
