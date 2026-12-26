use std::collections::HashMap;

use super::*;
use crate::services::providers;

pub(in super::super) fn map_error(err: &ProviderError) -> (SearchStatus, bool, Option<u64>) {
    match err {
        ProviderError::RateLimited(d) => {
            (SearchStatus::RateLimited, true, Some(d.as_secs().max(1)))
        }
        ProviderError::Busy(_) => (SearchStatus::RateLimited, true, Some(2)),
        ProviderError::BreakerOpen(d) => {
            (SearchStatus::Unavailable, true, Some(d.as_secs().max(1)))
        }
        ProviderError::Unavailable(_) => (SearchStatus::Unavailable, true, None),
        ProviderError::BadResponse(_)
        | ProviderError::NotFound
        | ProviderError::Forbidden
        | ProviderError::Unsupported(_) => (SearchStatus::Unavailable, false, None),
    }
}

pub(super) fn provider_error(err: &ProviderError) -> ApiError {
    match err {
        ProviderError::NotFound => ApiError::NotFound("title not found at the source".into()),
        ProviderError::RateLimited(d) => ApiError::RateLimited {
            retry_after_secs: d.as_secs().max(1),
        },
        ProviderError::Busy(_) => ApiError::RateLimited {
            retry_after_secs: 2,
        },
        other => ApiError::SourceUnavailable(format!("source is unavailable: {}", short(other))),
    }
}

pub(super) fn short(err: &ProviderError) -> &'static str {
    match err {
        ProviderError::BreakerOpen(_) => "temporarily switched off after repeated failures",
        ProviderError::Unavailable(_) => "no valid response",
        ProviderError::BadResponse(_) => "unexpected response",
        _ => "request failed",
    }
}

/// Запись тайтла у источника: из кеша (его наполняет поиск) или запросом по идентификатору. Запрос в источник тратит квоту пользователя.
pub(in super::super) async fn load_record(
    state: &AppState,
    user_id: i64,
    settings: &ProviderSettings,
    media: MediaType,
    external_id: &str,
) -> Result<SourceTitle, ApiError> {
    let ext = external_id.trim();
    if ext.is_empty() || ext.len() > 64 {
        return Err(ApiError::invalid(
            "external_id is required (1..64 characters)",
        ));
    }
    if !settings.cache_ttl.is_zero() {
        let mut conn = state.redis.clone();
        let key = record_key(&state.config.rate.prefix, media, settings.code, ext);
        let raw: Option<String> = conn.get(&key).await.ok().flatten();
        if let Some(t) = raw.and_then(|r| serde_json::from_str::<SourceTitle>(&r).ok()) {
            return Ok(t);
        }
    }
    let provider = state
        .providers
        .get(settings.code)
        .filter(|p| match media {
            MediaType::Anime => p.capabilities().batch_get,
            MediaType::Manga => p.manga().is_some(),
        })
        .ok_or_else(|| ApiError::NotFound(format!("source {} is not available", settings.code)))?;
    if let Err(wait) = take_quota(state, user_id, Quota::Lookup).await {
        return Err(ApiError::RateLimited {
            retry_after_secs: wait,
        });
    }
    let ids = [ext.to_string()];
    let page = providers::fetch(provider.as_ref(), media, Call::api(), &ids)
        .await
        .map_err(|e| provider_error(&e))?;
    let mut items = page.items;
    let checked = !media.is_anime() || verify_adult(state, &mut items).await;
    let record = items
        .into_iter()
        .find(|t| t.external_id == ext)
        .ok_or_else(|| ApiError::NotFound("title not found at the source".into()))?;
    cache_record(state, settings, &record, checked).await;
    Ok(record)
}

/// Идентификаторы, по которым тайтл можно создать другим источником: перекрёстные id записи и id Shikimori, равный id MyAnimeList.
pub(in super::super) fn creation_candidates(t: &SourceTitle) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = t
        .cross_ids
        .iter()
        .map(|c| (c.provider.clone(), c.id.clone()))
        .collect();
    if let Some(mal) = t.cross_id("mal")
        && !out.iter().any(|(p, _)| p == "shikimori")
    {
        out.push(("shikimori".into(), mal.to_string()));
    }
    out
}

/// Идентификатор, по которому запись узнаёт Shikimori: свой или равный ему id MyAnimeList.
fn shikimori_id(t: &SourceTitle) -> Option<&str> {
    t.cross_id("shikimori").or_else(|| t.cross_id("mal"))
}

/// Что скрываем, решает одно правило (`providers::adult`), а жанры для него знает только Shikimori: у Kitsu, YummyAnime, AniLiberty и Annict яой, юри и
/// эротика никак не отмечены. Поэтому записи остальных источников сверяются с ним по идентификатору ([`hidden_by_id`]), и вердикт заменяет флаг источника.
/// Свой голос «18+» источника остаётся в силе. Не подтвердилось (нет общего идентификатора, Shikimori недоступен) — остаётся флаг источника; у кого его
/// нет (`None`), та запись скрыта. Вердикт попадает в кеш вместе с записью, поэтому повторные показы Shikimori не трогают. `false` — Shikimori не ответил:
/// такой результат кешируют ненадолго ([`lifetime`]).
pub(in super::super) async fn verify_adult(state: &AppState, items: &mut [SourceTitle]) -> bool {
    let needs = |t: &SourceTitle| t.provider != "shikimori" && t.adult != Some(true);
    let ids: Vec<String> = items
        .iter()
        .filter(|t| needs(t))
        .filter_map(|t| shikimori_id(t).map(str::to_string))
        .collect();
    let (verdict, complete) = hidden_by_id(state, ids).await;
    for t in items.iter_mut().filter(|t| needs(t)) {
        if let Some(hidden) = shikimori_id(t).and_then(|id| verdict.get(id)) {
            t.adult = Some(*hidden);
        }
    }
    complete
}

/// Скрывать ли аниме с этими id Shikimori (равны id MyAnimeList): сначала по каталогу, остальное — одним пакетным запросом. Чего нет в ответе, о том
/// ничего не известно. Второе значение — ответил ли Shikimori (`false` — вердикт неполный из-за сбоя).
pub async fn hidden_by_id(state: &AppState, mut ids: Vec<String>) -> (HashMap<String, bool>, bool) {
    let cfg = state.providers.config();
    ids.sort();
    ids.dedup();
    let mut verdict = HashMap::new();
    let mut complete = true;
    if ids.is_empty() {
        return (verdict, true);
    }
    // 1. каталог: тайтл уже скрыт или разобран по записи Shikimori
    if let Ok(rows) = sqlx::query_as::<_, (String, bool)>(concat!(
        "select e.external_id, bool_or(",
        excluded!("t"),
        ") from catalog.title_external_ids e join catalog.titles t on t.id = e.title_id
         where e.provider in ('shikimori', 'mal') and e.media_type = 'anime' and e.external_id = any($1) and (",
        excluded!("t"),
        " or exists (select 1 from catalog.source_records r where r.title_id = t.id and r.provider = 'shikimori' and r.media_type = 'anime'))
         group by e.external_id"
    ))
    .bind(&ids)
    .fetch_all(&state.db)
    .await
    {
        verdict.extend(rows);
    }
    // 2. остальное — одним запросом
    let rest: Vec<String> = ids
        .into_iter()
        .filter(|id| !verdict.contains_key(id))
        .collect();
    if !rest.is_empty()
        && let Some(checker) = state
            .providers
            .get("shikimori")
            .filter(|p| p.capabilities().batch_get)
    {
        match checker.get_many(Call::api(), &rest).await {
            Ok(page) => {
                for r in page.items {
                    let hidden = merge::adult_vote(&r, cfg);
                    verdict.insert(r.external_id, hidden);
                }
            }
            Err(err) => {
                complete = false;
                tracing::warn!(error = %err, "cannot check the genres, the flags of the source stay")
            }
        }
    }
    (verdict, complete)
}
