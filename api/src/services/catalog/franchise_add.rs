//! «Добавить весь состав»: все тайтлы франшизы каталога, которых ещё нет в дневнике пользователя, добавляются одним действием.
//!
//! Состав берётся у источника, который знает франшизу: среди допущенных источников с `capabilities.franchises` выбирается первый, чей идентификатор есть хотя бы у одного
//! тайтла франшизы каталога (так полный состав получается, даже если в каталоге известна только его часть). Участники добавляются тем же путём, что и результат поиска
//! (`source_add::add`): сопоставление с каталогом без дублей, 18+ не добавляется, лимит тарифа проверяется на каждом. Лимит исчерпан — остановка с признаком `limit_reached`
//! (добавленное остаётся). Повтор безопасен: уже добавленные считаются в `existing`.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{
    franchise::{self, Request},
    source_add::{self, AddFromSource},
    source_search::SearchStatus,
};
use crate::{
    error::ApiError,
    services::diary::{Status, entries::MAX_PAGE},
    state::AppState,
};

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AddAll {
    /// Статус новых записей; по умолчанию `planned`.
    pub status: Option<Status>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AddAllResult {
    /// Источник, у которого взят состав.
    pub source: String,
    /// Добавлено новых записей.
    pub added: i64,
    /// Уже были в дневнике.
    pub existing: i64,
    /// Добавить нельзя: источник не разрешает хранить тайтл, нет надёжного соответствия, 18+ или скрыт.
    pub skipped: i64,
    /// Остановились, потому что исчерпан лимит записей тарифа (остальные не добавлены).
    pub limit_reached: bool,
}

/// Источник и идентификатор тайтла у него, по которым запрашивается состав франшизы каталога.
async fn composition_anchor(
    state: &AppState,
    franchise_id: i64,
) -> Result<(String, String), ApiError> {
    let cfg = state.providers.config();
    let capable: Vec<&str> = cfg
        .searchable()
        .into_iter()
        .filter(|s| {
            state
                .providers
                .get(s.code)
                .is_some_and(|p| p.capabilities().franchises)
        })
        .map(|s| s.code)
        .collect();
    if capable.is_empty() {
        return Err(ApiError::Conflict(
            "no available source provides franchises".into(),
        ));
    }
    let rows: Vec<(String, String)> = sqlx::query_as(
        "select e.provider, e.external_id
         from catalog.franchise_titles ft
         join catalog.title_external_ids e on e.title_id = ft.title_id and e.media_type = 'anime'
         where ft.franchise_id = $1 and e.provider = any($2)
         order by ft.title_id",
    )
    .bind(franchise_id)
    .bind(&capable)
    .fetch_all(&state.db)
    .await?;
    // порядок источников — по приоритету допущенных
    capable
        .iter()
        .find_map(|code| rows.iter().find(|(p, _)| p == code).cloned())
        .ok_or_else(|| {
            ApiError::NotFound("franchise has no title known to a source with franchises".into())
        })
}

pub async fn add_all(
    state: &AppState,
    user_id: i64,
    franchise_id: i64,
    status: Status,
) -> Result<AddAllResult, ApiError> {
    let exists: bool =
        sqlx::query_scalar("select exists (select 1 from catalog.franchises where id = $1)")
            .bind(franchise_id)
            .fetch_one(&state.db)
            .await?;
    if !exists {
        return Err(ApiError::NotFound("franchise not found".into()));
    }
    let (source, anchor) = composition_anchor(state, franchise_id).await?;
    let mut out = AddAllResult {
        source: source.clone(),
        added: 0,
        existing: 0,
        skipped: 0,
        limit_reached: false,
    };
    let mut page = 1;
    loop {
        let p = franchise::franchise(
            state,
            user_id,
            Request {
                source: &source,
                external_id: &anchor,
                page: Some(page),
                limit: Some(MAX_PAGE.min(20)),
            },
        )
        .await?;
        match p.status {
            SearchStatus::Ok => {}
            SearchStatus::Empty if page > 1 => break,
            SearchStatus::Empty => break,
            SearchStatus::RateLimited => {
                return Err(ApiError::RateLimited {
                    retry_after_secs: p.retry_after_secs.unwrap_or(5),
                });
            }
            SearchStatus::Unavailable => {
                return Err(ApiError::SourceUnavailable(
                    "the source is unavailable".into(),
                ));
            }
        }
        for hit in &p.items {
            if hit.in_diary.is_some() {
                out.existing += 1;
                continue;
            }
            if !hit.can_add {
                out.skipped += 1;
                continue;
            }
            let req = AddFromSource {
                source: hit.source.clone(),
                external_id: hit.external_id.clone(),
                status: Some(status),
                progress: None,
                rating: None,
                note: None,
            };
            match source_add::add(state, user_id, req).await {
                Ok(r) if r.created => out.added += 1,
                Ok(_) => out.existing += 1,
                Err(ApiError::LimitExceeded { .. }) | Err(ApiError::FeatureDisabled { .. }) => {
                    out.limit_reached = true;
                    return Ok(out);
                }
                Err(ApiError::NotFound(_)) | Err(ApiError::Conflict(_)) => out.skipped += 1,
                Err(e) => return Err(e),
            }
        }
        if !p.has_more || page >= 10 {
            break;
        }
        page += 1;
    }
    Ok(out)
}
