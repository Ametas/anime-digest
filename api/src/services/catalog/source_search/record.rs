use super::*;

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
    let page = match provider.manga().filter(|_| media == MediaType::Manga) {
        Some(manga) => manga.get_manga(Call::api(), &ids).await,
        None => provider.get_many(Call::api(), &ids).await,
    }
    .map_err(|e| provider_error(&e))?;
    let mut items = page.items;
    if media.is_anime() {
        verify_adult(state, &mut items).await;
    }
    let record = items
        .into_iter()
        .find(|t| t.external_id == ext)
        .ok_or_else(|| ApiError::NotFound("title not found at the source".into()))?;
    cache_record(state, settings, &record).await;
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

/// Источник без флага 18+ (Annict) надёжного ответа не даёт. Осторожное правило скрывает такие записи, если их «не 18+» нельзя подтвердить:
/// по идентификатору MyAnimeList запись сверяется с каталогом (тайтл не 18+) или, если каталог его не знает, одним пакетным запросом с источником,
/// у которого флаг есть (Shikimori, его id равны id MAL). Подтверждено «не 18+» — `adult = Some(false)`, 18+ — `Some(true)`, не подтвердилось — остаётся `None`
/// (скрыто). Вердикт попадает в кеш вместе с записью, поэтому повторные показы источник не трогают.
pub(in super::super) async fn verify_adult(state: &AppState, items: &mut [SourceTitle]) {
    let cfg = state.providers.config();
    let needs = |t: &SourceTitle| {
        t.adult.is_none()
            && state
                .providers
                .get(&t.provider)
                .is_some_and(|p| !p.capabilities().adult_flag)
    };
    let mut mal_ids: Vec<String> = items
        .iter()
        .filter(|t| needs(t))
        .filter_map(|t| t.cross_id("mal").map(str::to_string))
        .collect();
    mal_ids.sort();
    mal_ids.dedup();
    if mal_ids.is_empty() {
        return;
    }
    let mut verdict: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    // 1. каталог уже знает тайтл
    if let Ok(rows) = sqlx::query_as::<_, (String, bool)>(concat!(
        "select e.external_id, ",
        excluded!("t"),
        " from catalog.title_external_ids e join catalog.titles t on t.id = e.title_id
         where e.provider = 'mal' and e.media_type = 'anime' and e.external_id = any($1)"
    ))
    .bind(&mal_ids)
    .fetch_all(&state.db)
    .await
    {
        verdict.extend(rows);
    }
    // 2. остальное — одним запросом к источнику с флагом
    let rest: Vec<String> = mal_ids
        .iter()
        .filter(|m| !verdict.contains_key(*m))
        .cloned()
        .collect();
    if !rest.is_empty()
        && let Some(checker) = state
            .providers
            .get("shikimori")
            .filter(|p| p.capabilities().batch_get && p.capabilities().adult_flag)
    {
        match checker.get_many(Call::api(), &rest).await {
            Ok(page) => {
                for r in page.items {
                    let adult = merge::adult_vote(&r, cfg);
                    if adult || r.adult == Some(false) {
                        verdict.insert(r.external_id, adult);
                    }
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "cannot verify the age flag, records stay hidden")
            }
        }
    }
    for t in items.iter_mut().filter(|t| needs(t)) {
        if let Some(adult) = t.cross_id("mal").and_then(|m| verdict.get(m)) {
            t.adult = Some(*adult);
        }
    }
}
