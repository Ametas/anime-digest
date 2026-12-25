//! «Не интересно» в подборе: скрыть тайтл (вместе с его франшизой) из рекомендаций, посмотреть скрытое и вернуть. Скрытие не запись дневника: статистику и списки не меняет,
//! действует только на выдачу подбора (`pool`), где и исключает франшизу; признаки скрытого опускают похожее (`order::dismissed_penalty`).

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::{
    error::ApiError,
    services::catalog::{
        brief::{TitleBrief, TitleBriefRow},
        personal,
    },
    services::providers::{MediaType, ProvidersConfig},
};

/// Сколько скрытых тайтлов показываем списком (старые остаются скрытыми, но выше предела не выводятся).
const LIST_LIMIT: i64 = 200;

/// Скрытый тайтл в списке «Скрытое».
#[derive(Debug, Serialize, ToSchema)]
pub struct Dismissed {
    pub title: TitleBrief,
    pub dismissed_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DismissedList {
    pub items: Vec<Dismissed>,
}

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    created_at: chrono::DateTime<chrono::Utc>,
}

/// Скрыть тайтл из подбора; повтор не ошибка. Тайтла нет в каталоге — `404`.
pub async fn dismiss(db: &PgPool, user_id: i64, title_id: i64) -> Result<(), ApiError> {
    let exists: bool = sqlx::query_scalar(concat!(
        "select exists (select 1 from catalog.titles t where t.id = $1 and ",
        visible_any!("t"),
        ")"
    ))
    .bind(title_id)
    .fetch_one(db)
    .await?;
    if !exists {
        return Err(ApiError::NotFound("title not found".into()));
    }
    sqlx::query(
        "insert into diary.recommendation_dismissals (user_id, title_id) values ($1, $2) on conflict do nothing",
    )
    .bind(user_id)
    .bind(title_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Вернуть тайтл в подбор; повтор не ошибка.
pub async fn restore(db: &PgPool, user_id: i64, title_id: i64) -> Result<(), ApiError> {
    sqlx::query("delete from diary.recommendation_dismissals where user_id = $1 and title_id = $2")
        .bind(user_id)
        .bind(title_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Скрытые тайтлы раздела, последние первыми.
pub async fn list(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    media: MediaType,
) -> Result<DismissedList, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", d.created_at from diary.recommendation_dismissals d join catalog.titles t on t.id = d.title_id
         where d.user_id = $1 and ",
        visible_media!("t", "$3"),
        " order by d.created_at desc, t.id limit $2"
    ))
    .bind(user_id)
    .bind(LIST_LIMIT)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let mut items: Vec<Dismissed> = rows
        .into_iter()
        .map(|r| Dismissed {
            title: r.title.into(),
            dismissed_at: r.created_at,
        })
        .collect();
    personal::decorate_briefs(
        db,
        cfg,
        user_id,
        items.iter_mut().map(|i| &mut i.title).collect(),
    )
    .await?;
    Ok(DismissedList { items })
}
