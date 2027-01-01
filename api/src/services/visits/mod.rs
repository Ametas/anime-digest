//! Посещения сайта: кто, откуда, куда и как часто (`docs/analytics.md`).
//!
//! Просмотры и время на странице присылает сайт, действия считает сам API по удачным запросам ([`actions`]). Вошедший узнаётся по сессии, гость
//! по случайному номеру в cookie; гостя с аккаунтом не связываем. IP, поисковые запросы и переписку не храним. Человек может отказаться: тогда
//! накопленное о нём удаляется и новое не пишется.

pub mod actions;
mod client;
mod daily;
pub mod export;
pub mod journal;
mod origin;
pub mod report;

pub use client::{Client, client};
pub use daily::roll_up;
pub use origin::{Origin, origin};

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// Сколько дней храним подробные визиты; столько же живёт номер гостя в cookie.
pub const KEEP_DAYS: i32 = 90;
/// Перерыв, после которого начинается новый визит.
const PAUSE_MINUTES: i32 = 30;
/// Событий в одном запросе: страница шлёт одно-два.
pub const MAX_EVENTS: usize = 10;
/// Просмотров в одном визите: столько вручную не открыть.
const MAX_VIEWS: i32 = 1000;
/// Секунд за одно событие: страница отчитывается раз в минуту и при уходе.
const MAX_SECONDS: i32 = 120;

/// Посетитель: пользователь или гость.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visitor {
    User(i64),
    Guest(Uuid),
}

impl Visitor {
    fn ids(self) -> (Option<i64>, Option<Uuid>) {
        match self {
            Visitor::User(id) => (Some(id), None),
            Visitor::Guest(id) => (None, Some(id)),
        }
    }
}

/// Что случилось на странице.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VisitEvent {
    /// Открыли страницу.
    View { path: String },
    /// Сколько секунд страницу смотрели с прошлого отчёта.
    Time { path: String, seconds: i32 },
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct VisitBody {
    pub events: Vec<VisitEvent>,
    /// Откуда пришли (`document.referrer`); сохраняется только имя сайта.
    pub referrer: Option<String>,
    /// Метка из ссылки (`?from=`).
    pub from: Option<String>,
    /// Сайт открыт миниаппом Telegram: в отчётах вместо браузера стоит Telegram.
    #[serde(default)]
    pub app: bool,
}

/// Считаем ли посещения этого браузера.
#[derive(Debug, Serialize, ToSchema)]
pub struct VisitChoice {
    pub counted: bool,
    /// Сколько дней хранятся подробности.
    pub keep_days: i32,
    /// Куда написать о данных и по любым вопросам: бот хаба, сразу на вводе вопроса. Пусто — поддержка не настроена.
    pub support_url: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct VisitChoiceBody {
    pub counted: bool,
}

// Последний незаконченный визит посетителя: `$1` — пользователь, `$2` — гость.
macro_rules! open_visit {
    () => {
        "(select id from hub.site_visits where (user_id=$1 or guest=$2) and last_at > now()-make_interval(mins => $3) order by last_at desc limit 1)"
    };
}

/// Записывает события. Визит начинается с просмотра: отчёт о времени без открытого визита ничего не создаёт.
pub async fn record(
    db: &PgPool,
    who: Visitor,
    client: &Client,
    from: &Origin,
    events: &[VisitEvent],
) -> Result<(), sqlx::Error> {
    let (user, guest) = who.ids();
    let mut tx = db.begin().await?;
    // две вкладки, открытые разом, не должны начать два визита
    sqlx::query(
        "select pg_advisory_xact_lock(hashtextextended('visit:'||coalesce($1::text,$2::text),0))",
    )
    .bind(user)
    .bind(guest)
    .execute(&mut *tx)
    .await?;
    let mut visit: Option<i64> =
        sqlx::query_scalar(concat!("select v from ", open_visit!(), " t(v)"))
            .bind(user)
            .bind(guest)
            .bind(PAUSE_MINUTES)
            .fetch_optional(&mut *tx)
            .await?;
    for event in events.iter().take(MAX_EVENTS) {
        match event {
            VisitEvent::View { path } => {
                let Some((page, title)) = origin::page(path) else {
                    continue;
                };
                let id = match visit {
                    Some(id) => id,
                    None => {
                        let id = sqlx::query_scalar(
                            "insert into hub.site_visits(user_id,guest,repeated,source,referrer,tag,country,device,browser,os,entry_page,exit_page)
                             select $1,$2,exists(select from hub.site_visits where user_id=$1 or guest=$2),$3,$4,$5,$6,$7,$8,$9,$10,$10 returning id",
                        )
                        .bind(user)
                        .bind(guest)
                        .bind(from.source)
                        .bind(&from.referrer)
                        .bind(&from.tag)
                        .bind(&client.country)
                        .bind(client.device)
                        .bind(client.browser)
                        .bind(client.os)
                        .bind(page)
                        .fetch_one(&mut *tx)
                        .await?;
                        visit = Some(id);
                        id
                    }
                };
                // тайтла может уже не быть в каталоге: страницу считаем всё равно
                sqlx::query(
                    "with v as (update hub.site_visits set views=views+1,exit_page=$2,last_at=now() where id=$1 and views<$4 returning id)
                     insert into hub.site_hits(visit_id,kind,name,title_id) select id,'view',$2,(select t.id from catalog.titles t where t.id=$3) from v",
                )
                .bind(id)
                .bind(page)
                .bind(title)
                .bind(MAX_VIEWS)
                .execute(&mut *tx)
                .await?;
            }
            VisitEvent::Time { path, seconds } => {
                let (Some(id), Some((page, _))) = (visit, origin::page(path)) else {
                    continue;
                };
                sqlx::query(
                    "with h as (update hub.site_hits set seconds=seconds+$3 where id=(select id from hub.site_hits where visit_id=$1 and kind='view' and name=$2 order by id desc limit 1) returning visit_id)
                     update hub.site_visits v set seconds=v.seconds+$3,last_at=now() from h where v.id=h.visit_id",
                )
                .bind(id)
                .bind(page)
                .bind((*seconds).clamp(0, MAX_SECONDS))
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await
}

/// Действие в открытом визите. `once` — повтор за минуту не считаем: поиск уходит на каждую паузу в наборе.
pub async fn act(db: &PgPool, who: Visitor, action: &str, once: bool) -> Result<(), sqlx::Error> {
    let (user, guest) = who.ids();
    sqlx::query(concat!(
        "with v as (update hub.site_visits set actions=actions+1,last_at=now() where id=",
        open_visit!(),
        " and not ($5 and exists(select from hub.site_hits h where h.visit_id=site_visits.id and h.kind='action' and h.name=$4 and h.at>now()-interval '1 minute')) returning id)
         insert into hub.site_hits(visit_id,kind,name) select id,'action',$4 from v",
    ))
    .bind(user)
    .bind(guest)
    .bind(PAUSE_MINUTES)
    .bind(action)
    .bind(once)
    .execute(db)
    .await
    .map(drop)
}

/// Гость вошёл. Кто именно, не записываем: растёт только дневной счётчик входов по источнику, из которого пришёл гость.
pub async fn guest_signed_in(
    db: &PgPool,
    guest: Uuid,
    new_account: bool,
) -> Result<(), sqlx::Error> {
    let source: Option<String> = sqlx::query_scalar(
        "select source from hub.site_visits where guest=$1 order by last_at desc limit 1",
    )
    .bind(guest)
    .fetch_optional(db)
    .await?;
    let source = source.as_deref().unwrap_or("direct");
    daily::count(db, "login", source).await?;
    if new_account {
        daily::count(db, "signup", source).await?;
    }
    Ok(())
}

/// Стирает всё, что известно о посещениях этого человека.
pub async fn forget(db: &PgPool, who: Visitor) -> Result<(), sqlx::Error> {
    let (user, guest) = who.ids();
    sqlx::query("delete from hub.site_visits where user_id=$1 or guest=$2")
        .bind(user)
        .bind(guest)
        .execute(db)
        .await
        .map(drop)
}
