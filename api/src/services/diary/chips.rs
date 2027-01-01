//! Франшизы пользователя для фильтра над списком дневника («Франшиза: Все · Фрирен · …»).
//!
//! Те же группы, что в `groups`: франшиза попадает сюда, если у пользователя в ней две и больше записи (одна запись — обычная строка).
//! Название и постер подменяются по предпочитаемому источнику той же функцией, что у списка. Правило группировки живёт в `groups_cte!`.

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    Status,
    groups::{DiaryFranchise, GroupedItem, groups_cte, personalize_groups},
};
use crate::{
    error::ApiError,
    services::{catalog::language, providers::ProvidersConfig},
};

/// Франшиза в строке фильтра.
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseChip {
    /// Идентификатор франшизы каталога (по нему открывается экран франшизы).
    pub id: i64,
    pub name: String,
    /// Сколько записей пользователя в этой франшизе (все статусы).
    pub entries_count: i64,
    /// Сколько из них нужного статуса (`status` запроса); без статуса равно `entries_count`. Ноль — вкладка этой франшизы пуста.
    pub matching_count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseChips {
    /// По названию, без учёта регистра.
    pub items: Vec<FranchiseChip>,
}

#[derive(FromRow)]
struct Row {
    fid: i64,
    name: String,
    total: i64,
    matched: i64,
    first_title: Option<i64>,
    rep_poster: Option<String>,
}

async fn rows(
    db: &PgPool,
    user_id: i64,
    status: Option<Status>,
    lang: &str,
) -> Result<Vec<Row>, ApiError> {
    // $3..$5 остались от запросов списка (`groups_cte!` делит с ними нумерацию), здесь они не нужны: ссылаемся на них, чтобы Postgres вывел типы
    Ok(sqlx::query_as(concat!(
        groups_cte!(visible!("t"), visible!("t2"), "$9"),
        "
         select fid, name, total, matched, first_title, rep_poster
         from named
         where fid is not null and total >= 2
           and $3::text is null and $4::bigint is null and $5::bigint is null
         order by lower(name), gid"
    ))
    .bind(user_id)
    .bind(status)
    .bind(None::<String>)
    .bind(None::<i64>)
    .bind(None::<i64>)
    .bind(None::<i64>)
    .bind(None::<i16>)
    .bind(false)
    .bind(lang)
    .fetch_all(db)
    .await?)
}

/// Франшизы пользователя; с `status` у каждой считаются записи этого статуса (франшизы без таких записей остаются, со счётчиком 0).
pub async fn list(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    status: Option<Status>,
) -> Result<FranchiseChips, ApiError> {
    let lang = language::of_user(db, user_id).await?;
    let all = rows(db, user_id, None, &lang).await?;
    let matched: std::collections::HashMap<i64, i64> = match status {
        None => std::collections::HashMap::new(),
        Some(_) => rows(db, user_id, status, &lang)
            .await?
            .into_iter()
            .map(|r| (r.fid, r.matched))
            .collect(),
    };
    let mut items: Vec<GroupedItem> = all
        .iter()
        .map(|r| GroupedItem {
            entry: None,
            franchise: Some(DiaryFranchise {
                id: r.fid,
                name: r.name.clone(),
                entries_count: r.total,
                completed_count: 0,
                avg_rating: None,
                updated_at: chrono::DateTime::UNIX_EPOCH,
                poster_url: r.rep_poster.clone(),
                first_title: r.first_title,
            }),
        })
        .collect();
    personalize_groups(db, cfg, user_id, &mut items).await?;
    let items = all
        .iter()
        .zip(items)
        .filter_map(|(r, i)| {
            let f = i.franchise?;
            Some(FranchiseChip {
                id: r.fid,
                name: f.name,
                entries_count: r.total,
                matching_count: if status.is_some() {
                    matched.get(&r.fid).copied().unwrap_or(0)
                } else {
                    r.total
                },
            })
        })
        .collect();
    Ok(FranchiseChips { items })
}
